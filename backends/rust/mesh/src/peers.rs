// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A machine's Mesh peers as its deployment binds them (SCE_MESH.md
//! §mesh-19): the shape `sce-codegen generate --deploy --lang rust` fills in
//! `<machine>_mesh_peers.rs`, and the router it builds.
//!
//! The generated file is data only. Every decision about a binding — whether
//! its envelopes are deduplicated, ordered, buffered, retried — was taken by
//! the build from deploy.yaml, with the same function that decides it for
//! the C++ router, and lands here as a [`PeerConfig`]. What a host still
//! does by hand is open the sockets each [`PeerLink`] names.

use alloc::string::String;

use crate::inbound::ConfigError;
use crate::router::{DurableSend, PeerConfig, Router, StoreKeying};

/// How the link to a peer is opened. The core never reads it; the host's
/// transport adapter does, to know which connections to open. (Not
/// [`crate::signal::Binding`], which is what a §mesh-16.7 row names.)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerLink {
    /// §mesh-18.1: this machine dials the peer at `url`
    /// (`wss://<host>[:<port>][<base>]`, before the binding's own path).
    WssDial {
        url: &'static str,
        /// The §mesh-18.3 ping interval, or `None` for the binding's 30 s.
        keepalive_ms: Option<u32>,
    },
    /// §mesh-18.1: the peer dials this machine.
    WssAccept {
        /// The §mesh-18.3 ping interval, or `None` for the binding's 30 s.
        keepalive_ms: Option<u32>,
    },
    /// §mesh-20: the host's one Zenoh client session reaches the peer, by the
    /// key derived from the two machine names (section 20.1). The link carries
    /// nothing: the router endpoints are the host's own client configuration
    /// (the `zenoh` module's `client_config`), not a per-peer binding, and
    /// who is ready is the peer's liveliness token (section 20.3).
    ZenohInbox,
    /// The store binding (docs/adr/0182, D1): the machine and the peer keep their sessions in one
    /// session store, the one the host opened for the device. What the machine sends the peer is
    /// appended to the queue of the two, in the write that keeps the checkpoint that sent it
    /// (D2), and what the peer sends it is read from the queue of the peer and the machine (D3).
    /// No connection is opened; the deployment binds both ends.
    Store {
        /// deploy.yaml's `window`: the most envelopes the queue the machine appends to holds not
        /// yet taken in, a send past it refused at admit (D6).
        window: u32,
        /// The peer's `sessions.key_from`: what the machine reads the key of the session an
        /// envelope it sends reaches with (D2), as the peer's pool reads an envelope its server
        /// received; under [`KeyFrom::Client`] the key is this machine's name.
        key_from: KeyFrom,
        /// The most bytes a key of the peer's pool holds ([`Sessions::max_key_bytes`]).
        max_key_bytes: u32,
    },
    /// The HTTPS binding (SCE_MESH.md section 22): this machine posts its exchanges to the peer
    /// at `url` (`https://<host>[:<port>][<base>]`, before the binding's path).
    HttpsDial {
        url: &'static str,
        /// How this machine proves its name.
        authenticator: HttpsAuthenticator,
        /// deploy.yaml's `hold_ms`: how long a poll asks to be held.
        hold_ms: u32,
        /// deploy.yaml's `verify`: the trust set of the host a response is verified under
        /// (docs/adr/0109, D9; SCE_MESH.md section 22.9), by its name; `None` verifies nothing.
        verify: Option<&'static str>,
        /// deploy.yaml's `receipt:` (docs/adr/0109, D10; SCE_MESH.md section 10.11): under
        /// [`Receipt::Durable`] the client acknowledges only what a durable checkpoint of its own
        /// holds, and keeps what it sends in its checkpoint until a `200` carried it.
        receipt: Receipt,
        /// deploy.yaml's `members.person.proof` of this machine, whose instances act for people
        /// (docs/adr/0117, the amendment of 2026-12-27); `None` for one whose instances act for
        /// nobody, and for one that is not open.
        person: Option<PersonProof>,
        /// The values of the peer this machine may subscribe to over the binding (docs/adr/0152,
        /// D1 and D6): each a `subscribable:` entry of the peer whose audience admits this
        /// machine. Empty for a binding that carries no subscription.
        subscribed: &'static [Subscribed],
    },
    /// The HTTPS binding: the peer posts its exchanges to this machine, which listens on
    /// `listen` (`<host>:<port>`) and keeps the peer's mailbox.
    HttpsAccept {
        listen: &'static str,
        /// Who may claim the peer's name.
        authenticator: HttpsAuthenticator,
        /// deploy.yaml's `max_hold_ms`.
        max_hold_ms: u32,
        /// deploy.yaml's `max_body_bytes`.
        max_body_bytes: u64,
        /// deploy.yaml's `absence_ms`.
        absence_ms: u32,
        /// deploy.yaml's `mailbox`: the envelopes that wait for the peer at most.
        mailbox: u32,
        /// deploy.yaml's `max_clients`: the client entries the server holds in memory at most
        /// (docs/adr/0109, D1).
        max_clients: u32,
        /// deploy.yaml's `max_response_bytes`: the mailbox bytes one response carries at most
        /// (docs/adr/0109, D1).
        max_response_bytes: u64,
        /// deploy.yaml's `rate:`: the edge's limiters (docs/adr/0109, D2).
        rate: EdgeRates,
        /// deploy.yaml's `trusted_proxies`: the CIDR blocks whose `Forwarded` header names the
        /// client's address (docs/adr/0109, D2), each as written and checked by the build.
        trusted_proxies: &'static [&'static str],
        /// deploy.yaml's `sign`: the `sign` key of the host every `200` is signed with
        /// (docs/adr/0109, D9; SCE_MESH.md section 22.9), by its id; `None` signs nothing.
        sign: Option<&'static str>,
        /// deploy.yaml's `max_skew_ms`: how far a signed request's `created` may lie from the
        /// server's clock under the `key` authenticator (docs/adr/0109, D9).
        max_skew_ms: u32,
        /// deploy.yaml's `fresh_ms`: the freshness step a request of an instance of an open
        /// machine under the `key` authenticator signs a value of (docs/adr/0117, D4); `None`
        /// on every other binding, whose requests sign none.
        fresh_ms: Option<u32>,
        /// deploy.yaml's `receipt:` (docs/adr/0109, D10; SCE_MESH.md section 10.11): under
        /// [`Receipt::Durable`] what the machine sends the peer is kept in the peer's outbox in
        /// the store until the peer acknowledges it, `mailbox` the durable window of it.
        receipt: Receipt,
        /// deploy.yaml's `retain_ms`: how long an envelope is kept in the peer's outbox unless
        /// the peer acknowledges it (docs/adr/0109, D10); read under [`Receipt::Durable`].
        retain_ms: u64,
        /// deploy.yaml's `blobs:`: what the peer holds of the blobs of this machine's store
        /// (docs/adr/0153, D4); `None` for a machine that holds no reference to one.
        blobs: Option<ClientBlobs>,
    },
    /// The HTTP API binding (docs/adr/0238, step 8; SCE_MESH.md section 23): a client that is no
    /// machine asks this one over HTTP, by the machine's own protocol. The peer's name is the
    /// target the document answers a request at. A request is the event `service.request.http`
    /// and its answer `service.response.http`, sent the client once the checkpoint of the run
    /// that said it is durable.
    HttpApi {
        listen: &'static str,
        /// deploy.yaml's `path`: where the machine's API begins, an absolute path.
        path: &'static str,
        /// deploy.yaml's `max_body_bytes`.
        max_body_bytes: u64,
        /// deploy.yaml's `answer_ms`: how long the server waits for the machine's answer.
        answer_ms: u32,
        /// deploy.yaml's `rate:`: the edge's limiters (docs/adr/0109, D2). The two of a client's
        /// name are `None`: a client of this binding has no name.
        rate: EdgeRates,
        /// deploy.yaml's `trusted_proxies`, as in [`Self::HttpsAccept`].
        trusted_proxies: &'static [&'static str],
        /// How much of a request the machine's record of one holds.
        request: HttpRequestBounds,
    },
}

/// How much of a request the record a machine takes one as holds (docs/adr/0238, step 8;
/// `sce:std/http/http_request.scxml`), as the build that generated the machine bounded it: the
/// server tells a machine no value its document has no room for. Texts are counted in the bytes of
/// their UTF-8, after a percent-encoding is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HttpRequestBounds {
    /// The method's bytes.
    pub method: u32,
    /// The segments of the path below the binding's own, and the bytes of one.
    pub segments: u32,
    pub segment: u32,
    /// The query's parameters, and the bytes of the name and of the value of one.
    pub parameters: u32,
    pub parameter_name: u32,
    pub parameter: u32,
    /// The entity tags of one conditional header, and the bytes of one.
    pub tags: u32,
    pub tag: u32,
    /// The bytes of the body's media type.
    pub media_type: u32,
    /// The values of the body, and the bytes of a member's name and of a scalar's text in it.
    pub body_nodes: u32,
    pub body_name: u32,
    pub body_text: u32,
}

/// What a client of an accepting `https` binding holds of the blobs of the machine's store
/// (docs/adr/0153, D4), and how it carries them (D6 and D7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClientBlobs {
    /// How long the client's grant of a blob stands from when it was given, or last named in an
    /// exchange.
    pub grant_ms: u64,
    /// How long an upload or a download may take from its first byte to its last.
    pub blob_timeout_ms: u32,
    /// The uploads and downloads served at once at most.
    pub blob_streams: u32,
    /// What the client may upload; `None` for a machine that takes no reference from a client.
    pub uploads: Option<ClientUploads>,
}

/// What a client of an accepting `https` binding may upload to the machine's store (docs/adr/0153,
/// D7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClientUploads {
    /// The most bytes of one upload: the largest bound of a reference among the events the machine
    /// takes, as the build read them.
    pub bound: u32,
    /// The blobs the client's grants name and its uploads in progress bring, at most.
    pub client_blobs: u32,
    /// The bytes of them, at most.
    pub client_blob_bytes: u64,
    /// The limiter of the uploads of one client; `None` where the deployment turned it off.
    pub new_blobs: Option<EdgeRate>,
}

impl PeerLink {
    /// Whether the binding acknowledges what the peer sends a machine that runs as `instances`
    /// only once a durable checkpoint of the machine holds it (docs/adr/0107, D5;
    /// [`Router::acknowledges_once_durable`]):
    ///
    /// * the accepting side of `https`, which answers an exchange `200` no sooner, under either
    ///   `receipt:` (SCE_MESH.md section 22.8);
    /// * the dialing side of `https` under `receipt: durable`, whose `Sce-Mesh-Ack` names no
    ///   other number (section 10.11), of a machine that is one: the restore of an instance of an
    ///   open machine ends the incarnation its server keeps a mailbox for, and what waited in it
    ///   is not sent again (docs/adr/0113, D4);
    /// * `http_api`, whose client is answered by what the run that took its request said, once
    ///   that is durable (docs/adr/0238, step 8).
    fn acknowledges_once_durable(&self, instances: Instances) -> bool {
        match self {
            PeerLink::HttpsAccept { .. } | PeerLink::HttpApi { .. } => true,
            PeerLink::HttpsDial { receipt, .. } => {
                matches!(receipt, Receipt::Durable { .. }) && instances == Instances::One
            }
            PeerLink::WssDial { .. }
            | PeerLink::WssAccept { .. }
            | PeerLink::ZenohInbox
            | PeerLink::Store { .. } => false,
        }
    }
}

/// What a party that the machine exchanges events with does with a reference to a blob.
pub(crate) enum BlobReach {
    /// The sessions of a pool over the same store, which take it in from where it waits in transit.
    Store,
    /// A client that asks the store by handles of its own, each leased for so long.
    Client { lease_ms: u64 },
    /// Nothing: it cannot ask the store, and the build refused to send it one.
    Nothing,
}

impl PeerLink {
    /// What the party at the far end of this link does with a reference to a blob.
    pub(crate) fn blob_reach(&self) -> BlobReach {
        match self {
            PeerLink::Store { .. } => BlobReach::Store,
            PeerLink::HttpsAccept {
                blobs: Some(blobs),
                receipt,
                retain_ms,
                ..
            } => {
                // What names the blob may wait in the client's outbox before the client has it.
                let waits = match receipt {
                    Receipt::Durable { .. } => *retain_ms,
                    Receipt::Transport => 0,
                };
                BlobReach::Client {
                    lease_ms: blobs.grant_ms.saturating_add(waits),
                }
            }
            PeerLink::HttpsAccept { blobs: None, .. }
            | PeerLink::WssDial { .. }
            | PeerLink::WssAccept { .. }
            | PeerLink::ZenohInbox
            | PeerLink::HttpsDial { .. }
            | PeerLink::HttpApi { .. } => BlobReach::Nothing,
        }
    }
}

/// Which of SCE_MESH.md section 10.11's two receipt guarantees a binding gets: deploy.yaml's
/// `receipt:` (docs/adr/0109, D10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Receipt {
    /// `receipt: transport`, the default: the transport's receipt, up to the receiving process.
    Transport,
    /// `receipt: durable`: nothing the receiver was sent is lost across a crash and a restore of
    /// either side. On the `https` binding the acknowledgement is the binding's own
    /// (`Sce-Mesh-Ack`, and the `200`), and the server keeps a durable outbox per client.
    /// `window` and `retry_ms` are the sending machine's `receipt: { window, retry_ms }` block
    /// (256 and 1000 when it has none): what a dialing side holds unacknowledged at most, and how
    /// long one it holds waits before it is sent again. The accepting side of `https` reads
    /// neither: its window is the binding's `mailbox`.
    Durable { window: u32, retry_ms: u32 },
}

/// One limiter of an HTTPS server's edge (docs/adr/0109, D2), judged by the generic cell rate
/// algorithm of `sce:std/rate/gcra_admit`: one permit regenerates every `interval_ms`, and at
/// most `burst` are held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EdgeRate {
    pub interval_ms: u64,
    pub burst: u32,
}

/// deploy.yaml's `rate:` of an HTTPS accepting binding (docs/adr/0109, D2): each limiter, `None`
/// when the deployment turned it off, and the most keys each tracks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EdgeRates {
    /// Every exchange, keyed by the remote address (an IPv4 address, an IPv6 /64).
    pub address: Option<EdgeRate>,
    /// Every exchange that authenticated, keyed by the client's name.
    pub client: Option<EdgeRate>,
    /// Each `401`, keyed by the name and by the address.
    pub failed_auth: Option<EdgeRate>,
    /// Each name pinned for the first time, keyed by the address.
    pub new_names: Option<EdgeRate>,
    /// The most keys each limiter tracks.
    pub max_tracked: u32,
}

impl EdgeRates {
    /// deploy.yaml's defaults: `address` 100 a second with a burst of 200, `client` 20 a second
    /// with 40, `failed_auth` 10 a minute with 10, `new_names` 20 an hour with 20, each tracking
    /// 100000 keys at most.
    pub const DEFAULT: EdgeRates = EdgeRates {
        address: Some(EdgeRate {
            interval_ms: 10,
            burst: 200,
        }),
        client: Some(EdgeRate {
            interval_ms: 50,
            burst: 40,
        }),
        failed_auth: Some(EdgeRate {
            interval_ms: 6_000,
            burst: 10,
        }),
        new_names: Some(EdgeRate {
            interval_ms: 180_000,
            burst: 20,
        }),
        max_tracked: 100_000,
    };

    /// `rate: none`: no limiter.
    pub const NONE: EdgeRates = EdgeRates {
        address: None,
        client: None,
        failed_auth: None,
        new_names: None,
        max_tracked: 100_000,
    };
}

/// Who may claim a name on an HTTPS binding (SCE_MESH.md section 22.5): deploy.yaml's
/// `authenticator`. The credential or the check itself is the host's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpsAuthenticator {
    /// `Authorization: Bearer <token>`.
    Bearer,
    /// `Authorization: SCE-Install <secret>`, pinned at the first exchange.
    Install,
    /// A TLS client certificate.
    Mtls,
    /// Every request signed by the client's Ed25519 key, pinned at the first exchange or
    /// registered by the server's host (docs/adr/0109, D9; SCE_MESH.md section 22.9).
    Key,
}

/// Whether an instance of an open machine may act for nobody (deploy.yaml's `members.person.proof`;
/// docs/adr/0116, the amendment of 2026-12-27).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersonProof {
    /// Every instance joins with a proof of a person: a join that announces none is offered
    /// nothing, and a member that acts for nobody, made before a proof was required, stands no more.
    Required,
    /// An instance may join with a proof or act for nobody.
    Accepted,
}

/// A value of a peer this machine may subscribe to over the `https` binding it dials
/// (docs/adr/0152, D1 and D6), as the build read it against both machines' deployment and this
/// machine's document: the name the document subscribes by (`event.subscribe.<value>`), where the
/// publisher reads the key of the session whose value it is, and the record the value is
/// presented to the document as (`field.notify.<value>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Subscribed {
    /// The id of the publisher's variable the value is.
    pub value: &'static str,
    /// Where the publisher reads the key of the session whose value is meant: the field of the
    /// subscribe's data, this machine's own name, or none, for a publisher that keeps one
    /// session (the publisher's `sessions.key_from`).
    pub key_from: KeyFrom,
    /// The description of the record of the event schema of `field.notify.<value>` this
    /// machine's document imports (`sce_build::forge::payload_record::describe`), by which the
    /// value's deterministic CBOR is read into the data the event carries
    /// (`sce_rust_runtime::record_cbor::decode`).
    pub record: &'static str,
}

/// One peer: the name `#<name>` addresses, how the core treats envelopes to
/// and from it, and how it is reached.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Peer {
    pub name: &'static str,
    pub config: PeerConfig,
    pub link: PeerLink,
}

/// Where a keyed pool reads the key of the session an envelope is for
/// (deploy.yaml `sessions.key_from`, docs/adr/0107 decision D3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyFrom {
    /// `data.<field>`: the top-level field of the envelope's data, by its
    /// name. The build checked that every request the machine serves, every
    /// entry it follows and every event a machine bound to it over the store
    /// sends it by its name carries it, as a text or an integer.
    Field(&'static str),
    /// `client`: the name of the peer whose link the envelope arrived on.
    Client,
    /// `none`: no key is read. The pool keeps one session, whose key is the
    /// empty key, and every input it takes is that session's: each entry of
    /// the journals and observed streams it follows, and each envelope a
    /// client sends (docs/adr/0114, D4). A key read from an envelope is never
    /// empty, so the empty key is one no other source gives.
    One,
}

/// deploy.yaml's `sessions:`: the machine is served as a pool of sessions,
/// one per key, each loaded from and saved to the host's session store
/// ([`crate::pool`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sessions {
    /// Where a session's key is read.
    pub key_from: KeyFrom,
    /// The most bytes a key may hold: the bound of the key field's type, as
    /// the build read it from the request schemas, the pool's ceiling for a
    /// client's name, or `0` for the empty key of a pool that keeps one
    /// session ([`KeyFrom::One`]). A longer key read from an envelope or an
    /// entry names no session.
    pub max_key_bytes: u32,
    /// How long a session with no event and nothing pending stays in memory
    /// before it is saved and dropped, in milliseconds.
    pub idle_ms: u64,
    /// deploy.yaml's `sessions.max_live`: the most sessions the pool holds in
    /// memory (docs/adr/0109, D1).
    pub max_live: u32,
    /// deploy.yaml's `sessions.max_inbox`: the most envelopes that wait in one
    /// session's inbox (docs/adr/0109, D1).
    pub max_inbox: u32,
    /// deploy.yaml's `sessions.commit_delay_us`: how long, in microseconds,
    /// the pool's committer waits before it takes what was handed to it into
    /// one commit; `0` waits for nothing (docs/adr/0109, D15).
    pub commit_delay_us: u64,
    /// deploy.yaml's `follows:` (docs/adr/0114, D4): the journals whose
    /// entries the pool takes in, each delivered to the session its key field
    /// names, or to the pool's one session under [`KeyFrom::One`]
    /// ([`crate::pool::Pool::follow`]).
    pub follows: Follows,
    /// deploy.yaml's `sessions.position_from` (docs/adr/0116, D5): the
    /// top-level field of the data of what the pool is asked, by a client or
    /// over a store binding, that may carry a position of the journals the
    /// pool follows, which an earlier answer told. The pool holds an envelope
    /// that carries one in its session's inbox until its reader has taken in
    /// every entry at or below it ([`crate::pool::Pool::follow`]). `None` for
    /// a pool that is asked at no position.
    pub position_from: Option<&'static str>,
    /// deploy.yaml's `streams.<name>.inbound` naming the machine (docs/adr/0238, step 8): the
    /// observed stream whose entries the pool's sessions say. The pool names it to the endpoint of
    /// each session ([`crate::endpoint::Endpoint::observe_into`]), which hands it to the machine
    /// before its first step, since its document names none. `None` for a pool that says no observation.
    pub observes: Option<&'static str>,
    /// deploy.yaml's `subscribable:` (docs/adr/0152, D1): the values each session publishes to
    /// the instances of the open machines an audience admits, each with the changelog's bounds
    /// (D8). Empty for a pool that publishes none.
    pub subscribable: &'static [Subscribable],
    /// deploy.yaml's `readable:` (docs/adr/0194, D7): the requests the pool answers with a page of
    /// a view its machine holds, taking nothing of them in. Empty for a pool that answers none.
    pub readable: &'static [Readable],
}

impl Sessions {
    /// The value `value` the sessions publish to subscribers, when the deployment lists it.
    pub fn subscribable(&self, value: &str) -> Option<&'static Subscribable> {
        self.subscribable.iter().find(|entry| entry.value == value)
    }

    /// What the deployment says of the request `event`, when it is one the pool answers with a
    /// page of a view.
    pub fn readable(&self, event: &str) -> Option<&'static Readable> {
        self.readable.iter().find(|entry| entry.event == event)
    }
}

/// A request a keyed pool answers with a page of a view its machine holds (deploy.yaml's
/// `readable:` entry, docs/adr/0194, D7), as the build read it against the document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Readable {
    /// The request, by its whole name.
    pub event: &'static str,
    /// The open machines whose instances may ask, by name.
    pub audience: &'static [&'static str],
    /// `waiting_reads`: how many reads of one viewer, or of one instance where the view has none,
    /// wait at once for the pool's reader to pass the position they carry
    /// ([`Sessions::position_from`]). `None` for a pool that is asked at no position, where none
    /// waits.
    pub waiting_reads: Option<u32>,
    /// The viewers a session keeps for those who read, each shown the rows it may see; `None` for
    /// a view whose page is the same for everyone.
    pub viewers: Option<ReadViewers>,
}

/// The viewers a session keeps for those who read a view with a viewer (deploy.yaml's
/// `audience: viewer` of a `readable:` entry, docs/adr/0194, D7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadViewers {
    /// Who a viewer is.
    pub of: ReadAs,
    /// `max_viewers`: how many are kept at once.
    pub max_viewers: u32,
}

/// What of the instance that asks a viewer is, as `<sce:viewer of>` of the view names it
/// (docs/adr/0151, D6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadAs {
    /// The person its incarnation acts for (docs/adr/0116, D1).
    Person,
    /// The instance itself (docs/adr/0113, D1).
    Instance,
    /// The person its incarnation acts for, of the one of these kinds whose issuer proved it
    /// (docs/adr/0194, A2): one proved by no issuer of them is no viewer.
    Principal(&'static [IssuedKind]),
    /// Whom the asking machine quotes, which judged their credential itself (`viewer: quoted`,
    /// docs/adr/0194, A1): the machines that may are the entry's audience, its `by:`.
    Quoted(QuotedAs),
}

/// Of whom a page is asked for by one that quotes them (docs/adr/0194, A1 and A2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuotedAs {
    /// A person, whom this issuer vouches for.
    Person { issuer: &'static str },
    /// A principal of one of these kinds.
    Principal(&'static [QuotedKind]),
}

/// A kind of principal a machine may quote, and who vouches for one of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuotedKind {
    /// The kind, as the view and its relations name it.
    pub kind: &'static str,
    /// The issuer that vouches for a principal of it; `None` for a kind of one principal, which
    /// deploy.yaml writes `single` and the machine that quotes states.
    pub issuer: Option<&'static str>,
}

/// The subject of the one principal of a kind that has one (`single`), as a relation tuple names
/// it: the one text that is an identity of every type a subject is of.
pub const SINGLE_SUBJECT: &str = "0";

/// A kind of principal and the one issuer that vouches for one of it (deploy.yaml's `kinds:` of a
/// `readable:` entry, docs/adr/0194, A2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IssuedKind {
    /// The kind, as the view and its relations name it.
    pub kind: &'static str,
    /// The issuer, as the proof of a person names it.
    pub issuer: &'static str,
}

impl Readable {
    /// Whether an instance of the open machine `machine` may ask.
    pub fn admits(&self, machine: &str) -> bool {
        self.audience.contains(&machine)
    }
}

/// A value a keyed pool's sessions publish to subscribers (deploy.yaml's `subscribable:` entry,
/// docs/adr/0152, D1, D2 and D8), as the build read it against the document: a published variable
/// of a record's type, kept in each session's changelog as one row of the empty key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Subscribable {
    /// The id of the published variable the value is.
    pub value: &'static str,
    /// The open machines whose instances may subscribe to it, by name, in name order.
    pub audience: &'static [&'static str],
    /// `tombstones`: the most removal markers the value's changelog keeps.
    pub tombstones: u32,
    /// `tombstone_retention_ms`: how long a removal marker is kept unless `tombstones` drops it
    /// first, which is how long a client has to finish a reset.
    pub tombstone_retention_ms: u64,
    /// The description of the variable's record (`sce_build::forge::payload_record::describe`),
    /// by which the value a saved state holds is written as its deterministic CBOR
    /// (`sce_rust_runtime::record_cbor::encode`), the bytes of its one row.
    pub record: &'static str,
}

impl Subscribable {
    /// Whether an instance of the open machine `machine` may subscribe to the value.
    pub fn admits(&self, machine: &str) -> bool {
        self.audience.contains(&machine)
    }

    /// How the value's changelog keeps its removal markers.
    pub fn markers(&self) -> sce_rust_session_store::Markers {
        sce_rust_session_store::Markers {
            tombstones: u64::from(self.tombstones),
            retention_ms: self.tombstone_retention_ms,
        }
    }
}

/// The journals a keyed pool follows (deploy.yaml's `follows:`, docs/adr/0114,
/// D4), as the build read them against the document: each by its name, a
/// machine of the deployment or an observed stream, and the record each kind
/// of their entries is, which the pool reads an entry's data by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Follows {
    /// The machines and observed streams followed, by name.
    pub journals: &'static [&'static str],
    /// The kinds of entry they make, by the event each is delivered as.
    pub entries: &'static [FollowedEntry],
}

impl Follows {
    /// A pool that follows no journal.
    pub const NONE: Follows = Follows {
        journals: &[],
        entries: &[],
    };

    /// The kind of entry of `schema`, the id an entry names its schema by: the
    /// event the schema declares.
    pub fn entry(&self, schema: &str) -> Option<&FollowedEntry> {
        self.entries.iter().find(|entry| entry.event == schema)
    }

    /// Whether `journal` is one the pool follows.
    pub fn follows(&self, journal: &str) -> bool {
        self.journals.contains(&journal)
    }
}

/// One kind of entry a pool follows: the event its schema declares, which the
/// session is told it as, and the description of its record
/// (`sce_build::forge::payload_record::describe`), by which the entry's
/// deterministic CBOR is read into the data the event carries
/// (`sce_rust_runtime::record_cbor::decode`), as the event of a fact the
/// session said itself carries it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FollowedEntry {
    pub event: &'static str,
    pub record: &'static str,
}

/// How many copies of a machine the deployment runs (deploy.yaml's
/// `instances:`; docs/adr/0113, D1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instances {
    /// The machine is one: its name is its identity.
    One,
    /// `instances: open`: any number of copies run, each an instance, and a
    /// sender of the machine is the pair (machine, instance), the instance
    /// being the id its host gives it ([`is_instance_id`]).
    Open,
}

/// The instance id's rule (docs/adr/0113, D1), the runtime's: the one rule the
/// send site that routes an instance's origin and this core read.
pub use sce_rust_runtime::helpers::send::{is_instance_id, MAX_INSTANCE_ID_CHARS};

/// The name an instance of the open machine `machine` is bound under (docs/adr/0113, D2 and D3):
/// the pair as the path its binding posts to carries it, `<machine>/<instance>`, which its origin
/// `mesh://<machine>/<instance>` names too. A machine's name is a segment of that path
/// ([`crate::link::is_path_segment`]) and so is an instance id ([`is_instance_id`]); neither
/// holds a `/`, so the name is one pair's and no declared peer's.
pub fn instance_peer(machine: &str, instance: &str) -> String {
    alloc::format!("{machine}/{instance}")
}

/// The pair (machine, instance) `name` holds, when it is the name of an instance
/// ([`instance_peer`]): the runtime's reading, which its send site routes an
/// instance's origin by.
pub fn instance_of(name: &str) -> Option<(&str, &str)> {
    sce_rust_runtime::helpers::send::instance_pair(name)
}

/// A key as the origin of its session spells it, and the key a spelling names (docs/adr/0182,
/// D4): the runtime's reading, which its send site routes a session's origin by.
pub use sce_rust_runtime::helpers::send::{key_segment, segment_key};

/// The name the session `key` of the keyed pool `machine`, bound to this machine over the store,
/// is routed by (docs/adr/0182, D4): `<machine>/<key>`, the key in its one spelling
/// ([`key_segment`]), which the session's origin `mesh://<machine>/<key>` names too. The empty
/// key of a pool that keeps one session is the empty segment, `<machine>/`.
pub fn store_session(machine: &str, key: &str) -> String {
    alloc::format!("{machine}/{}", key_segment(key))
}

/// The machine and the key `name` holds, when it is the name of a session ([`store_session`]).
pub fn store_session_of(name: &str) -> Option<(&str, String)> {
    let (machine, segment) = name.split_once('/')?;
    Some((machine, segment_key(segment)?))
}

/// The terms a server holds the members of an open machine to (deploy.yaml's `members:`;
/// docs/adr/0113, D4 and D6), each the deployment's, none defaulted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Members {
    /// How long a member a session kept a message of stays one past its last exchange.
    pub lease_ms: u64,
    /// How long a member no session kept a message of stays one past its last exchange, and how
    /// long an offer stands.
    pub provisional_ms: u64,
    /// The most members that stand at once.
    pub max_instances: u32,
    /// The most subscriptions one member holds at once (docs/adr/0152, D8), or `0` for a machine
    /// no audience of a `subscribable:` admits, whose members hold none.
    pub max_subscriptions: u32,
    /// deploy.yaml's `members.person.proof`, of a machine whose instances act for persons
    /// (docs/adr/0116, the amendments of 2026-12-27 and 2026-12-28); `None` for one whose instances
    /// act for nobody. The router of the machine bound to it reads for whom an address of an
    /// instance was given ([`Router::open_to_persons`]).
    pub person: Option<PersonProof>,
}

impl Members {
    /// The terms as the membership store judges an exchange under them.
    pub fn terms(&self) -> sce_rust_session_store::Terms {
        sce_rust_session_store::Terms {
            lease_ms: self.lease_ms,
            provisional_ms: self.provisional_ms,
            max_members: u64::from(self.max_instances),
            proof_required: false,
        }
    }
}

/// An open machine one machine is bound to (docs/adr/0113, D3): the one entry its instances are
/// bound under, and the terms its members are held to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OpenPeer {
    pub peer: Peer,
    pub members: Members,
}

/// One machine's side of a deployment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Machine {
    /// The machine's name: the `source` its envelopes carry.
    pub name: &'static str,
    /// deploy.yaml's `dedup.window_size` (§mesh-10.5).
    pub dedup_window: u32,
    /// deploy.yaml's `ordering.gap_timeout_ms` (§mesh-10.6.1).
    pub gap_timeout_ms: i64,
    /// Every peer the machine is bound to, by name.
    pub peers: &'static [Peer],
    /// Every open machine the machine is bound to, by name (docs/adr/0113,
    /// D3): not one peer but any number of them, each an instance under the
    /// one [`PeerConfig`] here, whose responder is the instance itself
    /// ([`Responders::Instance`]), with the terms the deployment holds its
    /// members to. [`Self::router`] binds each ([`Router::open_machine`]).
    ///
    /// [`Responders::Instance`]: crate::router::Responders::Instance
    pub open_peers: &'static [OpenPeer],
    /// Whether this machine is one or an open set of instances.
    pub instances: Instances,
    /// The machine's keyed pool, when the deployment serves it as one; `None`
    /// for a machine that is one session.
    pub sessions: Option<Sessions>,
}

impl Machine {
    /// A router holding every peer this machine is bound to by name, and binding the instances of
    /// each open machine it is bound to as they arrive, at most its `max_instances` at once
    /// ([`Router::open_machine`], docs/adr/0113, D3 and D6). An open machine's name is no peer's
    /// ([`Self::open_peers`]), so a router refuses it as one it does not hold.
    ///
    /// A dialing `https` binding under `receipt: durable` (docs/adr/0109, D10) makes the router
    /// checkpoint and hold what it sends the peer until a `200` carried it, the binding's
    /// acknowledgement (SCE_MESH.md section 10.11): the host checkpoints the machine, as the
    /// deployment's `persistence: checkpoint` says it does. A store binding (docs/adr/0182, D1)
    /// makes the router checkpoint, since what it sends the peer is appended by the write that
    /// keeps the checkpoint (D2), and read the key of each send with the peer's pool's
    /// [`StoreKeying`] ([`Router::store_machine`]). An open machine whose instances post
    /// to this one under `receipt: durable` makes the router checkpoint and judge each instance's
    /// requests by their completion records (docs/adr/0113, D5; [`Router::receive_durably`]). The
    /// router is told of each binding that acknowledges only what a durable checkpoint holds, which
    /// a restore tells of no loss ([`Router::acknowledges_once_durable`]).
    pub fn router(&self) -> Result<Router, ConfigError> {
        let mut router = Router::new(self.name, self.dedup_window, self.gap_timeout_ms)?;
        for peer in self.peers {
            router.add_peer(peer.name, peer.config);
        }
        for peer in self.peers {
            if let PeerLink::HttpsDial {
                receipt: Receipt::Durable { window, retry_ms },
                ..
            } = peer.link
            {
                router.enable_checkpoints();
                router
                    .send_durably(
                        peer.name,
                        DurableSend {
                            window: window as usize,
                            retry_ms: i64::from(retry_ms),
                        },
                    )
                    .map_err(|_| ConfigError::BadReceipt { peer: peer.name })?;
            }
        }
        for peer in self.peers {
            if let PeerLink::Store {
                key_from,
                max_key_bytes,
                ..
            } = peer.link
            {
                router.enable_checkpoints();
                router
                    .store_machine(
                        peer.name,
                        StoreKeying {
                            key_from,
                            max_key_bytes,
                        },
                    )
                    .map_err(|_| ConfigError::BadStorePeer { peer: peer.name })?;
            }
        }
        for peer in self.peers {
            if peer.link.acknowledges_once_durable(self.instances) {
                router
                    .acknowledges_once_durable(peer.name)
                    .map_err(|_| ConfigError::BadReceipt { peer: peer.name })?;
            }
        }
        for open in self.open_peers {
            router
                .open_machine(
                    open.peer.name,
                    open.peer.config,
                    open.members.max_instances as usize,
                )
                .map_err(|_| ConfigError::BadOpenMachine {
                    machine: open.peer.name,
                })?;
            if open.members.person.is_some() {
                router.open_to_persons(open.peer.name).map_err(|_| {
                    ConfigError::BadOpenMachine {
                        machine: open.peer.name,
                    }
                })?;
            }
            if open.peer.link.acknowledges_once_durable(self.instances) {
                router
                    .acknowledges_once_durable(open.peer.name)
                    .map_err(|_| ConfigError::BadOpenMachine {
                        machine: open.peer.name,
                    })?;
            }
            if let PeerLink::HttpsAccept {
                receipt: Receipt::Durable { .. },
                ..
            } = open.peer.link
            {
                router.enable_checkpoints();
                router.receive_durably(open.peer.name).map_err(|_| {
                    ConfigError::BadOpenMachine {
                        machine: open.peer.name,
                    }
                })?;
            }
        }
        Ok(router)
    }

    /// The peer named `name`, if the machine is bound to one.
    pub fn peer(&self, name: &str) -> Option<&'static Peer> {
        self.peers.iter().find(|peer| peer.name == name)
    }

    /// The open machine named `name`, if the machine is bound to one: what
    /// each of its instances is a peer under, and the terms its members are
    /// held to.
    pub fn open_peer(&self, name: &str) -> Option<&'static OpenPeer> {
        self.open_peers.iter().find(|open| open.peer.name == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inbound::Delivery;
    use crate::router::Responders;

    const MACHINE: Machine = Machine {
        name: "phone",
        dedup_window: 8,
        gap_timeout_ms: 50,
        peers: &[Peer {
            name: "cloud",
            config: PeerConfig {
                transport: "wss",
                buffer: None,
                retry: None,
                stamp_sequence: false,
                delivery: Delivery {
                    dedup: true,
                    ordered: false,
                },
                responders: Responders::Named(&["cloud"]),
                deadline_ms: None,
                reply_events: &[],
                causal: None,
            },
            link: PeerLink::WssDial {
                url: "wss://cal.example",
                keepalive_ms: None,
            },
        }],
        open_peers: &[],
        instances: Instances::One,
        sessions: None,
    };

    #[test]
    fn a_machine_builds_a_router_holding_its_peers() {
        let mut router = MACHINE.router().expect("a valid configuration");
        // A bound peer is one the router can mark ready; an unbound one is
        // refused, so this tells the two apart.
        assert!(router.peer_ready("cloud", 0).is_ok());
        assert!(router.peer_ready("elsewhere", 0).is_err());
        assert_eq!(MACHINE.peer("cloud").map(|p| p.name), Some("cloud"));
        assert!(MACHINE.peer("elsewhere").is_none());
    }

    const ZENOH_MACHINE: Machine = Machine {
        name: "server",
        dedup_window: 8,
        gap_timeout_ms: 50,
        peers: &[Peer {
            name: "phone",
            config: PeerConfig {
                transport: "zenoh_inbox",
                buffer: None,
                retry: None,
                stamp_sequence: false,
                delivery: Delivery {
                    dedup: true,
                    ordered: false,
                },
                responders: Responders::Named(&["phone"]),
                deadline_ms: None,
                reply_events: &[],
                causal: None,
            },
            link: PeerLink::ZenohInbox,
        }],
        open_peers: &[],
        instances: Instances::One,
        sessions: None,
    };

    #[test]
    fn a_zenoh_inbox_peer_is_held_like_any_other_and_its_link_has_no_parameters() {
        let mut router = ZENOH_MACHINE.router().expect("a valid configuration");
        assert!(router.peer_ready("phone", 0).is_ok());
        assert!(router.peer_ready("elsewhere", 0).is_err());
        // The link says only that the host's Zenoh session reaches the peer;
        // there is no address in it to read.
        assert_eq!(
            ZENOH_MACHINE.peer("phone").map(|p| p.link),
            Some(PeerLink::ZenohInbox)
        );
    }

    const STORE_MACHINE: Machine = Machine {
        name: "rooms",
        dedup_window: 8,
        gap_timeout_ms: 50,
        peers: &[Peer {
            name: "guest",
            config: PeerConfig {
                transport: "store",
                buffer: None,
                retry: None,
                stamp_sequence: false,
                // The receiving session drops a repeat by the position it kept
                // (docs/adr/0182, D3), so the core's window does not run.
                delivery: Delivery {
                    dedup: false,
                    ordered: false,
                },
                responders: Responders::Named(&["guest"]),
                deadline_ms: None,
                reply_events: &[],
                causal: None,
            },
            link: PeerLink::Store {
                window: 8,
                key_from: KeyFrom::Field("room"),
                max_key_bytes: 16,
            },
        }],
        open_peers: &[],
        instances: Instances::One,
        sessions: None,
    };

    /// docs/adr/0182, D1, D2 and D6: a store peer is held like any other, its link carries the
    /// window of the queue the machine appends to and the peer's keying, and nothing to dial; the
    /// router checkpoints, since a send to the peer is appended by the write that keeps the
    /// checkpoint. Red if the link drops its window or its keying, or if the router is not made
    /// to checkpoint.
    #[test]
    fn a_store_peer_is_held_like_any_other_and_its_link_carries_its_window() {
        let mut router = STORE_MACHINE.router().expect("a valid configuration");
        assert!(router.peer_ready("guest", 0).is_ok());
        assert!(router.peer_ready("elsewhere", 0).is_err());
        assert_eq!(
            STORE_MACHINE.peer("guest").map(|p| p.link),
            Some(PeerLink::Store {
                window: 8,
                key_from: KeyFrom::Field("room"),
                max_key_bytes: 16,
            })
        );
        assert!(router.is_checkpointed());
    }

    /// docs/adr/0182, D4: a session of a pool bound over the store is routed by its machine and
    /// its key in its one spelling, and read back from that name; a name that spells no key is no
    /// session's. Red if `store_session` and `store_session_of` do not invert each other.
    #[test]
    fn a_store_session_is_named_by_its_machine_and_its_key() {
        for key in ["", "r1", "room 1", "a/b"] {
            let name = store_session("rooms", key);
            assert_eq!(
                store_session_of(&name),
                Some(("rooms", key.to_string())),
                "{name}"
            );
        }
        assert_eq!(store_session("rooms", ""), "rooms/");
        assert_eq!(store_session("rooms", "a/b"), "rooms/a%2Fb");
        assert_eq!(store_session_of("rooms"), None);
        assert_eq!(store_session_of("rooms/a%2fb"), None);
    }

    const HTTPS_SERVER: Machine = Machine {
        name: "cloud",
        dedup_window: 8,
        gap_timeout_ms: 50,
        peers: &[Peer {
            name: "phone",
            config: PeerConfig {
                transport: "https",
                buffer: None,
                retry: None,
                stamp_sequence: false,
                delivery: Delivery {
                    dedup: true,
                    ordered: false,
                },
                responders: Responders::Named(&["phone"]),
                deadline_ms: None,
                reply_events: &[],
                causal: None,
            },
            link: PeerLink::HttpsAccept {
                listen: "0.0.0.0:8443",
                authenticator: HttpsAuthenticator::Install,
                max_hold_ms: 30_000,
                max_body_bytes: 1_048_576,
                absence_ms: 120_000,
                mailbox: 1024,
                max_clients: 100_000,
                max_response_bytes: 1_048_576,
                rate: EdgeRates::DEFAULT,
                trusted_proxies: &[],
                sign: None,
                max_skew_ms: 300_000,
                fresh_ms: None,
                receipt: Receipt::Transport,
                retain_ms: 2_592_000_000,
                blobs: None,
            },
        }],
        open_peers: &[],
        instances: Instances::One,
        sessions: None,
    };

    #[test]
    fn an_https_peer_is_held_like_any_other_and_its_link_carries_the_binding_keys() {
        let mut router = HTTPS_SERVER.router().expect("a valid configuration");
        assert!(router.peer_ready("phone", 0).is_ok());
        let Some(Peer {
            link:
                PeerLink::HttpsAccept {
                    authenticator,
                    mailbox,
                    ..
                },
            ..
        }) = HTTPS_SERVER.peer("phone")
        else {
            panic!("the server accepts its client");
        };
        assert_eq!(*authenticator, HttpsAuthenticator::Install);
        assert_eq!(*mailbox, 1024);
    }

    #[test]
    fn a_machine_the_core_cannot_hold_is_refused_at_router_time() {
        let empty_window = Machine {
            dedup_window: 0,
            ..MACHINE
        };
        assert!(empty_window.router().is_err());
    }

    /// docs/adr/0113, D1: an instance id is 1 to 64 characters of a closed set, every one of
    /// which a path segment carries as it stands. Red if the length is not held, or a character
    /// outside the set is taken.
    #[test]
    fn an_instance_id_is_one_to_sixty_four_characters_of_a_path_segment() {
        let longest = "a".repeat(MAX_INSTANCE_ID_CHARS);
        for id in ["0", "A-z_9.b", longest.as_str()] {
            assert!(is_instance_id(id), "{id}");
            assert!(crate::link::is_path_segment(id), "{id}");
        }
        let long = "a".repeat(MAX_INSTANCE_ID_CHARS + 1);
        for id in ["", "a b", "a/b", "a~b", "a%2Fb", "é", long.as_str()] {
            assert!(!is_instance_id(id), "{id}");
        }
    }

    /// docs/adr/0113, D2 and D3: an instance is bound under the pair as its path carries it, and
    /// the name is read back as that pair alone; a machine's name, a name with no instance id, and
    /// one with a segment more are no instance's. Red if the pair is read from a name that is not
    /// its form.
    #[test]
    fn an_instance_is_named_by_its_pair_and_no_other_name_reads_as_one() {
        assert_eq!(instance_peer("phone", "a1"), "phone/a1");
        assert_eq!(instance_of("phone/a1"), Some(("phone", "a1")));
        for name in [
            "phone",
            "phone/",
            "/a1",
            "phone/a1/x",
            "phone/a 1",
            "ph one/a1",
        ] {
            assert_eq!(instance_of(name), None, "{name}");
        }
    }

    /// docs/adr/0113, D3 and D6: an open machine is held beside the peers and not among them,
    /// under its one configuration, whose responder is the instance itself, with the terms of its
    /// members; the machine's name binds no peer of the router, an instance of it is bound as it
    /// arrives, and none past the deployment's `max_instances`. Red if `Machine::router` binds
    /// an open machine by its name, or does not register it with its bound.
    #[test]
    fn an_open_machine_is_bound_by_its_instances_up_to_its_bound() {
        const SERVER: Machine = Machine {
            peers: &[],
            open_peers: &[OpenPeer {
                peer: Peer {
                    config: PeerConfig {
                        responders: Responders::Instance,
                        ..HTTPS_SERVER.peers[0].config
                    },
                    ..HTTPS_SERVER.peers[0]
                },
                members: Members {
                    lease_ms: 60_000,
                    provisional_ms: 1_000,
                    max_instances: 1,
                    max_subscriptions: 0,
                    person: None,
                },
            }],
            ..HTTPS_SERVER
        };
        let mut router = SERVER.router().expect("a valid configuration");
        assert!(router.peer_ready("phone", 0).is_err());
        assert!(
            router.peer_ready("phone/a1", 0).is_ok(),
            "an instance is bound"
        );
        assert!(
            matches!(
                router.peer_ready("phone/b2", 0),
                Err(crate::router::RouterError::InstancesFull {
                    max_instances: 1,
                    ..
                })
            ),
            "no instance past max_instances"
        );
        assert!(SERVER.peer("phone").is_none());
        let open = SERVER.open_peer("phone").expect("the open machine");
        assert_eq!(open.peer.config.responders, Responders::Instance);
        assert_eq!(
            open.members.terms(),
            sce_rust_session_store::Terms {
                lease_ms: 60_000,
                provisional_ms: 1_000,
                max_members: 1,
                proof_required: false,
            }
        );
        assert!(SERVER.open_peer("elsewhere").is_none());
        assert_eq!(SERVER.instances, Instances::One, "the server is one");
    }

    /// docs/adr/0113, D5: an open machine whose instances post under `receipt: durable` makes the
    /// router checkpoint and judge each instance's requests by their completion records, so an
    /// envelope handed without the incarnation its edge took it in under is refused as unjudged.
    /// Red if `Machine::router` leaves the open machine to a window of ids.
    #[test]
    fn a_durable_open_machine_is_judged_by_its_completion_records() {
        const DURABLE: Machine = Machine {
            peers: &[],
            open_peers: &[OpenPeer {
                peer: Peer {
                    name: "phone",
                    config: PeerConfig {
                        responders: Responders::Instance,
                        ..HTTPS_SERVER.peers[0].config
                    },
                    link: PeerLink::HttpsAccept {
                        listen: "0.0.0.0:8443",
                        authenticator: HttpsAuthenticator::Key,
                        max_hold_ms: 30_000,
                        max_body_bytes: 1_048_576,
                        absence_ms: 120_000,
                        mailbox: 1024,
                        max_clients: 100_000,
                        max_response_bytes: 1_048_576,
                        rate: EdgeRates::DEFAULT,
                        trusted_proxies: &[],
                        sign: None,
                        max_skew_ms: 300_000,
                        fresh_ms: None,
                        receipt: Receipt::Durable {
                            window: 1024,
                            retry_ms: 1_000,
                        },
                        retain_ms: 2_592_000_000,
                        blobs: None,
                    },
                },
                members: Members {
                    lease_ms: 60_000,
                    provisional_ms: 1_000,
                    max_instances: 4,
                    max_subscriptions: 0,
                    person: None,
                },
            }],
            ..HTTPS_SERVER
        };
        let mut router = DURABLE.router().expect("a valid configuration");
        assert!(router.is_checkpointed(), "the host checkpoints the machine");
        let envelope = crate::generated::envelope::Envelope {
            source: crate::router::within("phone").unwrap(),
            instance: Some(crate::router::within("a1").unwrap()),
            event_type: crate::router::within("hello").unwrap(),
            sequence_no: Some(1),
            ..crate::generated::envelope::Envelope::new()
        }
        .encode_to_vec();
        assert_eq!(
            router.receive("phone/a1", envelope, 0),
            Err(crate::router::RouterError::Unjudged("phone/a1".to_string()))
        );
    }

    /// docs/adr/0113, D6: an open machine with room for no instance is refused when its router is
    /// built, as the build refuses it. Red if `Machine::router` skips the open machines.
    #[test]
    fn an_open_machine_with_room_for_none_is_refused_at_router_time() {
        const NONE: Machine = Machine {
            peers: &[],
            open_peers: &[OpenPeer {
                peer: Peer {
                    config: PeerConfig {
                        responders: Responders::Instance,
                        ..HTTPS_SERVER.peers[0].config
                    },
                    ..HTTPS_SERVER.peers[0]
                },
                members: Members {
                    lease_ms: 60_000,
                    provisional_ms: 1_000,
                    max_instances: 0,
                    max_subscriptions: 0,
                    person: None,
                },
            }],
            ..HTTPS_SERVER
        };
        assert_eq!(
            NONE.router().err(),
            Some(ConfigError::BadOpenMachine { machine: "phone" })
        );
    }

    /// A client of an `https` server whose binding declares `receipt: durable`.
    fn durable_dialer(window: u32) -> Machine {
        let peers: &'static [Peer] = Box::leak(Box::new([Peer {
            name: "cloud",
            config: PeerConfig {
                transport: "https",
                ..MACHINE.peers[0].config
            },
            link: PeerLink::HttpsDial {
                url: "https://cal.example",
                authenticator: HttpsAuthenticator::Bearer,
                hold_ms: 25_000,
                verify: None,
                receipt: Receipt::Durable {
                    window,
                    retry_ms: 1_000,
                },
                person: None,
                subscribed: &[],
            },
        }]));
        Machine { peers, ..MACHINE }
    }

    /// docs/adr/0109, D10: a dialing `https` binding under `receipt: durable` makes the router
    /// checkpoint and hold what it sends, after the checkpoint that produced it is durable, until
    /// an exchange answered `200` carried it, which the binding tells as `Carried`; a window of 0,
    /// which the build refuses, is refused here too. Red if `Machine::router` applies no receipt,
    /// or `Router::carried` acknowledges nothing.
    #[test]
    fn a_durable_dialing_binding_holds_what_it_sends_until_an_exchange_carried_it() {
        use crate::checkpoint::Clocks;
        use crate::router::Effect;
        use sce_rust_runtime::HostSendRequest;

        let mut router = durable_dialer(4).router().expect("a valid configuration");
        assert!(router.is_checkpointed());
        assert!(router.holds_until_acknowledged("cloud"));
        router.peer_ready("cloud", 0).expect("a bound peer");
        let produced = router
            .send(
                &HostSendRequest {
                    event_name: "note".to_string(),
                    target: "#cloud".to_string(),
                    ..HostSendRequest::default()
                },
                [7; 16],
                0,
            )
            .expect("a send");
        assert!(produced.is_empty(), "held for its checkpoint");
        router
            .seal(
                1,
                Clocks {
                    monotonic_ms: 0,
                    wall_ms: 0,
                },
            )
            .expect("sealed");
        let released = router.durable(1, 0).expect("durable");
        let bytes = match released.as_slice() {
            [Effect::Transmit { bytes, .. }] => bytes.clone(),
            other => panic!("the send leaves once its checkpoint is durable, not {other:?}"),
        };
        assert!(
            router.holds_for_durability(),
            "held until an exchange carried it"
        );
        router.carried("cloud", &[bytes]);
        assert!(!router.holds_for_durability(), "the 200 acknowledged it");

        assert_eq!(
            durable_dialer(0).router().err(),
            Some(ConfigError::BadReceipt { peer: "cloud" })
        );
    }

    /// docs/adr/0107, D5 (amended 2026-12-25): each `https` binding whose acknowledgement waits
    /// for a durable checkpoint, and no other binding. Red if
    /// `PeerLink::acknowledges_once_durable` asks an accepting side for `receipt: durable`, which
    /// answers no exchange sooner without it; if it takes a dialing side under the transport's
    /// receipt, which acknowledges what it handed its host; or if it takes a dialing instance,
    /// whose restore ends the incarnation its server keeps the mailbox of.
    #[test]
    fn an_https_binding_that_waits_for_a_checkpoint_says_so() {
        let accepting = HTTPS_SERVER.peers[0].link;
        assert!(accepting.acknowledges_once_durable(Instances::One));

        let dialing = durable_dialer(4).peers[0].link;
        assert!(dialing.acknowledges_once_durable(Instances::One));
        assert!(!dialing.acknowledges_once_durable(Instances::Open));
        let at_receipt_of_transport = PeerLink::HttpsDial {
            url: "https://cal.example",
            authenticator: HttpsAuthenticator::Bearer,
            hold_ms: 25_000,
            verify: None,
            receipt: Receipt::Transport,
            person: None,
            subscribed: &[],
        };
        assert!(!at_receipt_of_transport.acknowledges_once_durable(Instances::One));
        assert!(!MACHINE.peers[0]
            .link
            .acknowledges_once_durable(Instances::One));
    }
}
