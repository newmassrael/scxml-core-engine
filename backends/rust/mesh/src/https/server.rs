// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The accepting side of the HTTPS binding (SCE_MESH.md section 22): the server machine's end,
//! where each client's envelopes wait in a mailbox until the client's next exchange carries them.
//!
//! The server of §mesh-22.8: hyper on tokio, HTTP/1.1 and HTTP/2 on one listener, TLS from
//! [`server_tls`], the mailbox as the endpoint's transport. For each exchange the server reads
//! the client's name from the path, checks the authenticator, drops what the client
//! acknowledged, hands the core what the request carried and waits until the macrosteps it
//! caused have run ([`ServerHost::deliver`]), then answers with what the mailbox holds, holding
//! the exchange while it holds nothing (§mesh-22.3).
//!
//! What the machine sends a client reaches the mailbox through [`MailboxTransport`], the
//! transport the host builds its endpoint on. A full mailbox refuses the envelope as a full queue
//! ([`TransportFailure::queue_full`]), which the core raises as SCE_MESH.md section 16.7 row 9.
//!
//! A mailbox numbers in an incarnation, drawn when its state starts empty and named on every `200`
//! (`Sce-Mesh-Epoch`), so that a client tells a mailbox that numbers anew from one it knows.
//!
//! What a client costs the server is bounded (docs/adr/0109, D1): a client's entry is removed
//! once it holds nothing (its mailbox empty, no exchange in flight, and not ready), so a name that
//! makes one exchange and goes away is forgotten after `absence_ms`; at most `max_clients` entries
//! are held, and an exchange for a name past it is answered `503`; a connection is closed at
//! accept past `max_connections` or `max_connections_per_address`, and when its TLS handshake, its
//! request head or its body takes longer than its bound; and a response carries at most
//! `max_response_bytes` of the mailbox, the rest at the next exchange.
//!
//! A host whose endpoint checkpoints (SCE_MESH.md section
//! 10.11) answers an exchange that carried envelopes only once a durable checkpoint holds them
//! ([`ServerHost::deliver`], [`Durability`], [`HttpsServer::durable`]); a keyed pool reports it
//! per exchange from the receipts of the envelopes it was handed ([`crate::pool::Receipt`]).
//!
//! The host is told what one client's exchanges carried one exchange at a time, in the order
//! decided, under that client's order, and what different clients' exchanges carried at once
//! (docs/adr/0109, D15): their sessions then run beside each other, and their checkpoints share
//! the pool's commits, while no `200` goes out before the commit that holds its envelopes.
//!
//! An instance of an open machine (docs/adr/0113), which no deployment lists, posts under the
//! pair `<machine>/<instance>` ([`Listening::admits`]), and its membership is judged before
//! anything of its exchange is taken in ([`HttpsServer::keep_members`]): a join (no `If-Match`)
//! is offered an incarnation as its `ETag`, the same one again for a join repeated with its
//! nonce, and takes nothing in; an exchange that names an incarnation the store holds is taken in
//! under it and handed to the host with that judgement ([`ServerHost::deliver_member`]); one
//! that names an incarnation the store does not hold, or that its session found fenced as it
//! ran, is answered `412`, signed as a `200` is; and one whose offer would put the members past
//! `max_instances` is shed `503`, none that stands put out for it.
//!
//! The server reports what it does through the metrics port its program gives it
//! (docs/adr/0109, D16; [`HttpsServer::observed`]): each exchange by the status it was answered,
//! the exchanges it holds open, each exchange it shed and each connection it closed at accept by
//! why, and each `401` by its authenticator. [`HttpsServer::health`] says whether it takes
//! exchanges in, whether a stop is going on, and whether the stores it reads answer.

use alloc::collections::{BTreeMap, VecDeque};
use alloc::string::{String, ToString};
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicU64, Ordering};
use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::net::IpAddr;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use bytes::Bytes;
use http_body_util::Full;
use hyper::body::Incoming;
use hyper::header::{HeaderName, HeaderValue, CONTENT_TYPE as CONTENT_TYPE_NAME, HOST};
use hyper::{HeaderMap, Method, Request, Response, StatusCode};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpListener;
use tokio::sync::{Notify, Semaphore};

use sce_rust_crypto::cose::{cose_key_ed25519_required, ed25519_of_cose_key};
use sce_rust_crypto::ed25519::PUBLIC_KEY_BYTES;
use sce_rust_metrics::{
    AuthenticatorKind, Counter, Gauge, Metrics, PersonProofOutcome, ResponseStatus, ServerShed,
};

use super::freshness::{Freshness, FRESH_HEADER, USE_FRESH};
pub use super::front::address_key;
use super::front::{self, credential, declares_more, unix_millis, whole_body, Came, Front, NoBody};
use super::partly::{Untaken, PARTIAL, PARTIAL_MOST};
use super::principal::{
    AddressKey, Confirming, Edge as PersonEdge, IdentityProof, Login, PersonProof, ProofRefused,
    Proved, Unjudged,
};
use super::rate::{retry_seconds, Cidr, Edge, Verdict};
pub use super::signature::ResponseSigner;
use super::signature::{
    content_digest, digest_matches, key_of_offer, target_uri, Answered, BlobAsk, Field,
    RequestSignature, CONTENT_DIGEST_HEADER, DEFAULT_MAX_SKEW_MS, KEY_HEADER, KEY_SCHEME,
    NONCE_HEADER,
};
use super::{
    decode_install_secret, draw_epoch, entity_tag, incarnation_of, install_digest, is_epoch,
    is_path_segment, split_sequence, LinkEvent, RequestMethod, ACK_HEADER, BEARER_SCHEME,
    CONTENT_TYPE, EPOCH_HEADER, ETAG_HEADER, FIRST_HEADER, HOLD_HEADER, IF_MATCH_HEADER,
    INSTALL_SCHEME, INVALID_PROOF, JOINING_FRESH_PROOF, JOINING_PROOF, LOGIN_PATH, NOT_FRESH,
    PARTIAL_HEADER, PATH_ROOT, PROOF_REQUIRED, UNTAKEN_HEADER,
};
use crate::addressed::{self, Behind};
use crate::endpoint::{Sending, Transport, TransportFailure};
use crate::frame::{self, LinkVersion};
use crate::health::Health;
use crate::outbox::{Outboxes, Wake};
use crate::peers::{
    instance_of, EdgeRate, EdgeRates, HttpsAuthenticator, Machine, Members, OpenPeer, PeerLink,
};
use crate::router::Standing;
use crate::values::wire::{self as value_wire, Subscribe, Value as WireValue, ValueEndReason};
use crate::values::PublishedValues;
use sce_rust_crypto::blobs::HandleKey;
use sce_rust_crypto::equal::same_secret;
use sce_rust_runtime::Principal;
use sce_rust_session_store::{
    BlobStore, Exchange, Failure, Holder, Join, Joined, Joining, MembershipStore, Revocation, Terms,
};

use self::subscriptions::{Live, Owes, Refused, Subscriptions};

mod blobs;
mod subscriptions;
#[cfg(test)]
mod value_suite;

// The credentials an authenticator reads (ADR 0109, D3): the pin store of `install`, its memory
// implementation, and the reference check of `bearer` over a credential store. The store contract
// is `sce-rust-session-store`'s, whose `SqliteStore` is the durable implementation.
pub use sce_rust_crypto::credential::StoredTokens;
pub use sce_rust_session_store::{MemoryCredentials, PinStore};

/// The bounds a server keeps: deploy.yaml's keys of the accepting side, and two of the host's own
/// for shedding load.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerSettings {
    /// The path the binding is served under, before `/sce-mesh/`: empty, or `/` followed by
    /// segments, without a trailing `/`.
    pub base_path: String,
    /// deploy.yaml's `max_hold_ms`: the longest an exchange is held while the mailbox is empty.
    pub max_hold: Duration,
    /// deploy.yaml's `max_body_bytes`: the largest request body taken in.
    pub max_body_bytes: usize,
    /// deploy.yaml's `absence_ms`: how long a client may go without an exchange and stay ready.
    pub absence: Duration,
    /// deploy.yaml's `mailbox`: how many envelopes wait for one client at most.
    pub mailbox: usize,
    /// The most exchanges in flight at once; one more is answered `503`.
    pub max_exchanges: usize,
    /// The most exchanges in flight for one client; one more is answered `429`.
    pub max_exchanges_per_client: usize,
    /// What a `429` or `503` asks the client to wait (`Retry-After`, in whole seconds).
    pub retry_after: Duration,
    /// deploy.yaml's `max_clients`: the most client entries held in memory; an exchange for a name
    /// past it is answered `503` (docs/adr/0109, D1).
    pub max_clients: usize,
    /// deploy.yaml's `max_response_bytes`: the most mailbox bytes one response carries; the rest
    /// go at the next exchange (docs/adr/0109, D1).
    pub max_response_bytes: usize,
    /// The longest a TLS handshake may take; the connection is closed past it.
    pub handshake_timeout: Duration,
    /// The longest a request's head may take to arrive; the connection is closed past it.
    pub header_timeout: Duration,
    /// The longest a request's whole body may take to arrive; the exchange is answered `408`.
    pub body_timeout: Duration,
    /// The most connections open at once; one more is closed at accept.
    pub max_connections: usize,
    /// The most connections open at once from one address (an IPv4 address, an IPv6 /64); one
    /// more is closed at accept. A trusted proxy's connections, which carry many clients, are
    /// counted only toward `max_connections`.
    pub max_connections_per_address: usize,
    /// deploy.yaml's `rate:`: the edge's limiters (docs/adr/0109, D2). An exchange past one is
    /// answered `429` with `Retry-After`, the limiter's wait rounded up to a second.
    pub rates: EdgeRates,
    /// deploy.yaml's `trusted_proxies`: a connection from an address in one of these blocks has
    /// its client's address read from `Forwarded` (RFC 7239) (docs/adr/0109, D2).
    pub trusted_proxies: Vec<Cidr>,
    /// deploy.yaml's `sign:`, the key it names resolved by the host: every `200` answering a
    /// request that carries a nonce is signed by it (SCE_MESH.md section 22.9, docs/adr/0109 D9),
    /// so that a client under `verify:` tells it from what an intermediary wrote. `None` signs
    /// nothing.
    pub signer: Option<ResponseSigner>,
    /// deploy.yaml's `max_skew_ms`: how far a request's `created` may lie from the server's clock
    /// under the `key` authenticator (SCE_MESH.md section 22.9).
    pub max_skew: Duration,
    /// deploy.yaml's `fresh_ms`: the freshness step a request under the `key` authenticator is
    /// held to (docs/adr/0117, D4), its values made of a key the server draws when it is built;
    /// `None` holds a request to none.
    pub fresh: Option<Duration>,
}

/// deploy.yaml's `max_clients` when the binding sets none (docs/adr/0109, D1).
pub const DEFAULT_MAX_CLIENTS: usize = 100_000;

impl ServerSettings {
    /// What the server's front holds its connections and exchanges to ([`super::front`]).
    fn front(&self) -> front::Bounds {
        front::Bounds {
            handshake_timeout: self.handshake_timeout,
            header_timeout: self.header_timeout,
            max_connections: self.max_connections,
            max_connections_per_address: self.max_connections_per_address,
            max_exchanges: self.max_exchanges,
            rates: self.rates,
            trusted_proxies: self.trusted_proxies.clone(),
        }
    }
}

impl Default for ServerSettings {
    fn default() -> Self {
        ServerSettings {
            base_path: String::new(),
            max_hold: Duration::from_millis(u64::from(super::DEFAULT_MAX_HOLD_MS)),
            max_body_bytes: super::DEFAULT_MAX_BODY_BYTES as usize,
            absence: Duration::from_millis(u64::from(super::DEFAULT_ABSENCE_MS)),
            mailbox: super::DEFAULT_MAILBOX as usize,
            max_exchanges: 10_000,
            // The client's poller and its sender, and one more for an exchange the client gave up
            // on that the server has not yet seen end.
            max_exchanges_per_client: 3,
            retry_after: Duration::from_secs(1),
            max_clients: DEFAULT_MAX_CLIENTS,
            max_response_bytes: super::DEFAULT_MAX_BODY_BYTES as usize,
            handshake_timeout: Duration::from_secs(10),
            header_timeout: Duration::from_secs(10),
            body_timeout: Duration::from_secs(30),
            max_connections: 20_000,
            max_connections_per_address: 64,
            rates: EdgeRates::DEFAULT,
            trusted_proxies: Vec::new(),
            signer: None,
            max_skew: Duration::from_millis(u64::from(DEFAULT_MAX_SKEW_MS)),
            fresh: None,
        }
    }
}

/// Of two settings of one limiter, the one that admits less: the longer interval and the smaller
/// burst, and a limiter that is on wherever either is.
fn stricter(a: Option<EdgeRate>, b: Option<EdgeRate>) -> Option<EdgeRate> {
    match (a, b) {
        (Some(a), Some(b)) => Some(EdgeRate {
            interval_ms: a.interval_ms.max(b.interval_ms),
            burst: a.burst.min(b.burst),
        }),
        (one, None) | (None, one) => one,
    }
}

/// What a machine's peer table says of one address it listens on for the HTTPS binding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listening {
    /// The bounds: of each, the smallest any binding on the address declares, so that no binding
    /// is given more than it declared.
    pub settings: ServerSettings,
    /// The authenticator every binding on the address names.
    pub authenticator: HttpsAuthenticator,
    /// The id of the `sign` key every binding on the address names (docs/adr/0109, D9), which
    /// the program resolves in its host's key ring into [`ServerSettings::signer`]; `None` signs
    /// nothing.
    pub sign: Option<&'static str>,
    /// The peers accepted on the address: the names a server built for it binds.
    pub peers: Vec<&'static str>,
    /// The open machines accepted on the address (docs/adr/0113, D7), each with the terms its
    /// members are held to: an instance of one is bound by its pair, which no list names.
    pub open: Vec<(&'static str, Members)>,
}

impl Listening {
    /// What `machine` accepts over HTTPS on `listen` ([`PeerLink::HttpsAccept`]). `None` when no
    /// peer is accepted there, or when the bindings there name different authenticators,
    /// different `sign` keys or different freshness steps, which one server cannot keep by one
    /// rule.
    pub fn on(machine: &Machine, listen: &str) -> Option<Listening> {
        let mut found: Option<Listening> = None;
        let accepted = machine.peers.iter().map(|peer| (peer, None)).chain(
            machine
                .open_peers
                .iter()
                .map(|open| (&open.peer, Some(open.members))),
        );
        for (peer, members) in accepted {
            let PeerLink::HttpsAccept {
                listen: at,
                authenticator,
                max_hold_ms,
                max_body_bytes,
                absence_ms,
                mailbox,
                max_clients,
                max_response_bytes,
                rate,
                trusted_proxies,
                sign,
                max_skew_ms,
                fresh_ms,
                // The outbox of a durable binding is the keyed pool's, kept in its store
                // (`HttpsServer::keep_outboxes`), not a bound of the server's own.
                receipt: _,
                retain_ms: _,
                blobs: _,
            } = peer.link
            else {
                continue;
            };
            if at != listen {
                continue;
            }
            let declared = ServerSettings {
                max_hold: Duration::from_millis(u64::from(max_hold_ms)),
                max_body_bytes: usize::try_from(max_body_bytes).unwrap_or(usize::MAX),
                absence: Duration::from_millis(u64::from(absence_ms)),
                mailbox: mailbox as usize,
                max_clients: max_clients as usize,
                max_response_bytes: usize::try_from(max_response_bytes).unwrap_or(usize::MAX),
                rates: rate,
                // The build checked every block.
                trusted_proxies: trusted_proxies
                    .iter()
                    .filter_map(|block| Cidr::parse(block))
                    .collect(),
                max_skew: Duration::from_millis(u64::from(max_skew_ms)),
                fresh: fresh_ms.map(|ms| Duration::from_millis(u64::from(ms))),
                ..ServerSettings::default()
            };
            if let Some(held) = found.as_mut() {
                // docs/adr/0117, D4: a request is held to one step, or to none, by the server.
                if held.authenticator != authenticator
                    || held.sign != sign
                    || held.settings.fresh != declared.fresh
                {
                    return None;
                }
                let settings = &mut held.settings;
                settings.max_hold = settings.max_hold.min(declared.max_hold);
                settings.max_body_bytes = settings.max_body_bytes.min(declared.max_body_bytes);
                settings.absence = settings.absence.min(declared.absence);
                settings.mailbox = settings.mailbox.min(declared.mailbox);
                settings.max_clients = settings.max_clients.min(declared.max_clients);
                settings.max_response_bytes =
                    settings.max_response_bytes.min(declared.max_response_bytes);
                let (held_rates, declared_rates) = (settings.rates, declared.rates);
                settings.rates = EdgeRates {
                    address: stricter(held_rates.address, declared_rates.address),
                    client: stricter(held_rates.client, declared_rates.client),
                    failed_auth: stricter(held_rates.failed_auth, declared_rates.failed_auth),
                    new_names: stricter(held_rates.new_names, declared_rates.new_names),
                    max_tracked: held_rates.max_tracked.min(declared_rates.max_tracked),
                };
                // A proxy is trusted on the address only when every binding there trusts it.
                settings
                    .trusted_proxies
                    .retain(|block| declared.trusted_proxies.contains(block));
                settings.max_skew = settings.max_skew.min(declared.max_skew);
                match members {
                    Some(members) => held.open.push((peer.name, members)),
                    None => held.peers.push(peer.name),
                }
            } else {
                let (peers, open) = match members {
                    Some(members) => (Vec::new(), alloc::vec![(peer.name, members)]),
                    None => (alloc::vec![peer.name], Vec::new()),
                };
                found = Some(Listening {
                    settings: declared,
                    authenticator,
                    sign,
                    peers,
                    open,
                });
            }
        }
        found
    }

    /// Whether a client posting under `name` is one the address binds (docs/adr/0113, D7): a peer
    /// it lists, or an instance of an open machine it accepts, named by the pair
    /// `<machine>/<instance>`. A server built for the address takes this as its `is_bound`, so a
    /// program writes no predicate to widen.
    pub fn admits(&self, name: &str) -> bool {
        self.peers.contains(&name)
            || instance_of(name)
                .is_some_and(|(machine, _)| self.open.iter().any(|(open, _)| *open == machine))
    }
}

/// A host's check of a bearer token: `(client name, token)`, true when the token proves the name.
/// It may block, as one that reads a store does: the server runs it on its runtime's blocking pool.
pub type BearerCheck = Arc<dyn Fn(&str, &str) -> bool + Send + Sync>;

/// A host's check of a client certificate: `(client name, the certificate's DER)`, true when the
/// certificate (which TLS already verified against the deployment's client authorities) names
/// the client. It may block, as a [`BearerCheck`] may.
pub type CertificateCheck = Arc<dyn Fn(&str, &[u8]) -> bool + Send + Sync>;

/// Who may claim a name (§mesh-22.5). A binding with none is refused at deploy validation, so a
/// server is never built without one.
#[derive(Clone)]
pub enum Authenticator {
    /// `Authorization: Bearer <token>`, verified by the host; [`Authenticator::stored_tokens`]
    /// verifies the tokens a host issued into a credential store.
    Bearer(BearerCheck),
    /// `Authorization: SCE-Install <secret>`: the first secret a name brings is pinned, by its
    /// SHA-256, at the first exchange answered `200`, and no other is taken for it after. The pins
    /// are kept in the store given: [`MemoryCredentials`] forgets them when the server stops, and
    /// the next secret a name brings is pinned again; the session store's SQLite file
    /// (`SqliteStore`) keeps them across a restart.
    Install(Arc<dyn PinStore>),
    /// A TLS client certificate, required by the TLS configuration ([`server_tls`] with client
    /// authorities) and checked against the name by the host.
    Mtls(CertificateCheck),
    /// A request signed by the client's Ed25519 key (SCE_MESH.md sections 22.5 and 22.9): the
    /// name is proved by a signature its pinned key verifies, made within `max_skew` of the
    /// server's clock.
    Key(KeyPins),
}

impl Authenticator {
    /// The `bearer` authenticator whose check is `tokens` (ADR 0109, D3): a token proves a name
    /// when the credential store holds its digest for that name, not revoked and not expired.
    pub fn stored_tokens(tokens: StoredTokens) -> Self {
        Self::Bearer(Arc::new(move |name: &str, token: &str| {
            tokens.check(name, token)
        }))
    }

    /// Which authenticator it is, as the server reports a failure of it (docs/adr/0109, D16).
    pub fn kind(&self) -> AuthenticatorKind {
        match self {
            Authenticator::Bearer(_) => AuthenticatorKind::Bearer,
            Authenticator::Install(_) => AuthenticatorKind::Install,
            Authenticator::Mtls(_) => AuthenticatorKind::Mtls,
            Authenticator::Key(_) => AuthenticatorKind::Key,
        }
    }

    /// The store of pins it reads, under `install` and `key`; none under `bearer` and `mtls`,
    /// whose check is the program's.
    fn pins(&self) -> Option<&Arc<dyn PinStore>> {
        match self {
            Authenticator::Install(pins) => Some(pins),
            Authenticator::Key(keys) => Some(&keys.pins),
            Authenticator::Bearer(_) | Authenticator::Mtls(_) => None,
        }
    }
}

/// Where the `key` authenticator keeps the key each name is proved by (ADR 0109, D3 and D9): the
/// credential store's pins, a name to the `COSE_Key` of its public key as RFC 9679 takes its
/// thumbprint ([`KeyPins::pin_of`]), which names the algorithm with the key and so is never read
/// as an installation digest.
#[derive(Clone)]
pub struct KeyPins {
    pins: Arc<dyn PinStore>,
    first_use: bool,
}

impl KeyPins {
    /// Pin a name to the key that signed its first exchange answered `200` and take no other for
    /// it after (trust on first use, as `install` pins a secret). The key comes offered in
    /// `Sce-Mesh-Key`, and is taken only when it made the request's signature. An instance of an open
    /// machine ([`HttpsServer::keep_members`]) is pinned to none: its offer and its membership hold
    /// the key it joined with, and its name is free once neither stands.
    pub fn first_use(pins: Arc<dyn PinStore>) -> Self {
        KeyPins {
            pins,
            first_use: true,
        }
    }

    /// Take only a key the host registered for the name in `pins` ([`KeyPins::pin_of`]); a name
    /// pinned to none is refused.
    pub fn registered(pins: Arc<dyn PinStore>) -> Self {
        KeyPins {
            pins,
            first_use: false,
        }
    }

    /// The pin of `public_key`, which a host that registers a client's key writes for its name
    /// (`PinStore::pin`).
    pub fn pin_of(public_key: &[u8; PUBLIC_KEY_BYTES]) -> Vec<u8> {
        cose_key_ed25519_required(public_key)
    }
}

/// When a `200` may acknowledge the envelopes an exchange carried, as the host that took them in
/// says (SCE_MESH.md section 10.11: nothing is acknowledged before a checkpoint that holds it is
/// durable). The server waits as it says, and answers nothing the host has not vouched for: the
/// three answers of §mesh-22.8.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Durability {
    /// Now, once the macrosteps have run: the host's endpoint does not checkpoint, or a durable
    /// checkpoint already holds every envelope the exchange carried (a keyed pool's session, whose
    /// checkpoint is written in the run, reports this from the envelopes' receipts,
    /// [`crate::pool::Receipt`]).
    Now,
    /// Once the host reports durable a checkpoint above this number ([`HttpsServer::durable`]):
    /// the endpoint's `sealed_through()` read just before the first envelope was admitted, under
    /// the exclusion the host admits and seals under, so that every envelope admitted after it is
    /// held by a checkpoint above it. For a host whose checkpoints become durable after the call
    /// returns. One not durable within `max_hold` is answered as [`Durability::NotDurable`] is.
    After(u64),
    /// Not by this exchange: the checkpoint that would hold the envelopes was not made durable
    /// (its write failed, or a fence refused it), or the session that took them in was dropped
    /// first. The exchange is answered `503` with `Retry-After`, as load shed (§mesh-22.4): the
    /// client carries the envelopes again, the section 10.5 window drops what was taken in, and a
    /// later exchange is answered once a checkpoint holds them.
    NotDurable,
    /// Not taken in: the exchange of an instance of an open machine was made under an incarnation
    /// of its membership the store no longer holds, its member standing under `current`
    /// (docs/adr/0113, D4 and D5), as its session found when it ran the envelopes
    /// (`crate::pool::Fate::Fenced`). The exchange is answered `412`.
    Fenced { current: u64 },
}

/// What a pool says of an exchange once its sessions have run (`Pool::acknowledge`), as the server
/// waits for it: the checkpoints were written in the runs, so there is none to wait for.
impl From<crate::pool::Acknowledgement> for Durability {
    fn from(acknowledgement: crate::pool::Acknowledgement) -> Self {
        use crate::pool::Acknowledgement;
        match acknowledgement {
            Acknowledgement::Given => Durability::Now,
            Acknowledgement::Withheld => Durability::NotDurable,
            Acknowledgement::Fenced { current } => Durability::Fenced { current },
        }
    }
}

/// What a host made of an exchange whose client goes on without some of what it carried
/// ([`ServerHost::deliver_in_part`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InPart {
    /// When a `200` may acknowledge the envelopes the exchange carried, but those of
    /// [`Self::untaken`].
    pub durability: Durability,
    /// The envelopes that were not taken in, each by its place among those the exchange carried
    /// (the events [`LinkEvent::Received`] and [`LinkEvent::Addressed`], the first of them 0). The
    /// `200` names them (`Sce-Mesh-Untaken`), and the client carries them again after the
    /// server's `retry_after`. Read only where `durability` lets a `200` go.
    pub untaken: Vec<usize>,
}

/// All that the exchange carried is as the host says.
impl From<Durability> for InPart {
    fn from(durability: Durability) -> Self {
        InPart {
            durability,
            untaken: Vec::new(),
        }
    }
}

/// What a pool says of an exchange that may be taken in part (`Pool::acknowledge_in_part`), for a
/// host that handed it every envelope the exchange carried, in order.
impl From<(crate::pool::Acknowledgement, Vec<usize>)> for InPart {
    fn from((acknowledgement, untaken): (crate::pool::Acknowledgement, Vec<usize>)) -> Self {
        InPart {
            durability: acknowledgement.into(),
            untaken,
        }
    }
}

/// How the edge admitted the exchange of an instance of an open machine (docs/adr/0113, D4 and
/// D5), which the host hands its pool with each envelope the exchange carried
/// (`Pool::receive_member`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Judgement {
    /// The incarnation of the instance's membership the exchange was made under.
    pub incarnation: u64,
    /// What the store holds of the member now: that incarnation, and its low-water mark.
    pub standing: Standing,
    /// Whether the exchange confirmed an offer, ending the incarnation before it: the host tells
    /// the sessions that hold the instance (`Pool::stand`), which drop its records.
    pub confirmed: bool,
    /// The person the incarnation acts for, as the server's store holds the delegation
    /// (docs/adr/0116, D1 and D3), which the host hands its pool with each envelope
    /// (`Pool::receive_member_for`) and a document reads as `_x.principal`; `None` for an
    /// incarnation that acts for nobody, or a server that keeps no people
    /// ([`HttpsServer::keep_principals`]).
    pub acting: Option<Principal>,
}

/// The person `person`, behind the instance `instance`, as a document reads them
/// (docs/adr/0116, D3).
fn principal_of(person: &sce_rust_session_store::Person, instance: &str) -> Principal {
    Principal {
        issuer: person.issuer.clone(),
        subject: person.subject.clone(),
        proved_ms: person.proved_ms,
        method: person.method.clone(),
        instance: instance.to_string(),
    }
}

/// What the server asks of its host (§mesh-22.8): tell the endpoint what the binding observed,
/// run the macrosteps it caused, and return once they have run. What the machine sent meanwhile
/// is then in the mailboxes, which is what lets an exchange answer with the replies its own
/// request caused.
///
/// Called on a thread of tokio's blocking pool, with the events of one client each time.
/// Calls for different clients are made at once, so that their checkpoints can share a commit
/// (docs/adr/0109, D15): a host serves them side by side (a keyed pool runs different keys in
/// parallel) or takes a lock of its own. Calls for one client are made one at a time, in the
/// order the binding observed that client's events, so what the host is told of a client
/// arrives in the order it was decided. A closure that takes the events is a host whose
/// endpoint does not checkpoint.
pub trait ServerHost: Send + Sync + 'static {
    /// Hand `events` to the endpoint, in order ([`super::deliver`]), and run the machine; answer
    /// when a `200` may acknowledge the envelopes among them ([`Durability`]). The server reads
    /// the answer only for an exchange that carried envelopes: a poll waits for no checkpoint.
    fn deliver(&self, events: Vec<LinkEvent>) -> Durability;

    /// [`Self::deliver`] for an exchange of `member`, an instance of an open machine named by its
    /// pair (docs/adr/0113, D4 and D5), which its edge admitted as `judged` says: the host hands
    /// each envelope to its pool
    /// with the judgement (`Pool::receive_member`), tells the pool the member's standing when the
    /// exchange confirmed an offer (`Pool::stand`), and answers [`Durability::Fenced`] when a
    /// session found an envelope fenced. Called for an exchange that carried envelopes or
    /// confirmed an offer. A host that serves no open machine is never asked, and by default
    /// takes nothing in: the exchange is shed.
    fn deliver_member(
        &self,
        member: &str,
        events: Vec<LinkEvent>,
        judged: Judgement,
    ) -> Durability {
        let _ = (member, events, judged);
        Durability::NotDurable
    }

    /// [`Self::deliver`], or [`Self::deliver_member`] for the instance and the judgement `member`
    /// gives, for an exchange whose client goes on without some of what it carried
    /// (docs/adr/0248, the amendment of 2026-12-28 to D5; `Sce-Mesh-Partial`): the host may say of
    /// single envelopes that they were not taken in (`Pool::acknowledge_in_part`), and the rest is
    /// acknowledged. A host that does not say it takes the exchange whole or not at all, which is
    /// what this does by default.
    fn deliver_in_part(&self, events: Vec<LinkEvent>, member: Option<(&str, Judgement)>) -> InPart {
        match member {
            None => self.deliver(events),
            Some((member, judged)) => self.deliver_member(member, events, judged),
        }
        .into()
    }
}

impl<F: Fn(Vec<LinkEvent>) + Send + Sync + 'static> ServerHost for F {
    fn deliver(&self, events: Vec<LinkEvent>) -> Durability {
        self(events);
        Durability::Now
    }
}

const HELD: &str = "the server's state is never left mid-update: nothing in it panics while held";

/// One client's mailbox and presence.
struct Client {
    /// The incarnation this mailbox numbers in (section 22.3): drawn when the entry was made with
    /// its mailbox empty, so an entry removed and made again numbers anew in another, as does the
    /// mailbox of an instance whose next incarnation was confirmed ([`Mailboxes::stand_under`]).
    epoch: String,
    /// The latest incarnation of its instance's membership an exchange was admitted under, or an
    /// envelope was written for; `None` before one, and for a client that is no instance.
    under: Option<u64>,
    /// Who the incarnation `under` acts for, `None` where nothing said it: an envelope whose address
    /// was given for somebody is put in only while they are the one (docs/adr/0116, the amendment of
    /// 2026-12-28).
    behind: Option<Behind>,
    /// The envelopes not yet acknowledged, by number, oldest first; the numbers are consecutive.
    entries: VecDeque<(u64, Vec<u8>)>,
    /// The member of a group each entry that names one is for, by the entry's number
    /// (§mesh-22.2): what the client, the group's relay, forwards to that member alone.
    members: BTreeMap<u64, String>,
    /// The version of the binding the client's last exchange posted under (§mesh-22.1), which
    /// decides how a response writes the mailbox; `None` before its first.
    version: Option<LinkVersion>,
    /// The number the next envelope gets; the first is 1.
    next: u64,
    ready: bool,
    in_flight: usize,
    last_seen: Instant,
    arrived: Arc<Notify>,
    /// The client's order (docs/adr/0109, D15): held while its readiness is decided and the host
    /// is told, so what the host is told of this client arrives in the order it was decided,
    /// while other clients' exchanges reach the host at once.
    order: Arc<tokio::sync::Mutex<()>>,
}

impl Client {
    fn new(epoch: String) -> Self {
        Client {
            epoch,
            under: None,
            behind: None,
            entries: VecDeque::new(),
            members: BTreeMap::new(),
            version: None,
            next: 1,
            ready: false,
            in_flight: 0,
            last_seen: Instant::now(),
            arrived: Arc::new(Notify::new()),
            order: Arc::new(tokio::sync::Mutex::new(())),
        }
    }

    /// The next incarnation of its instance begins: the mailbox lets go of what it was filled with
    /// for the last, and numbers anew in `epoch`.
    fn begin_incarnation(&mut self, epoch: String) {
        self.entries.clear();
        self.members.clear();
        self.next = 1;
        self.epoch = epoch;
    }

    /// Whether the entry holds nothing the server owes or is doing for the client (docs/adr/0109,
    /// D1): its mailbox is empty, no exchange of it is in flight, it is not ready, and nothing
    /// holds or waits for its order. Such an entry is removed; one whose order is held is not,
    /// so an entry made again for the client never tells the host beside one still telling it.
    fn holds_nothing(&self) -> bool {
        self.entries.is_empty()
            && self.in_flight == 0
            && !self.ready
            && Arc::strong_count(&self.order) == 1
    }

    /// The numbered envelopes a response in `version` carries: the oldest first, as many as fit in
    /// `most` bytes, and always the first, so that an envelope larger than the bound still leaves
    /// (docs/adr/0109, D1). The rest go at the next exchange. Under `framed` each is a link frame
    /// that names the member its entry is for, if any (§mesh-22.2); under `bare`, which has no
    /// place for a member, each is the envelope as it is.
    fn response(&self, most: usize, version: LinkVersion) -> (Option<u64>, Vec<u8>) {
        let mut body = Vec::new();
        for (number, envelope) in &self.entries {
            let message = match version {
                LinkVersion::Bare => envelope.clone(),
                LinkVersion::Framed => {
                    framed(envelope, self.members.get(number).map(String::as_str))
                }
            };
            if !body.is_empty() && body.len().saturating_add(message.len()) > most {
                break;
            }
            body.extend_from_slice(&message);
        }
        (self.entries.front().map(|(number, _)| *number), body)
    }

    /// Drop what `ack` acknowledges (§mesh-22.3), when `epoch`, the incarnation the request says
    /// its acknowledgement counts in, is `current`, the incarnation this mailbox numbers in. An
    /// acknowledgement of another incarnation, or of none, counts in a numbering this mailbox
    /// does not hold, and drops nothing.
    fn acknowledge(&mut self, ack: u64, epoch: Option<&str>, current: &str) {
        if epoch != Some(current) {
            return;
        }
        while self
            .entries
            .front()
            .is_some_and(|(number, _)| *number <= ack)
        {
            self.entries.pop_front();
        }
        self.members = self.members.split_off(&ack.saturating_add(1));
    }
}

/// `envelope` as a link frame for `member` alone, or for the group (§mesh-22.2). An envelope
/// larger than a frame holds, which no core's envelope is, is written as it is, so that the client
/// hands its core bytes it reports as an envelope that does not decode rather than losing them
/// unseen.
fn framed(envelope: &[u8], member: Option<&str>) -> Vec<u8> {
    frame::frame(envelope, member).unwrap_or_else(|_| envelope.to_vec())
}

/// A body of `bare` envelopes, `body`, written in `version` (§mesh-22.2): under `framed` each
/// envelope in a link frame for the group, as a durable client's outbox, which holds no member,
/// is answered.
fn written_in(body: Vec<u8>, version: LinkVersion) -> Vec<u8> {
    match version {
        LinkVersion::Bare => body,
        LinkVersion::Framed => {
            let mut framed_body = Vec::new();
            for envelope in split_sequence(&body) {
                framed_body.extend_from_slice(&framed(&envelope, None));
            }
            framed_body
        }
    }
}

/// Every client's mailbox, shared by the server and the transport the endpoint sends through.
struct Mailboxes {
    capacity: usize,
    /// The most entries held at once (deploy.yaml's `max_clients`).
    max_clients: usize,
    clients: Mutex<HashMap<String, Client>>,
    /// The outboxes of the clients whose binding is durable (docs/adr/0109, D10), which a keyed
    /// pool keeps in its store ([`HttpsServer::keep_outboxes`]): such a client's mailbox is its
    /// outbox, and the entry here keeps only its presence.
    durable: OnceLock<Arc<Outboxes>>,
}

impl Mailboxes {
    /// The outboxes, when `client`'s binding keeps a durable one.
    fn outboxes_of(&self, client: &str) -> Option<&Arc<Outboxes>> {
        self.durable.get().filter(|outboxes| outboxes.keeps(client))
    }
}

/// Why no entry could be made for a client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NoEntry {
    /// The server holds `max_clients` entries.
    Full,
    /// No incarnation could be drawn for the new mailbox.
    Unrandom,
}

impl NoEntry {
    /// Why an exchange that could make no entry is shed (docs/adr/0109, D16).
    fn shed(self) -> ServerShed {
        match self {
            NoEntry::Full => ServerShed::MaxClients,
            NoEntry::Unrandom => ServerShed::RandomSource,
        }
    }
}

impl Mailboxes {
    fn lock(&self) -> MutexGuard<'_, HashMap<String, Client>> {
        self.clients.lock().expect(HELD)
    }

    /// `name`'s entry in `clients`, made with a fresh incarnation when there is none and fewer
    /// than `max_clients` are held (docs/adr/0109, D1).
    fn entry<'a>(
        &self,
        clients: &'a mut HashMap<String, Client>,
        name: &str,
    ) -> Result<&'a mut Client, NoEntry> {
        let held = clients.len();
        match clients.entry(name.to_string()) {
            Entry::Occupied(found) => Ok(found.into_mut()),
            Entry::Vacant(_) if held >= self.max_clients => Err(NoEntry::Full),
            Entry::Vacant(vacant) => {
                let epoch = draw_epoch().map_err(|_| NoEntry::Unrandom)?;
                Ok(vacant.insert(Client::new(epoch)))
            }
        }
    }

    /// An exchange of the instance `name` was admitted under `incarnation` of its membership,
    /// which stood, or which the exchange `confirmed`. A mailbox filled for the incarnation before
    /// it is let go of, and numbers anew in `epoch`: what was sent to one incarnation is never given
    /// to the next, which may act for another person (docs/adr/0116, D1). What a session put in the
    /// mailbox before any exchange of an incarnation that stood reached it stays. An incarnation
    /// before the latest changes nothing. A durable client's outbox ends in the store
    /// ([`Outboxes::open`]). `behind` is who the store says it acts for.
    fn stand_under(
        &self,
        name: &str,
        incarnation: u64,
        behind: Option<Behind>,
        confirmed: bool,
        epoch: String,
    ) {
        let mut clients = self.lock();
        // The exchange is in flight, so its entry is held; one whose connection closed meanwhile
        // may have been the last to hold it, and it then held nothing.
        let Some(client) = clients.get_mut(name) else {
            return;
        };
        if client.under > Some(incarnation) {
            return;
        }
        if client.under == Some(incarnation) {
            client.behind = behind.or(client.behind);
            return;
        }
        client.behind = behind;
        let last = client.under.replace(incarnation);
        if last.is_some() || confirmed {
            client.begin_incarnation(epoch);
        }
    }

    /// Remove every entry that holds nothing (docs/adr/0109, D1): what a client that made an
    /// exchange and went away cost the server ends once it is absent.
    fn sweep(&self) {
        self.lock().retain(|_, client| !client.holds_nothing());
    }
}

/// The core's side of the server: what the machine sends a client waits in its mailbox, numbered
/// in arrival order and bounded by `mailbox` (§mesh-22.3).
#[derive(Clone)]
pub struct MailboxTransport {
    mailboxes: Arc<Mailboxes>,
}

impl Transport for MailboxTransport {
    fn transmit(&mut self, peer: &str, bytes: &[u8]) -> Result<(), TransportFailure> {
        self.put(peer, None, Sending::new(bytes))
    }

    /// The envelope waits for the incarnation it was written for alone (docs/adr/0116, D1): one
    /// written for an incarnation the instance no longer stands under is refused for good, and one
    /// written for a later one than any that filled the mailbox begins it. One whose address says for
    /// whom it was given waits for nobody else (the amendment of 2026-12-28).
    fn transmit_attempt(
        &mut self,
        peer: &str,
        sending: Sending<'_>,
    ) -> Result<(), TransportFailure> {
        self.put(peer, None, sending)
    }

    /// The answer to a causal vector, to the one member `member` of the group the client `peer`
    /// realises (docs/adr/0085, section 3.4): it waits in `peer`'s mailbox, and leaves in a link
    /// frame that names the member (§mesh-22.2), which the client, the group's relay, forwards to
    /// that member alone. Refused unless the client posts under `framed`: a response of `bare`
    /// has no place for the member, and the relay would send the answer to the whole group.
    fn transmit_to(
        &mut self,
        peer: &str,
        member: &str,
        bytes: &[u8],
    ) -> Result<(), TransportFailure> {
        self.put(peer, Some(member), Sending::new(bytes))
    }
}

/// A send whose mailbox could draw no incarnation to number in.
fn no_epoch(peer: &str) -> TransportFailure {
    TransportFailure {
        retryable: false,
        message: Some(alloc::format!(
            "no incarnation could be drawn for the mailbox of {peer}"
        )),
        queue_full: None,
    }
}

impl MailboxTransport {
    /// Put the envelope of `sending` in `peer`'s mailbox, for `member` alone when it names one,
    /// written for the incarnation `under` of the instance `peer` is, when the machine knew it, and
    /// for whom its address was given.
    fn put(
        &self,
        peer: &str,
        member: Option<&str>,
        sending: Sending<'_>,
    ) -> Result<(), TransportFailure> {
        let Sending {
            bytes,
            under,
            behind,
            addressed,
            ..
        } = sending;
        // docs/adr/0109, D10: a durable client's mailbox is its outbox, appended to only by the
        // write that keeps the checkpoint which holds the envelope; one handed to the transport
        // would be answered from nowhere, so it is refused aloud.
        if self.mailboxes.outboxes_of(peer).is_some() {
            return Err(TransportFailure {
                retryable: false,
                message: Some(alloc::format!(
                    "the binding to {peer} keeps a durable outbox, which only a checkpoint's \
                     write appends to"
                )),
                queue_full: None,
            });
        }
        let mut clients = self.mailboxes.lock();
        let framed = clients
            .get(peer)
            .is_some_and(|client| client.version == Some(LinkVersion::Framed));
        if member.is_some() && !framed {
            return Err(TransportFailure {
                retryable: false,
                message: Some(alloc::format!(
                    "{peer} does not post under version {} of the binding, whose frames alone \
                     name a member",
                    LinkVersion::Framed.to_underlying()
                )),
                queue_full: None,
            });
        }
        // docs/adr/0116, the amendment of 2026-12-28: judged before an entry is made, by the later of
        // the two standings, what the mailbox was told and what the machine was: an envelope for
        // somebody waits for nobody to come.
        let stands = match clients.get(peer) {
            Some(client) if client.under > under => client.behind,
            Some(client) if client.under == under => client.behind.or(behind),
            _ => behind,
        };
        if let Some(why) = addressed::refusal(addressed, stands) {
            return Err(TransportFailure::of_an_address(why));
        }
        let client = match self.mailboxes.entry(&mut clients, peer) {
            Ok(client) => client,
            Err(NoEntry::Unrandom) => return Err(no_epoch(peer)),
            Err(NoEntry::Full) => {
                return Err(TransportFailure {
                    retryable: false,
                    message: Some(alloc::format!(
                        "the server holds {} clients, the most it holds, and {peer} is not one of \
                         them",
                        self.mailboxes.max_clients
                    )),
                    queue_full: None,
                })
            }
        };
        if let Some(under) = under.filter(|under| client.under != Some(*under)) {
            if client.under > Some(under) {
                return Err(TransportFailure::of_an_ended_incarnation());
            }
            // The machine was told of the incarnation before an exchange of it reached the server
            // (one restored in another process, or a mailbox made again). What an instance no
            // incarnation is known of was put in stays, as at an exchange that was admitted.
            if client.under.is_some() {
                let epoch = draw_epoch().map_err(|_| no_epoch(peer))?;
                client.begin_incarnation(epoch);
            }
            client.under = Some(under);
            client.behind = behind;
        }
        if client.entries.len() >= self.mailboxes.capacity {
            return Err(TransportFailure {
                retryable: false,
                message: Some(alloc::format!("the mailbox of {peer} is full")),
                queue_full: Some(u32::try_from(client.entries.len()).unwrap_or(u32::MAX)),
            });
        }
        if let Some(member) = member {
            client.members.insert(client.next, member.to_string());
        }
        client.entries.push_back((client.next, bytes.to_vec()));
        client.next += 1;
        client.arrived.notify_waiters();
        Ok(())
    }
}

/// How many names are proved at once. A failure counts against its rate once the proof was judged,
/// so this many guesses at most are judged past the rate (docs/adr/0109, D2). The store answers the
/// reads of pins one after another and a signature keeps a core busy, so more would be judged no
/// sooner.
const PROOFS_AT_ONCE: usize = 16;

struct Shared {
    settings: ServerSettings,
    authenticator: Authenticator,
    /// A place for each name that may be proved now, [`PROOFS_AT_ONCE`] of them.
    proving: Arc<Semaphore>,
    /// The freshness step of `settings.fresh` under the key the server drew (docs/adr/0117, D4).
    fresh: Option<Freshness>,
    is_bound: Box<dyn Fn(&str) -> bool + Send + Sync>,
    host: Arc<dyn ServerHost>,
    mailboxes: Arc<Mailboxes>,
    /// What it accepts and from whom: its connections, the exchanges in flight, the edge's
    /// limiters, its stop and what it reports to ([`super::front`]).
    front: Arc<Front>,
    /// The last checkpoint the host reported durable ([`HttpsServer::durable`]), and the signal
    /// an exchange waiting for one wakes on.
    durable_through: AtomicU64,
    durable_reported: Notify,
    /// The members of the open machines the server binds the instances of
    /// ([`HttpsServer::keep_members`]).
    members: OnceLock<OpenMembers>,
    /// The port and terms of the people behind instances ([`HttpsServer::keep_principals`]).
    principals: OnceLock<Principals>,
    /// The subscriptions to the values the server's sessions publish
    /// ([`HttpsServer::keep_subscriptions`]).
    subscriptions: OnceLock<Arc<Subscriptions>>,
    /// What its clients may ask of the store's blobs ([`HttpsServer::keep_blobs`]).
    blobs: OnceLock<blobs::Kept>,
}

/// The members of the open machines a server binds the instances of (docs/adr/0113, D4): the
/// store that keeps them, which its pool keeps its sessions in, and the terms each machine's
/// members are held to.
struct OpenMembers {
    store: Arc<dyn MembershipStore>,
    terms: HashMap<String, Terms>,
    /// The server machine the instances join: the first part of every challenge a proof of a
    /// person is made for (docs/adr/0116, D2).
    server: String,
}

/// The port the proofs of a person are judged by and, of each open machine whose instances act for
/// people, the terms they are held to (docs/adr/0116, D2 and D6), given by
/// [`HttpsServer::keep_principals`].
struct Principals {
    port: Arc<dyn IdentityProof>,
    logins: HashMap<String, Login>,
    addresses: AddressKey,
}

impl Shared {
    /// Load shed for `reason` (SCE_MESH.md section 22.4): `status`, a `429` or `503`, with
    /// `Retry-After` asking for `wait`, reported as a shed of its reason (docs/adr/0109, D16).
    fn shed(&self, reason: ServerShed, status: ResponseStatus, wait: Duration) -> Answer {
        self.front.shed(reason);
        shed(status, wait)
    }

    /// A `401` naming the authenticator's scheme, reported as a failure of the authenticator
    /// (docs/adr/0109, D16).
    fn unauthorized(&self) -> Answer {
        self.front.metrics().count(
            Counter::AuthenticationFailures {
                authenticator: self.authenticator.kind(),
            },
            1,
        );
        unauthorized(&self.authenticator)
    }

    /// Whether `body` is the one its request was signed with, as the `Content-Digest` its signature
    /// covers says: under an authenticator that asks for no signature, any is.
    fn is_signed(&self, digest: Option<&str>, body: &[u8]) -> bool {
        !matches!(self.authenticator, Authenticator::Key(_))
            || digest.is_some_and(|digest| digest_matches(digest, body))
    }

    /// The present value of the freshness step for `name` (docs/adr/0117, D4), when the server
    /// holds requests to one: under the `key` authenticator, whose signature covers it.
    fn present_value(&self, name: &str) -> Option<String> {
        match (&self.fresh, &self.authenticator) {
            (Some(fresh), Authenticator::Key(_)) => Some(fresh.value(name, unix_millis())),
            _ => None,
        }
    }

    /// The present value of the freshness step for `name` when a request of it that signs
    /// `carried` (none when it carries no value) is not taken now (docs/adr/0117, D4); `None`
    /// when it is, or when the server holds requests to no step.
    fn refusing(&self, name: &str, carried: Option<&str>) -> Option<String> {
        let now = unix_millis();
        match (&self.fresh, &self.authenticator) {
            (Some(fresh), Authenticator::Key(_)) if !fresh.admits(name, carried, now) => {
                Some(fresh.value(name, now))
            }
            _ => None,
        }
    }

    /// Ask the edge `judge` at the server's clock.
    fn edge<T>(&self, judge: impl FnOnce(&mut Edge, i64) -> T) -> T {
        self.front.edge(judge)
    }
}

/// The server: its mailboxes, its authenticator, and the host it tells.
#[derive(Clone)]
pub struct HttpsServer {
    shared: Arc<Shared>,
}

impl HttpsServer {
    /// A server with `settings`, letting a client in by `authenticator` when `is_bound` names it
    /// (the machine has a binding to it), and telling `host` what happens. Its mailboxes start
    /// empty, each numbering in an incarnation drawn from the operating system's random source
    /// when it is made; refused when the source could not be read now.
    pub fn new(
        settings: ServerSettings,
        authenticator: Authenticator,
        is_bound: impl Fn(&str) -> bool + Send + Sync + 'static,
        host: impl ServerHost,
    ) -> Result<Self, crate::tls::Error> {
        Self::observed(
            settings,
            authenticator,
            is_bound,
            host,
            sce_rust_metrics::none(),
        )
    }

    /// [`Self::new`], reporting what the server does to `metrics` (docs/adr/0109, D16).
    pub fn observed(
        settings: ServerSettings,
        authenticator: Authenticator,
        is_bound: impl Fn(&str) -> bool + Send + Sync + 'static,
        host: impl ServerHost,
        metrics: Arc<dyn Metrics>,
    ) -> Result<Self, crate::tls::Error> {
        // Every mailbox draws its incarnation from the source: one that cannot be read refuses
        // the server now, not its first client.
        draw_epoch()?;
        // docs/adr/0117, D4: the key the values of the freshness step are made of is the server's
        // own, drawn now and given to nobody.
        let fresh = settings.fresh.map(Freshness::draw).transpose()?;
        let mailboxes = Arc::new(Mailboxes {
            capacity: settings.mailbox,
            max_clients: settings.max_clients,
            clients: Mutex::new(HashMap::new()),
            durable: OnceLock::new(),
        });
        let front = Arc::new(Front::new(settings.front(), metrics));
        Ok(HttpsServer {
            shared: Arc::new(Shared {
                settings,
                authenticator,
                proving: Arc::new(Semaphore::new(PROOFS_AT_ONCE)),
                fresh,
                is_bound: Box::new(is_bound),
                host: Arc::new(host),
                mailboxes,
                front,
                durable_through: AtomicU64::new(0),
                durable_reported: Notify::new(),
                members: OnceLock::new(),
                principals: OnceLock::new(),
                subscriptions: OnceLock::new(),
                blobs: OnceLock::new(),
            }),
        })
    }

    /// What the server says of itself to the program's readiness check (docs/adr/0109, D16): it
    /// accepts until [`Self::stop`] is called, is stopping while an exchange it took in before is
    /// still in flight, and its stores are reachable when each it reads answers a read now: the
    /// pool's store, when it answers durable clients from their outboxes
    /// ([`Self::keep_outboxes`]), and the pin store of `install` and `key`. A `bearer` or `mtls`
    /// check is the program's, which reads its own store. The reads block for as long as a store
    /// does, so a program on an asynchronous runtime calls this on its blocking pool
    /// (`tokio::task::spawn_blocking`).
    pub fn health(&self) -> Health {
        let shared = &self.shared;
        let stopping = shared.front.is_stopping();
        let outboxes = shared
            .mailboxes
            .durable
            .get()
            .is_none_or(|outboxes| outboxes.store_answers());
        // A name no client posts under, since it is no path segment: the read is the store's
        // answer and nothing else.
        let pins = shared
            .authenticator
            .pins()
            .is_none_or(|pins| pins.pinned("").is_ok());
        Health {
            accepting: !stopping,
            stopping: stopping && shared.front.in_flight() > 0,
            store_reachable: outboxes && pins,
        }
    }

    /// Answer the clients whose binding is durable from `outboxes`, the outboxes a keyed pool
    /// keeps in its store (`Pool::outboxes`; docs/adr/0109, D10; SCE_MESH.md section 22.3): such
    /// a client's exchange opens its outbox, its acknowledgement deletes in the store, and its
    /// response carries what the outbox holds, numbered in the outbox's incarnation, which a
    /// restart keeps. An append wakes the client's held exchange. Given once, before the server
    /// serves; a second call is ignored.
    pub fn keep_outboxes(&self, outboxes: Arc<Outboxes>) {
        let mailboxes = Arc::clone(&self.shared.mailboxes);
        let wake: Wake = Arc::new(move |client: &str| {
            if let Some(held) = mailboxes.lock().get(client) {
                held.arrived.notify_waiters();
            }
        });
        if self
            .shared
            .mailboxes
            .durable
            .set(Arc::clone(&outboxes))
            .is_ok()
        {
            outboxes.watch(wake);
        }
    }

    /// Bind the instances of the open machines `machine` is bound to (docs/adr/0113, D4) by their
    /// memberships in `store`, the store its pool keeps its sessions in (`KeptIn::members`):
    /// a join is offered an incarnation (`ETag`), an exchange that names one (`If-Match`) is
    /// admitted under it or fenced (`412`), and one past the machine's `max_instances` is shed.
    /// Given once, before the server serves; a second call is ignored.
    pub fn keep_members(&self, store: Arc<dyn MembershipStore>, machine: &Machine) {
        self.keep_members_under(store, machine, |open| open.members.terms());
    }

    /// [`Self::keep_members`], the members of each open machine held to what `terms` says of it: for
    /// a host whose operator states a shorter lease or fewer members than the deployment
    /// (docs/adr/0117, point 10 of the amendment of 2026-12-27). A number past the deployment's is
    /// more than a session of `machine` was built to hold.
    pub fn keep_members_under(
        &self,
        store: Arc<dyn MembershipStore>,
        machine: &Machine,
        terms: impl Fn(&OpenPeer) -> Terms,
    ) {
        let terms = machine
            .open_peers
            .iter()
            .map(|open| (open.peer.name.to_string(), terms(open)))
            .collect();
        let _ = self.shared.members.set(OpenMembers {
            store,
            terms,
            server: machine.name.to_string(),
        });
    }

    /// Serve the subscriptions of the instances of the open machines `machine` is bound to, to the
    /// values its sessions publish, kept in `values` (`Pool::values`; docs/adr/0152, D3 to D5 and
    /// D9): each `valueSubscribe` a request carries is judged in the store under the instance's
    /// incarnation and its audience, a response carries what each subscription it names is owed
    /// after the mailbox, in one budget, and a change a write keeps wakes the held exchange of
    /// each client whose cursor is below it. Needs the members ([`Self::keep_members`]); a machine
    /// that is no keyed pool publishes nothing, and the call is ignored. Given once, before the
    /// server serves; a second call is ignored.
    pub fn keep_subscriptions(&self, values: Arc<PublishedValues>, machine: &Machine) {
        let mailboxes = Arc::clone(&self.shared.mailboxes);
        let wake = move |client: &str| {
            if let Some(held) = mailboxes.lock().get(client) {
                held.arrived.notify_waiters();
            }
        };
        if let Some(subscriptions) = Subscriptions::new(values, machine, wake) {
            let _ = self.shared.subscriptions.set(subscriptions);
        }
    }

    /// Serve the blob routes of the clients `machine` is bound to (docs/adr/0153, D6; SCE_MESH.md
    /// section 22.10): each uploads to, downloads from and lets go of the blobs it has a grant of in
    /// `store`, the one the machine's pool keeps its sessions in, by handles made under `handles`,
    /// the key the pool's are ([`HandleKey::from_keyring`]), within what its binding declares under
    /// `blobs:`. The transfers of an instance of an open machine need its members
    /// ([`Self::keep_members`]). Given once, before the server serves; a second call is ignored.
    pub fn keep_blobs(&self, store: Arc<dyn BlobStore>, handles: &HandleKey, machine: &Machine) {
        let _ = self
            .shared
            .blobs
            .set(blobs::Kept::new(&store, handles, machine));
    }

    /// Judge the proofs of a person an instance's join says will follow (`Sce-Mesh-Joining:
    /// proof`, docs/adr/0116, D2) by `port`, for the instances of each open machine `logins`
    /// names, under its terms: such a join is offered an incarnation that waits `login_ms`
    /// ([`Edge::join`](super::principal::Edge::join)), and only the exchange under it whose body is a
    /// proof the port judges good for that offer, made for the key that signed the exchange,
    /// confirms it, binding the person to the incarnation until `person_ttl_ms`
    /// ([`Edge::confirm`](super::principal::Edge::confirm)). `addresses` makes the tag by which an
    /// address of the instance names them from then on (docs/adr/0116, the amendment of
    /// 2026-12-28), and is kept by the store of the members ([`AddressKey::keep`]), so that every
    /// start over it, and every server of it, makes the same. Needs the `key`
    /// authenticator, whose signature names the key. Where a proof is required
    /// ([`PersonProof::Required`]), a join that announces none is refused `401` with the error
    /// `proof_required`, and an exchange under an incarnation that acts for nobody is fenced. Given
    /// once, before the server serves; a second call is ignored.
    pub fn keep_principals(
        &self,
        port: Arc<dyn IdentityProof>,
        logins: impl IntoIterator<Item = (String, Login)>,
        addresses: AddressKey,
    ) {
        let _ = self.shared.principals.set(Principals {
            port,
            logins: logins.into_iter().collect(),
            addresses,
        });
    }

    /// Stop the server in order (docs/adr/0109, D10): accept no connection more, answer every
    /// new exchange `503` with `Retry-After`, as load shed (SCE_MESH.md section 22.4), and answer
    /// every held exchange at once with what its mailbox holds; then wait, at most `within`, for
    /// the exchanges in flight to end. Answers whether they all did. What an exchange in flight
    /// carried is still handed to the host, which answers it as it stands; the host stops its
    /// pool after this (`Pool::stop`).
    pub async fn stop(&self, within: Duration) -> bool {
        self.shared.front.stop(within).await
    }

    /// The transport the host builds its endpoint on.
    pub fn transport(&self) -> MailboxTransport {
        MailboxTransport {
            mailboxes: Arc::clone(&self.shared.mailboxes),
        }
    }

    /// The incarnation `client`'s mailbox numbers in (`Sce-Mesh-Epoch`, §mesh-22.3), while the
    /// server holds an entry for it.
    pub fn epoch_of(&self, client: &str) -> Option<String> {
        self.shared
            .mailboxes
            .lock()
            .get(client)
            .map(|held| held.epoch.clone())
    }

    /// How many client entries the server holds (docs/adr/0109, D1).
    pub fn clients(&self) -> usize {
        self.shared.mailboxes.lock().len()
    }

    /// The host reported the checkpoint `through`, and every one before it, durable to its
    /// endpoint (`Endpoint::durable`, SCE_MESH.md section 10.11): an exchange whose envelopes such
    /// a checkpoint holds is answered now. A host whose endpoint checkpoints calls this after each
    /// report, from any thread.
    pub fn durable(&self, through: u64) {
        self.shared
            .durable_through
            .fetch_max(through, Ordering::AcqRel);
        self.shared.durable_reported.notify_waiters();
    }

    /// Accept on `listener` until it fails, or until the server is stopped ([`Self::stop`]),
    /// which answers an error of kind `Interrupted`, with TLS from `tls` (or none, for a loopback
    /// test), serving each connection on a task of its own, and watch for absent clients
    /// meanwhile.
    ///
    /// A connection past `max_connections`, or past `max_connections_per_address` from its
    /// address, is closed at accept, and one whose TLS handshake takes longer than
    /// `handshake_timeout` is closed (docs/adr/0109, D1).
    pub async fn serve(
        &self,
        listener: TcpListener,
        tls: Option<Arc<rustls::ServerConfig>>,
    ) -> std::io::Error {
        let watcher = AbortOnDrop(tokio::spawn({
            let server = self.clone();
            async move { server.watch_absence().await }
        }));
        let error = front::serve(self.clone(), listener, tls).await;
        drop(watcher);
        error
    }

    /// Serve the exchanges of one connection the host accepted (and, for TLS, already
    /// handshook), whose client presented `certificate` (DER), until it closes. A request head
    /// that takes longer than `header_timeout` closes the connection (docs/adr/0109, D1). A host
    /// that accepts itself runs [`watch_absence`](Self::watch_absence) beside it, and bounds its
    /// connections and handshakes as [`serve`](Self::serve) does.
    ///
    /// The connection's remote address is not known here, so its exchanges are held to no
    /// limiter of the address (docs/adr/0109, D2); a host that accepts itself and knows it calls
    /// [`serve_accepted`](Self::serve_accepted).
    ///
    /// The connection is one the client reached under `https://` (the host's TLS, or a proxy's in
    /// front of it), which is the scheme a request's target URI is read in (SCE_MESH.md section
    /// 22.9).
    pub async fn serve_connection<S>(&self, stream: S, certificate: Option<Vec<u8>>)
    where
        S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        self.serve_from(stream, certificate, None).await;
    }

    /// [`serve_connection`](Self::serve_connection) for a connection from `remote`: its
    /// exchanges are held to the edge's limits of the address (docs/adr/0109, D2), read from
    /// `Forwarded` when `remote` is a trusted proxy.
    pub async fn serve_accepted<S>(&self, stream: S, certificate: Option<Vec<u8>>, remote: IpAddr)
    where
        S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        self.serve_from(stream, certificate, Some(remote)).await;
    }

    async fn serve_from<S>(&self, stream: S, certificate: Option<Vec<u8>>, remote: Option<IpAddr>)
    where
        S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        let came = Came {
            certificate: certificate.map(Arc::new),
            remote,
            scheme: "https",
        };
        front::serve_stream(self.clone(), stream, came).await;
    }

    /// Tell the host, once per edge, of every ready client whose last exchange ended longer ago
    /// than `absence` and that has none in flight: SCE_MESH.md section 16.7 row 1; then remove
    /// every entry that holds nothing (docs/adr/0109, D1). Runs until dropped. This is the
    /// server's half of readiness in §mesh-22.4: an exchange in flight counts as presence, and a
    /// mailbox that holds envelopes stays.
    pub async fn watch_absence(&self) {
        let absence = self.shared.settings.absence;
        let every = (absence / 4).clamp(Duration::from_millis(10), Duration::from_secs(1));
        let mut ticker = tokio::time::interval(every);
        let is_absent = |client: &Client| {
            client.ready && client.in_flight == 0 && client.last_seen.elapsed() >= absence
        };
        loop {
            ticker.tick().await;
            let absent: Vec<(String, Arc<tokio::sync::Mutex<()>>)> = self
                .shared
                .mailboxes
                .lock()
                .iter()
                .filter(|&(_, client)| is_absent(client))
                .map(|(name, client)| (name.clone(), Arc::clone(&client.order)))
                .collect();
            // docs/adr/0109, D15: each client's absence is decided and told under its own
            // order, decided again once the order is held, since an exchange of the client may
            // have come between; other clients' exchanges reach the host meanwhile.
            for (name, order) in absent {
                let _told = order.lock().await;
                let lost = match self.shared.mailboxes.lock().get_mut(&name) {
                    Some(client) if Arc::ptr_eq(&client.order, &order) && is_absent(client) => {
                        client.ready = false;
                        true
                    }
                    _ => false,
                };
                if lost {
                    let reason =
                        alloc::format!("no exchange for more than {} ms", absence.as_millis());
                    tell(&self.shared, alloc::vec![LinkEvent::Lost(name, reason)]).await;
                }
            }
            // An entry whose order is held or waited for is not removed (`holds_nothing`), so
            // none is removed between an exchange deciding its client ready and the host being
            // told.
            self.shared.mailboxes.sweep();
            // docs/adr/0152, D5: an absent client costs its subscriptions' records and no more.
            if let Some(subscriptions) = self.shared.subscriptions.get() {
                let present: HashSet<String> =
                    self.shared.mailboxes.lock().keys().cloned().collect();
                subscriptions.keep_only(&present);
            }
        }
    }
}

impl front::Behind for HttpsServer {
    type Body = blobs::Carried;

    fn front(&self) -> &Arc<Front> {
        &self.shared.front
    }

    async fn answer(self, request: Request<Incoming>, came: Came) -> Response<blobs::Carried> {
        let front = Arc::clone(&self.shared.front);
        if let Some(route) = blobs::route(&self.shared, &request) {
            return blobs::transfer(self.shared, route, request, came).await;
        }
        let answered = exchange(self.shared, request, came).await;
        // docs/adr/0109, D16: every exchange the server answers, by the status of its answer,
        // counted before the answer leaves.
        front.metrics().count(
            Counter::ServerExchanges {
                status: answered.status,
            },
            1,
        );
        answered.response.map(blobs::Carried::Whole)
    }
}

/// Aborts a task when dropped, so that what [`HttpsServer::serve`] started ends with it.
struct AbortOnDrop(tokio::task::JoinHandle<()>);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Hand `events` to the host on the blocking pool, and wait until it has run them. Answers what
/// the host's [`ServerHost::deliver`] said of the envelopes among them.
async fn tell(shared: &Arc<Shared>, events: Vec<LinkEvent>) -> Durability {
    let host = Arc::clone(&shared.host);
    // A host that panicked has left its endpoint in a state nobody can read, so nothing says
    // whether the envelopes it was handed were taken, let alone made durable (SCE_MESH.md
    // §10.11): the exchange is shed as one the host could not make durable, the sender carries
    // the envelopes again, and the mailbox keeps what it holds for the next exchange. The panic
    // is the host's to see in its own log.
    tokio::task::spawn_blocking(move || host.deliver(events))
        .await
        .unwrap_or(Durability::NotDurable)
}

/// [`tell`] for an exchange of the client `name`, which may be taken in part where `partly` says so,
/// and of an instance of an open machine admitted as `judged` says
/// ([`ServerHost::deliver_member`]).
async fn tell_exchange(
    shared: &Arc<Shared>,
    name: &str,
    events: Vec<LinkEvent>,
    judged: Option<Judgement>,
    partly: bool,
) -> InPart {
    let host = Arc::clone(&shared.host);
    let name = name.to_string();
    tokio::task::spawn_blocking(move || match (partly, judged) {
        (true, judged) => {
            host.deliver_in_part(events, judged.map(|judged| (name.as_str(), judged)))
        }
        (false, Some(judged)) => host.deliver_member(&name, events, judged).into(),
        (false, None) => host.deliver(events).into(),
    })
    .await
    .unwrap_or(Durability::NotDurable.into())
}

/// Whether the store holds the instance `member` as a member under `incarnation` still, the person
/// it acts for among it, and no revocation ended it; `None` when the store does not answer. When
/// the lease runs out is not read: the exchange that asks renewed it, and is the instance's presence
/// while it is held.
async fn stands_under(shared: &Shared, member: &str, incarnation: u64) -> Option<bool> {
    let store = Arc::clone(&shared.members.get()?.store);
    let member = member.to_string();
    let held = tokio::task::spawn_blocking(move || store.membership(&member))
        .await
        .ok()?
        .ok()?;
    Some(held.member.is_some_and(|held| {
        held.incarnation == incarnation
            && !held.revoked()
            && held
                .delegation
                .is_none_or(|delegation| unix_millis() < delegation.until_ms)
    }))
}

/// Wait until the host reported durable a checkpoint above `sealed`, at most `bound`. Whether it
/// did.
async fn durable_past(shared: &Shared, sealed: u64, bound: Duration) -> bool {
    let until = tokio::time::Instant::now() + bound;
    loop {
        let reported = shared.durable_reported.notified();
        tokio::pin!(reported);
        reported.as_mut().enable();
        if shared.durable_through.load(Ordering::Acquire) > sealed {
            return true;
        }
        if tokio::time::Instant::now() >= until {
            return false;
        }
        tokio::select! {
            _ = &mut reported => {}
            _ = tokio::time::sleep_until(until) => {}
        }
    }
}

/// Counts an exchange held open in `sce_server_held_exchanges` for as long as it lives
/// (docs/adr/0109, D16), however the hold ends: answered, or dropped with its connection.
struct Holding(Arc<dyn Metrics>);

impl Holding {
    fn new(metrics: Arc<dyn Metrics>) -> Self {
        metrics.adjust(Gauge::HeldExchanges, 1);
        Holding(metrics)
    }
}

impl Drop for Holding {
    fn drop(&mut self) {
        self.0.adjust(Gauge::HeldExchanges, -1);
    }
}

/// Marks a client's exchange in flight for as long as it lives, and its end as the client's last
/// sight.
struct InFlight {
    mailboxes: Arc<Mailboxes>,
    name: String,
}

impl Drop for InFlight {
    fn drop(&mut self) {
        let mut clients = self.mailboxes.lock();
        if let Some(client) = clients.get_mut(&self.name) {
            client.in_flight = client.in_flight.saturating_sub(1);
            client.last_seen = Instant::now();
        }
    }
}

/// The answer to an exchange: its response, built from one of the statuses the server sends
/// ([`ResponseStatus`]), so the status it is reported by (docs/adr/0109, D16) is the one it
/// carries and no other.
struct Answer {
    status: ResponseStatus,
    response: Response<Full<Bytes>>,
}

/// The HTTP status code of `status`.
fn status_code(status: ResponseStatus) -> StatusCode {
    match status {
        ResponseStatus::Ok => StatusCode::OK,
        ResponseStatus::BadRequest => StatusCode::BAD_REQUEST,
        ResponseStatus::Unauthorized => StatusCode::UNAUTHORIZED,
        ResponseStatus::NotFound => StatusCode::NOT_FOUND,
        ResponseStatus::MethodNotAllowed => StatusCode::METHOD_NOT_ALLOWED,
        ResponseStatus::RequestTimeout => StatusCode::REQUEST_TIMEOUT,
        ResponseStatus::PreconditionFailed => StatusCode::PRECONDITION_FAILED,
        ResponseStatus::PayloadTooLarge => StatusCode::PAYLOAD_TOO_LARGE,
        ResponseStatus::UnsupportedMediaType => StatusCode::UNSUPPORTED_MEDIA_TYPE,
        ResponseStatus::TooManyRequests => StatusCode::TOO_MANY_REQUESTS,
        ResponseStatus::ServiceUnavailable => StatusCode::SERVICE_UNAVAILABLE,
    }
}

/// An answer of `status` with an empty body.
fn answer(status: ResponseStatus) -> Answer {
    let mut response = Response::new(Full::new(Bytes::new()));
    *response.status_mut() = status_code(status);
    Answer { status, response }
}

/// Load shed (§mesh-22.4): `status`, a `429` or `503`, with `Retry-After` asking for `wait`,
/// rounded up to a whole second, which the client waits at least before it sends what the request
/// carried again.
fn shed(status: ResponseStatus, wait: Duration) -> Answer {
    let mut answered = answer(status);
    let seconds = retry_seconds(wait).to_string();
    if let Ok(value) = HeaderValue::from_str(&seconds) {
        answered.response.headers_mut().insert("Retry-After", value);
    }
    answered
}

fn unauthorized(authenticator: &Authenticator) -> Answer {
    let mut answered = answer(ResponseStatus::Unauthorized);
    // RFC 9110 section 15.5.2: a 401 names the scheme it asks for. A certificate is asked for by
    // TLS, not by a header, and is named here by the binding's own word.
    let scheme = match authenticator {
        Authenticator::Bearer(_) => BEARER_SCHEME,
        Authenticator::Install(_) => INSTALL_SCHEME,
        Authenticator::Mtls(_) => "SCE-Certificate",
        Authenticator::Key(_) => KEY_SCHEME,
    };
    answered
        .response
        .headers_mut()
        .insert("WWW-Authenticate", HeaderValue::from_static(scheme));
    answered
}

/// docs/adr/0117, D4: the refusal of a request for its freshness, `401` with the `key`
/// authenticator's scheme and the error `use_fresh` (as RFC 9449, section 9, refuses a request
/// without the nonce it was given), giving the present value `present` in `Sce-Mesh-Fresh`.
/// It changes what the client signs, so under `sign:` it is signed for the request it answers
/// as a `200` is.
fn stale(settings: &ServerSettings, present: &str, answered: Option<&Answered>) -> Answer {
    let mut refused = answer(ResponseStatus::Unauthorized);
    let headers = refused.response.headers_mut();
    if let Ok(value) = HeaderValue::from_str(&alloc::format!("{KEY_SCHEME} error=\"{USE_FRESH}\""))
    {
        headers.insert("WWW-Authenticate", value);
    }
    if let Ok(value) = HeaderValue::from_str(present) {
        headers.insert(FRESH_HEADER, value);
    }
    if let (Some(signer), Some(answered)) = (&settings.signer, answered) {
        let digest = content_digest(&[]);
        let fields = signer.sign_refusal(&digest, present, answered);
        for (name, value) in
            core::iter::once((CONTENT_DIGEST_HEADER.to_string(), digest)).chain(fields)
        {
            if let (Ok(name), Ok(value)) = (
                HeaderName::from_bytes(name.as_bytes()),
                HeaderValue::from_str(&value),
            ) {
                headers.insert(name, value);
            }
        }
    }
    refused
}

/// The version and the client name a path posts under, when it is
/// `<base>/sce-mesh/<version>/<name>` with a version this server speaks (`bare` or `framed`,
/// `sce:std/mesh/link_version`), or `<base>/sce-mesh/<version>/<machine>/<instance>` for an
/// instance of an open machine (docs/adr/0113, D2), named by the pair; `None` is a `404`, so a
/// client of a version this server does not speak is refused rather than misread. The path is the
/// only place the server learns the client's name from (§mesh-22.1).
fn client_of<'a>(base_path: &str, path: &'a str) -> Option<(LinkVersion, &'a str)> {
    let rest = path.strip_prefix(base_path)?.strip_prefix(PATH_ROOT)?;
    let (version, name) = rest.split_once('/')?;
    let version = frame::version_of(version)?;
    (is_path_segment(name) || instance_of(name).is_some()).then_some((version, name))
}

/// The open machine whose instances `path` reads what a person signs in with for ([`LOGIN_PATH`]).
fn signs_in<'a>(base_path: &str, path: &'a str) -> Option<&'a str> {
    path.strip_prefix(base_path)?
        .strip_prefix(PATH_ROOT)?
        .strip_prefix(LOGIN_PATH)
}

/// The answer to a request of another method than the one its path takes, `allowed`.
fn only(allowed: HeaderValue) -> Answer {
    let mut answered = answer(ResponseStatus::MethodNotAllowed);
    answered.response.headers_mut().insert("Allow", allowed);
    answered
}

/// What a page signs a person in with, to act through an instance of the open machine `machine`
/// (docs/adr/0116, the amendment of 2026-12-27). Whoever asks proved nothing, so the port asks its
/// identity provider for no more than it must, and the answer holds no secret.
async fn sign_in(shared: &Arc<Shared>, method: &Method, machine: &str) -> Answer {
    let known = shared.principals.get().and_then(|principals| {
        let login = principals.logins.get(machine)?;
        Some((Arc::clone(&principals.port), *login))
    });
    let Some((port, login)) = known else {
        return answer(ResponseStatus::NotFound);
    };
    if method != Method::GET {
        return only(HeaderValue::from_static("GET"));
    }
    let retry_after = shared.settings.retry_after;
    let Some(_counted) = shared.front.enter() else {
        return shared.shed(
            ServerShed::Concurrency,
            ResponseStatus::ServiceUnavailable,
            retry_after,
        );
    };
    // The port may ask its identity provider for what it publishes, which blocks.
    let known = tokio::task::spawn_blocking(move || port.sign_in(unix_millis())).await;
    match known {
        Ok(Ok(Some(sign_in))) => {
            let mut answered = answer_with(
                ResponseStatus::Ok,
                alloc::vec![
                    ("Content-Type".to_string(), "application/json".to_string()),
                    ("Cache-Control".to_string(), "no-store".to_string()),
                ],
            );
            *answered.response.body_mut() = Full::new(Bytes::from(sign_in.to_json(&login)));
            answered
        }
        Ok(Ok(None)) => answer(ResponseStatus::NotFound),
        Ok(Err(_)) | Err(_) => shared.shed(
            ServerShed::IdentityProvider,
            ResponseStatus::ServiceUnavailable,
            retry_after,
        ),
    }
}

/// What the exchange of an instance of an open machine asks of its membership (docs/adr/0113,
/// D4), read through the signed table ([`Field::read`]).
enum Asked {
    /// A join: no incarnation named, the nonce its offer is kept for, and what it says follows: an
    /// exchange, or a proof of a person (docs/adr/0116, D2), and whether of a new authentication.
    Join { nonce: String, joining: Joining },
    /// An exchange made under `incarnation`, carrying the low-water mark `mark`.
    Under { incarnation: u64, mark: u64 },
}

/// What the request of `name` asks of a membership: `Ok(None)` for a name that is no instance of
/// an open machine, and `Err` (a `400`) for an incarnation that is not a strong entity tag, a
/// mark absent or not a number, a join without a nonce, or one that says something other than that
/// a proof follows.
fn asked(request: &Request<Incoming>, name: &str) -> Result<Option<Asked>, ()> {
    if instance_of(name).is_none() {
        return Ok(None);
    }
    let field = |header: &str| header_field(request.headers(), header);
    let Some(tag) = Field::IfMatch.read(&field) else {
        let nonce = Field::Nonce.read(&field).ok_or(())?;
        let joining = match Field::Joining.read(&field).as_deref().map(str::trim) {
            None => Joining::Exchange,
            Some(JOINING_PROOF) => Joining::Proof,
            Some(JOINING_FRESH_PROOF) => Joining::FreshProof,
            Some(_) => return Err(()),
        };
        return Ok(Some(Asked::Join { nonce, joining }));
    };
    let incarnation = incarnation_of(&tag).ok_or(())?;
    let mark = Field::Mark
        .read(&field)
        .and_then(|mark| mark.trim().parse().ok())
        .ok_or(())?;
    Ok(Some(Asked::Under { incarnation, mark }))
}

/// `fields` with, under `sign:` and for a request that carries a nonce, the `Content-Digest` of
/// an empty body and the signature of an answer of `status` that carries them, answering
/// `answered` (SCE_MESH.md section 22.9; docs/adr/0113, D4).
fn signed_empty(
    shared: &Shared,
    status: u16,
    fields: Vec<(String, String)>,
    answered: Option<&Answered>,
) -> Vec<(String, String)> {
    let (Some(signer), Some(answered)) = (&shared.settings.signer, answered) else {
        return fields;
    };
    let mut signed = alloc::vec![(CONTENT_DIGEST_HEADER.to_string(), content_digest(&[]))];
    signed.extend(fields);
    if let Some(signature) = signer.sign_answer(status, &signed, answered) {
        signed.extend(signature);
    }
    signed
}

/// An answer of `status` with an empty body and `fields`.
fn answer_with(status: ResponseStatus, fields: Vec<(String, String)>) -> Answer {
    let mut answered = answer(status);
    for (name, value) in fields {
        if let (Ok(name), Ok(value)) = (
            HeaderName::from_bytes(name.as_bytes()),
            HeaderValue::from_str(&value),
        ) {
            answered.response.headers_mut().insert(name, value);
        }
    }
    answered
}

/// The answer to a join (docs/adr/0113, D4): a `200` that takes nothing in and offers
/// `incarnation` as its `ETag`, signed under `sign:` over the offer and the join it answers, so
/// an instance takes an offer only as the answer to the join it waits on.
fn offered(shared: &Shared, incarnation: u64, answered: Option<&Answered>) -> Answer {
    let fields = alloc::vec![(ETAG_HEADER.to_string(), entity_tag(incarnation))];
    answer_with(
        ResponseStatus::Ok,
        signed_empty(shared, 200, fields, answered),
    )
}

/// The answer to an exchange refused for want of a proof of a person (docs/adr/0116, D2 and D8):
/// `401` with the `key` authenticator's scheme and `error`, reported as a failed authentication.
fn unproved(shared: &Shared, error: &str) -> Answer {
    shared.front.metrics().count(
        Counter::AuthenticationFailures {
            authenticator: shared.authenticator.kind(),
        },
        1,
    );
    let mut answered = answer(ResponseStatus::Unauthorized);
    if let Ok(value) = HeaderValue::from_str(&alloc::format!("{KEY_SCHEME} error=\"{error}\"")) {
        answered
            .response
            .headers_mut()
            .insert("WWW-Authenticate", value);
    }
    answered
}

/// What came of the proof `proved` judged, as the metrics count it; `None` where none was judged,
/// or a good one bound nobody, since the exchange that carried it was refused.
fn outcome_of(proved: &Proved) -> Option<PersonProofOutcome> {
    Some(match proved {
        Proved::Judged(sce_rust_session_store::Admission::Confirmed { .. }) => {
            PersonProofOutcome::Accepted
        }
        Proved::Judged(
            sce_rust_session_store::Admission::Current { .. }
            | sce_rust_session_store::Admission::Fenced { .. }
            | sce_rust_session_store::Admission::Full
            | sce_rust_session_store::Admission::Held
            | sce_rust_session_store::Admission::Unproved,
        ) => return None,
        Proved::Refused(refused) => match refused {
            ProofRefused::Malformed => PersonProofOutcome::Malformed,
            ProofRefused::Challenge => PersonProofOutcome::Challenge,
            ProofRefused::Signature => PersonProofOutcome::Signature,
            ProofRefused::Audience => PersonProofOutcome::Audience,
            ProofRefused::Issuer => PersonProofOutcome::Issuer,
            ProofRefused::Time => PersonProofOutcome::Time,
            ProofRefused::NotFresh => PersonProofOutcome::NotFresh,
            ProofRefused::Code => PersonProofOutcome::Code,
        },
        Proved::Unavailable(why) => match why {
            Unjudged::Busy => PersonProofOutcome::Busy,
            Unjudged::Unreachable => PersonProofOutcome::Unreachable,
            Unjudged::ClientRefused => PersonProofOutcome::ClientRefused,
            Unjudged::ProviderInvalid => PersonProofOutcome::ProviderInvalid,
        },
    })
}

/// The fence (docs/adr/0113, D4; RFC 9110 section 15.5.13): `412`, the exchange made under an
/// incarnation the store does not hold having taken nothing in, signed under `sign:` over its
/// status and the request it answers, that request's incarnation included, so that no
/// intermediary ends what an instance waits on.
fn fenced(shared: &Shared, answered: Option<&Answered>) -> Answer {
    answer_with(
        ResponseStatus::PreconditionFailed,
        signed_empty(shared, 412, Vec::new(), answered),
    )
}

/// The answer to a leave of the instance `name` (docs/adr/0117, point 9 of the amendment of
/// 2026-12-27): the incarnation it names is ended, whether `name` is a member under it or was only
/// offered it, so that nobody is confirmed by an exchange that arrives later. The sessions that bind
/// the member are told by the sweep that removes it (`Pool::end_members`), as of one whose lease ran
/// out. `200` where the store held one or the other, and the fence's `412` where it held neither, as
/// a leave repeated finds it. Nothing else of the request is acted on.
async fn leave(
    shared: &Arc<Shared>,
    name: &str,
    asked: Option<Asked>,
    answered: Option<&Answered>,
) -> Answer {
    let Some(Asked::Under { incarnation, .. }) = asked else {
        return answer(ResponseStatus::BadRequest);
    };
    let Some(members) = shared.members.get() else {
        return shared.shed(
            ServerShed::Store,
            ResponseStatus::ServiceUnavailable,
            shared.settings.retry_after,
        );
    };
    if members.holding(name).is_none() {
        return answer(ResponseStatus::NotFound);
    }
    let left = tokio::task::spawn_blocking({
        let store = Arc::clone(&members.store);
        let member = name.to_string();
        move || {
            // Read apart from the end: an offer confirmed in between is a member the end finds.
            let offered = store
                .membership(&member)?
                .offer
                .is_some_and(|offer| offer.incarnation == incarnation);
            let ended = store.end_revoked(Revocation::Incarnation {
                member: &member,
                incarnation,
            })?;
            Ok::<_, Failure>(offered || !ended.is_empty())
        }
    })
    .await;
    match left {
        Ok(Ok(true)) => answer_with(
            ResponseStatus::Ok,
            signed_empty(shared, 200, Vec::new(), answered),
        ),
        Ok(Ok(false)) => fenced(shared, answered),
        Ok(Err(_)) | Err(_) => shared.shed(
            ServerShed::Store,
            ResponseStatus::ServiceUnavailable,
            shared.settings.retry_after,
        ),
    }
}

/// A request header read as a number: absent is 0, anything but digits is `None` (a `400`, as
/// §mesh-22.1 answers a binding header that is not a number).
fn number_header(request: &Request<Incoming>, name: &str) -> Option<u64> {
    match request.headers().get(name) {
        None => Some(0),
        Some(value) => value.to_str().ok()?.trim().parse().ok(),
    }
}

/// The incarnation a request's acknowledgement counts in (`Sce-Mesh-Epoch`): `Some(None)` when
/// the request names none, `None` (a `400`) when the header is not an incarnation.
fn epoch_header(request: &Request<Incoming>) -> Option<Option<String>> {
    match request.headers().get(EPOCH_HEADER) {
        None => Some(None),
        Some(value) => {
            let text = value.to_str().ok()?.trim();
            is_epoch(text).then(|| Some(text.to_string()))
        }
    }
}

/// The value of the request header `name` as a signature covers it (RFC 9421 section 2.1):
/// every line of it, each trimmed, joined by `", "`. `None` when there is none, or a line is not
/// text.
fn header_field(headers: &HeaderMap, name: &str) -> Option<String> {
    let lines: Option<Vec<&str>> = headers
        .get_all(name)
        .iter()
        .map(|value| value.to_str().ok().map(str::trim))
        .collect();
    lines
        .filter(|lines| !lines.is_empty())
        .map(|lines| lines.join(", "))
}

/// The request's target URI as both ends of the binding read it (`@target-uri`, SCE_MESH.md
/// section 22.9): its own scheme and authority when it names them (HTTP/2, or the absolute form),
/// else `scheme` and `Host`, with its path and query.
fn request_target(request: &Request<Incoming>, scheme: &str) -> Option<String> {
    let uri = request.uri();
    let authority = match uri.authority() {
        Some(authority) => authority.as_str().to_string(),
        None => request
            .headers()
            .get(HOST)?
            .to_str()
            .ok()?
            .trim()
            .to_string(),
    };
    let path_and_query = uri.path_and_query().map_or("/", |path| path.as_str());
    target_uri(
        uri.scheme_str().unwrap_or(scheme),
        &authority,
        path_and_query,
    )
}

/// The seconds since the Unix epoch on the server's clock, which a request's `created` is held
/// to.
fn unix_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| i64::try_from(since.as_secs()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

/// What the authenticator makes of a request, before its body is read: refused, admitted with
/// the pin still to write, or not judged because a store could not be read.
enum Admission {
    Refused,
    /// Admitted; `pin` is what the name is still to be pinned to (an installation digest, or a
    /// key), and `new` says the name is nobody's yet.
    Admitted {
        pin: Option<Vec<u8>>,
        /// What the membership of an instance is to hold its name by
        /// (`sce_rust_session_store::Join::credential`), where the server takes a name for whoever
        /// brought it first: the name is then pinned to nothing, since nothing would free it when
        /// the membership ends (docs/adr/0113, D4, amended 2026-12-27).
        holds: Option<String>,
        new: bool,
        /// Under the `key` authenticator, the thumbprint of the key whose signature over the
        /// request was verified (its `keyid`): the key a proof of a person is bound to
        /// (docs/adr/0116, D2).
        key: Option<String>,
    },
    /// The pin store failed: the client is not at fault, and is answered as load shed is.
    Unavailable,
}

/// The name a request claims and what it brings to prove it, held apart from the request, so that
/// the proof is judged on the runtime's blocking pool while the exchange waits for it
/// (docs/adr/0248, D1): it reads the pins of a store, or runs the program's own check.
struct Claim {
    name: String,
    headers: HeaderMap,
    /// The client's certificate, DER, under `mtls`.
    certificate: Option<Arc<Vec<u8>>>,
    signing: Signing,
    /// How far a request signature's `created` may lie from the server's clock.
    max_skew: Duration,
}

/// What a request's signature covers beside its headers, and by which of the binding's two tables.
enum Signing {
    /// An exchange's: its method and its target URI, `None` of a request that names none.
    Exchange {
        method: RequestMethod,
        target: Option<String>,
    },
    /// A blob route's; `None` of a request whose target names no URI.
    Blob(Option<BlobAsk>),
}

/// A request that was let in, nothing of its body read yet: what [`Admission::Admitted`] says.
struct Entered {
    pin: Option<Vec<u8>>,
    holds: Option<String>,
    new: bool,
    key: Option<String>,
}

/// Why a request was not.
enum Barred {
    /// Past a rate of the edge, which would take the request after so long: `429`.
    Limited(Duration),
    /// A store it is judged by did not answer: `503`.
    NoStore,
    /// The name is not proved: `401`.
    Unproved,
    /// It signed a value of the freshness step that is taken no more: `401` with the present one.
    Stale(String),
}

/// Let in the request `claim` makes from `address`, or say why not (§mesh-22.5; docs/adr/0109, D2;
/// docs/adr/0117, D4): what every request in a client's name is held to, an exchange and a request
/// of a blob route alike.
async fn let_in(
    shared: &Arc<Shared>,
    claim: Claim,
    address: Option<IpAddr>,
) -> Result<Entered, Barred> {
    let name = claim.name.clone();
    let fresh = header_field(&claim.headers, FRESH_HEADER);
    // docs/adr/0109, D2: while the failed authentications of the name or of the address are past
    // their rate, the authenticator is not run, so a guess costs the guesser the rate and the
    // server no check. Asked once the request has its place among the names being proved, so that
    // the failures of those before it count.
    let place = Arc::clone(&shared.proving)
        .acquire_owned()
        .await
        .expect("the places are never closed");
    if let Verdict::Refused { wait } =
        shared.edge(|edge, now| edge.may_authenticate(Some(&name), address, now))
    {
        return Err(Barred::Limited(wait));
    }
    // A check of the program's that panicked judged nothing, so the client is not at fault then
    // either; the panic is the program's to see in its own log.
    let admission = tokio::task::spawn_blocking({
        let shared = Arc::clone(shared);
        move || {
            // The place is held, and a failure counted, for as long as the proof is judged and not
            // the request waited for: a client gone meanwhile has made its guess all the same.
            let _place = place;
            let admission = admit(&shared.authenticator, shared.members.get(), &claim);
            if matches!(admission, Admission::Refused) {
                shared.edge(|edge, now| edge.failed(Some(&claim.name), address, now));
            }
            admission
        }
    })
    .await
    .unwrap_or(Admission::Unavailable);
    let entered = match admission {
        Admission::Refused => return Err(Barred::Unproved),
        Admission::Admitted {
            pin,
            holds,
            new,
            key,
        } => Entered {
            pin,
            holds,
            new,
            key,
        },
        // A store that failed is no failed authentication of the client's: it counts against no
        // rate.
        Admission::Unavailable => return Err(Barred::NoStore),
    };
    if let Verdict::Refused { wait } = shared.edge(|edge, now| edge.client(&name, now)) {
        return Err(Barred::Limited(wait));
    }
    // docs/adr/0117, D4: under the `key` authenticator a request signs a value of the freshness
    // step this server gave the name, of the present step or of the one before. One that signs an
    // older value, or none, is refused before anything of it is taken in (no pin, no body), and
    // given the present value to sign again. Its signature verified, so it is no failed
    // authentication and counts against no rate of failures.
    if let Some(present) = shared.refusing(&name, fresh.as_deref()) {
        return Err(Barred::Stale(present));
    }
    // A name taken for the first time is held to the rate at which its address takes new names.
    if entered.new {
        if let Verdict::Refused { wait } = shared.edge(|edge, now| edge.new_name(address, now)) {
            return Err(Barred::Limited(wait));
        }
    }
    Ok(entered)
}

/// Whose a name is that a server takes for whoever brought it first, against what a request brings.
enum Whose {
    /// Nobody's yet.
    Free,
    /// The request's own: it brings what the name is held by.
    Same,
    /// Another's.
    Other,
}

/// The credential `digest` names, as a membership holds a name by it
/// (`sce_rust_session_store::Join::credential`).
fn named_by(digest: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(digest)
}

impl OpenMembers {
    /// These members when `name` is an instance's of a machine they are of: what holds such a name
    /// is its membership, which ends, and never a pin, which nothing ends.
    fn holding(&self, name: &str) -> Option<&Self> {
        let (machine, _) = instance_of(name)?;
        self.terms.contains_key(machine).then_some(self)
    }

    /// Whose `name` is, for a request that brings `brought`, which `pin` is the pin of.
    fn holder_of(
        &self,
        name: &str,
        brought: &str,
        pins: &dyn PinStore,
        pin: &[u8],
    ) -> Result<Whose, Failure> {
        let membership = self.store.membership(name)?;
        let same = match membership.holder(unix_millis()) {
            Holder::Nobody => return Ok(Whose::Free),
            Holder::Credential(held) => {
                let entry = self.store.credential_entry(brought);
                same_secret(held.as_bytes(), entry.as_bytes())
            }
            // A member of a store this server's version did not write yet: what it was joined with
            // is the pin its first exchange wrote, which holds the name until an exchange is taken
            // in and the membership holds it.
            Holder::Unnamed => pins
                .pinned(name)?
                .is_none_or(|held| same_secret(&held, pin)),
        };
        Ok(if same { Whose::Same } else { Whose::Other })
    }
}

/// What `authenticator` makes of `claim`, with the `members` of the open machines the server binds
/// the instances of. Blocks for as long as the store it reads does.
fn admit(authenticator: &Authenticator, members: Option<&OpenMembers>, claim: &Claim) -> Admission {
    // §mesh-22.5: the name the path claims is proved by the deployment's one authenticator, a
    // bearer token, an installation secret checked against its pin, a client certificate, or a
    // signature of the key the name is pinned to.
    let name = claim.name.as_str();
    let members = members.and_then(|members| members.holding(name));
    match authenticator {
        Authenticator::Bearer(check) => match credential(&claim.headers, BEARER_SCHEME) {
            Some(token) if check(name, token) => Admission::Admitted {
                pin: None,
                holds: None,
                new: false,
                key: None,
            },
            _ => Admission::Refused,
        },
        Authenticator::Install(pins) => {
            let Some(secret) =
                credential(&claim.headers, INSTALL_SCHEME).and_then(decode_install_secret)
            else {
                return Admission::Refused;
            };
            let digest = install_digest(&secret);
            if let Some(members) = members {
                return admit_first(members, claim, &**pins, named_by(&digest), &digest, None);
            }
            match pins.pinned(name) {
                Ok(Some(held)) if !same_secret(&held, &digest) => Admission::Refused,
                Ok(held) => Admission::Admitted {
                    pin: Some(digest.to_vec()),
                    holds: None,
                    new: held.is_none(),
                    key: None,
                },
                Err(_) => Admission::Unavailable,
            }
        }
        Authenticator::Mtls(check) => match &claim.certificate {
            Some(certificate) if check(name, certificate) => Admission::Admitted {
                pin: None,
                holds: None,
                new: false,
                key: None,
            },
            _ => Admission::Refused,
        },
        Authenticator::Key(keys) => admit_key(keys, members, claim),
    }
}

/// What a server that takes a name for whoever brought it first makes of the `claim` of an instance
/// of the open machines of `members`, which proved the name with `brought`, whose pin is `pin`: the
/// name is its membership's to hold, and is another's while a member or an offer of it stands that
/// another brought. `key` is the thumbprint of the key that signed the request, when one did.
fn admit_first(
    members: &OpenMembers,
    claim: &Claim,
    pins: &dyn PinStore,
    brought: String,
    pin: &[u8],
    key: Option<String>,
) -> Admission {
    let new = match members.holder_of(&claim.name, &brought, pins, pin) {
        Ok(Whose::Same) => false,
        // Only a join takes a name: an exchange under an incarnation of a name nobody holds is
        // fenced, and leaves it free.
        Ok(Whose::Free) => header_field(&claim.headers, IF_MATCH_HEADER).is_none(),
        Ok(Whose::Other) => return Admission::Refused,
        Err(_) => return Admission::Unavailable,
    };
    Admission::Admitted {
        pin: None,
        holds: Some(brought),
        new,
        key,
    }
}

/// The `key` authenticator's judgment of a request (SCE_MESH.md section 22.9): a signature of the
/// profile, by the key the name is pinned to, or, for a name pinned to none under trust on first
/// use, by the key the request offers, made within `max_skew` of the server's clock. Under trust on
/// first use an instance of the open machines of `members` is pinned to none: its membership holds
/// the key it joined with ([`admit_first`]). The body is held to its signed `Content-Digest` once it
/// has arrived.
fn admit_key(keys: &KeyPins, members: Option<&OpenMembers>, claim: &Claim) -> Admission {
    // §mesh-22.9: a signature of the profile by the key the name is pinned to, or under trust on
    // first use by the key the request offers, made within `max_skew` of the server's clock.
    let field = |header: &str| header_field(&claim.headers, header);
    let read = match &claim.signing {
        Signing::Exchange { .. } => RequestSignature::read(&field),
        Signing::Blob(Some(asked)) => RequestSignature::read_blob(asked),
        Signing::Blob(None) => return Admission::Refused,
    };
    let Ok(signature) = read else {
        return Admission::Refused;
    };
    let max_skew_s = claim.max_skew.as_secs();
    let verifies = |public_key: &[u8; PUBLIC_KEY_BYTES]| {
        let now = unix_seconds();
        match &claim.signing {
            Signing::Exchange {
                method,
                target: Some(target),
            } => signature
                .verify(public_key, *method, target, &field, now, max_skew_s)
                .is_ok(),
            Signing::Blob(Some(asked)) => signature
                .verify_blob(public_key, asked, now, max_skew_s)
                .is_ok(),
            Signing::Exchange { target: None, .. } | Signing::Blob(None) => false,
        }
    };
    let offered = || field(KEY_HEADER).and_then(|offer| key_of_offer(&offer));
    if let Some(members) = members.filter(|_| keys.first_use) {
        return match offered() {
            Some(public_key) if verifies(&public_key) => {
                let key = signature.key_id().to_string();
                let pin = KeyPins::pin_of(&public_key);
                admit_first(members, claim, &*keys.pins, key.clone(), &pin, Some(key))
            }
            Some(_) | None => Admission::Refused,
        };
    }
    let pinned = match keys.pins.pinned(&claim.name) {
        Ok(pinned) => pinned,
        Err(_) => return Admission::Unavailable,
    };
    let (public_key, new) = match pinned {
        // A pin this authenticator did not write (an installation digest) names no key.
        Some(pin) => match ed25519_of_cose_key(&pin) {
            Some(public_key) => (public_key, false),
            None => return Admission::Refused,
        },
        None if keys.first_use => match offered() {
            Some(public_key) => (public_key, true),
            None => return Admission::Refused,
        },
        None => return Admission::Refused,
    };
    if !verifies(&public_key) {
        return Admission::Refused;
    }
    Admission::Admitted {
        pin: new.then(|| KeyPins::pin_of(&public_key)),
        holds: None,
        new,
        key: Some(signature.key_id().to_string()),
    }
}

/// One exchange, in the order §mesh-22.3 gives: refused if a status of §mesh-22.4 says so, the
/// acknowledgement taken, the request's envelopes taken in, then answered with what the mailbox
/// holds.
async fn exchange(shared: Arc<Shared>, request: Request<Incoming>, came: Came) -> Answer {
    // docs/adr/0109, D10: a server that is stopping takes nothing in; the client carries what it
    // sent again, to the server that serves next.
    if shared.front.is_stopping() {
        return shared.shed(
            ServerShed::Stopping,
            ResponseStatus::ServiceUnavailable,
            shared.settings.retry_after,
        );
    }
    // §mesh-22.4: the refusals below (`429`, `405`, `404`, `503`, `401`, `400`, `413`, `415`)
    // are each answered before the request's envelopes reach the core.
    //
    // docs/adr/0109, D2: every exchange is held to the rate of its remote address, read from
    // `Forwarded` only on a connection from a trusted proxy, before anything else is read of it.
    let address = shared.front.address(came.remote, request.headers());
    if let Verdict::Refused { wait } = shared.edge(|edge, now| edge.exchange(address, now)) {
        return shared.shed(ServerShed::Rate, ResponseStatus::TooManyRequests, wait);
    }
    let settings = &shared.settings;
    if let Some(machine) = signs_in(&settings.base_path, request.uri().path()) {
        return sign_in(&shared, request.method(), machine).await;
    }
    // A request of a method a blob route takes is none of the exchange's (`blobs::route`).
    if let Some(methods) = blobs::taken_at(&shared, request.uri().path()) {
        return only(HeaderValue::from_static(methods));
    }
    let client = client_of(&settings.base_path, request.uri().path());
    let open = client.is_some_and(|(_, name)| instance_of(name).is_some());
    let method = if request.method() == Method::POST {
        RequestMethod::Post
    } else if request.method() == Method::DELETE && open {
        RequestMethod::Delete
    } else {
        // An instance of an open machine has an incarnation to give up; a listed client has none.
        return only(HeaderValue::from_static(if open {
            "POST, DELETE"
        } else {
            "POST"
        }));
    };
    let Some((version, name)) = client else {
        return answer(ResponseStatus::NotFound);
    };
    let name = name.to_string();
    if !(shared.is_bound)(&name) {
        return answer(ResponseStatus::NotFound);
    }
    let Some(_counted) = shared.front.enter() else {
        return shared.shed(
            ServerShed::Concurrency,
            ResponseStatus::ServiceUnavailable,
            settings.retry_after,
        );
    };
    // §mesh-22.9: what a signature covers of the request, read before its body
    // takes it: the target URI, and the acknowledgement and nonce a response's signature answers.
    let target = request_target(&request, came.scheme);
    let answered = match (
        &target,
        header_field(request.headers(), ACK_HEADER),
        header_field(request.headers(), NONCE_HEADER),
    ) {
        (Some(target), Some(ack), Some(nonce)) => Some(Answered {
            method,
            target_uri: target.clone(),
            ack,
            nonce,
            // docs/adr/0152, D3: the response covers the body this request carried.
            content_digest: header_field(request.headers(), CONTENT_DIGEST_HEADER),
            if_match: header_field(request.headers(), IF_MATCH_HEADER),
        }),
        _ => None,
    };
    let signed_digest = header_field(request.headers(), CONTENT_DIGEST_HEADER);
    let claim = Claim {
        name: name.clone(),
        headers: request.headers().clone(),
        certificate: came.certificate,
        signing: Signing::Exchange { method, target },
        max_skew: settings.max_skew,
    };
    let Entered {
        pin,
        holds,
        new: _,
        key: signed_by,
    } = match let_in(&shared, claim, address).await {
        Ok(entered) => entered,
        Err(Barred::Limited(wait)) => {
            return shared.shed(ServerShed::Rate, ResponseStatus::TooManyRequests, wait)
        }
        Err(Barred::NoStore) => {
            return shared.shed(
                ServerShed::Store,
                ResponseStatus::ServiceUnavailable,
                settings.retry_after,
            )
        }
        Err(Barred::Unproved) => return shared.unauthorized(),
        Err(Barred::Stale(present)) => return stale(settings, &present, answered.as_ref()),
    };
    let (Some(ack), Some(hold_ms), Some(acked_in)) = (
        number_header(&request, ACK_HEADER),
        number_header(&request, HOLD_HEADER),
        epoch_header(&request),
    ) else {
        return answer(ResponseStatus::BadRequest);
    };
    let Ok(asked) = asked(&request, &name) else {
        return answer(ResponseStatus::BadRequest);
    };
    // docs/adr/0248, D5: whether the client goes on without some of what the request carries.
    let partly = match header_field(request.headers(), PARTIAL_HEADER).as_deref() {
        None => false,
        Some(PARTIAL) => true,
        Some(_) => return answer(ResponseStatus::BadRequest),
    };
    if method == RequestMethod::Delete {
        // A leave carries nothing: the incarnation it names is all it says.
        return match whole_body(request.into_body(), 0, settings.body_timeout).await {
            Ok(_) if !shared.is_signed(signed_digest.as_deref(), &[]) => {
                shared.edge(|edge, now| edge.failed(Some(&name), address, now));
                shared.unauthorized()
            }
            Ok(_) => leave(&shared, &name, asked, answered.as_ref()).await,
            Err(NoBody::TooSlow) => answer(ResponseStatus::RequestTimeout),
            Err(NoBody::TooLarge) => answer(ResponseStatus::PayloadTooLarge),
            Err(NoBody::Broken) => answer(ResponseStatus::BadRequest),
        };
    }
    if declares_more(request.headers(), settings.max_body_bytes) {
        return answer(ResponseStatus::PayloadTooLarge);
    }
    let typed = request
        .headers()
        .get(CONTENT_TYPE_NAME)
        .and_then(|value| value.to_str().ok())
        .map(|value| {
            value
                .split(';')
                .next()
                .unwrap_or_default()
                .trim()
                .to_string()
        });

    // The client's order is taken from the entry the exchange holds in flight, so it is the one
    // every other exchange of the client and its absence are told under.
    let (in_flight, order) = {
        let mut clients = shared.mailboxes.lock();
        // docs/adr/0109, D1: a name past `max_clients` is load shed, and so is one whose mailbox
        // could draw no incarnation.
        let client = match shared.mailboxes.entry(&mut clients, &name) {
            Ok(client) => client,
            Err(why) => {
                return shared.shed(
                    why.shed(),
                    ResponseStatus::ServiceUnavailable,
                    settings.retry_after,
                )
            }
        };
        if client.in_flight >= settings.max_exchanges_per_client {
            return shared.shed(
                ServerShed::Concurrency,
                ResponseStatus::TooManyRequests,
                settings.retry_after,
            );
        }
        client.in_flight += 1;
        client.last_seen = Instant::now();
        (
            InFlight {
                mailboxes: Arc::clone(&shared.mailboxes),
                name: name.clone(),
            },
            Arc::clone(&client.order),
        )
    };

    // docs/adr/0109, D1: a body that takes longer than `body_timeout` to arrive whole is answered
    // `408` (RFC 9110, section 15.5.9), and its connection is free again.
    let arrived = whole_body(
        request.into_body(),
        settings.max_body_bytes,
        settings.body_timeout,
    )
    .await;
    let body = match arrived {
        Ok(body) => body,
        Err(NoBody::TooSlow) => return answer(ResponseStatus::RequestTimeout),
        Err(NoBody::TooLarge) => return answer(ResponseStatus::PayloadTooLarge),
        Err(NoBody::Broken) => return answer(ResponseStatus::BadRequest),
    };
    if !body.is_empty() && typed.as_deref() != Some(CONTENT_TYPE) {
        return answer(ResponseStatus::UnsupportedMediaType);
    }
    // §mesh-22.9: a signed request proves its body by the `Content-Digest` its
    // signature covers, so a body that is not the one signed is no request of the client's.
    if !shared.is_signed(signed_digest.as_deref(), &body) {
        shared.edge(|edge, now| edge.failed(Some(&name), address, now));
        return shared.unauthorized();
    }
    // §mesh-22.5: the name is pinned to the installation secret's SHA-256, or to the key whose
    // signature proved it, in one step with the check, so of two first exchanges that bring
    // different secrets or keys one is refused `401`.
    if let (Some(wanted), Some(pins)) = (pin, shared.authenticator.pins().cloned()) {
        let client = name.clone();
        let held = tokio::task::spawn_blocking(move || {
            let held = pins.pin(&client, &wanted).ok()?;
            Some(same_secret(&held, &wanted))
        })
        .await
        .ok()
        .flatten();
        match held {
            Some(true) => {}
            Some(false) => {
                shared.edge(|edge, now| edge.failed(Some(&name), address, now));
                return shared.unauthorized();
            }
            None => {
                return shared.shed(
                    ServerShed::Store,
                    ResponseStatus::ServiceUnavailable,
                    settings.retry_after,
                )
            }
        }
    }

    // docs/adr/0113, D4: the membership of an instance of an open machine is judged before anything
    // of its exchange is taken in, its acknowledgement included: a join is offered an incarnation
    // and takes nothing in; an exchange under an incarnation the store does not hold is fenced;
    // one whose offer finds as many members as the bound allows is shed, and none is put out.
    let mut proof_taken = false;
    let judged = match asked {
        None => None,
        Some(asked) => {
            let Some(members) = shared.members.get() else {
                return shared.shed(
                    ServerShed::Store,
                    ResponseStatus::ServiceUnavailable,
                    settings.retry_after,
                );
            };
            let Some(((machine, instance), mut terms)) =
                instance_of(&name).and_then(|(machine, instance)| {
                    members
                        .terms
                        .get(machine)
                        .map(|terms| ((machine.to_string(), instance.to_string()), *terms))
                })
            else {
                return answer(ResponseStatus::NotFound);
            };
            let store = Arc::clone(&members.store);
            let server = members.server.clone();
            // docs/adr/0116, D2: the people behind instances, when the program keeps them, with the
            // key whose signature over this exchange the authenticator verified.
            let people = shared.principals.get().and_then(|principals| {
                let login = principals.logins.get(&machine)?;
                Some((
                    Arc::clone(&principals.port),
                    *login,
                    principals.addresses.clone(),
                ))
            });
            terms.proof_required =
                matches!(&people, Some((_, login, _)) if login.proof == PersonProof::Required);
            let member = name.clone();
            let now = unix_millis();
            match asked {
                Asked::Join { nonce, joining } => {
                    let proof = joining.awaits_a_proof();
                    if !body.is_empty() || (proof && (people.is_none() || signed_by.is_none())) {
                        return answer(ResponseStatus::BadRequest);
                    }
                    // docs/adr/0116, the amendment of 2026-12-27: apart from a refused proof, so
                    // that a page that never sent a person to log in is told to.
                    if terms.proof_required && !proof {
                        shared.front.metrics().count(
                            Counter::PersonProofs {
                                outcome: PersonProofOutcome::Required,
                            },
                            1,
                        );
                        return unproved(&shared, PROOF_REQUIRED);
                    }
                    let offer =
                        tokio::task::spawn_blocking(move || match people.filter(|_| proof) {
                            Some((port, login, addresses)) => PersonEdge {
                                store: &*store,
                                port: &*port,
                                server: &server,
                                terms,
                                login,
                                addresses: &addresses,
                            }
                            .join(
                                &machine,
                                &instance,
                                &nonce,
                                joining == Joining::FreshProof,
                                holds.as_deref(),
                                now,
                            ),
                            None => {
                                let join = Join {
                                    nonce: &nonce,
                                    joining,
                                    credential: holds.as_deref(),
                                };
                                store.offer_as(&member, &join, terms.provisional_ms, now)
                            }
                        })
                        .await;
                    return match offer {
                        Ok(Ok(Joined::Offered(offer))) => {
                            offered(&shared, offer.incarnation, answered.as_ref())
                        }
                        // Of two joins that bring different secrets or keys at once, one is refused,
                        // as of two first exchanges of a name that is pinned.
                        Ok(Ok(Joined::Held)) => {
                            shared.edge(|edge, now| edge.failed(Some(&name), address, now));
                            shared.unauthorized()
                        }
                        _ => shared.shed(
                            ServerShed::Store,
                            ResponseStatus::ServiceUnavailable,
                            settings.retry_after,
                        ),
                    };
                }
                Asked::Under { incarnation, mark } => {
                    let Ok(epoch) = draw_epoch() else {
                        return shared.shed(
                            ServerShed::RandomSource,
                            ResponseStatus::ServiceUnavailable,
                            settings.retry_after,
                        );
                    };
                    let mailboxes = Arc::clone(&shared.mailboxes);
                    let key = signed_by.clone();
                    let proof = body.to_vec();
                    let reads_people = people.is_some();
                    let counting = Arc::clone(&shared);
                    // An exchange that names an offer waiting for a proof confirms it only with a
                    // proof in its body, judged for that offer and the key that signed it.
                    let admitted = tokio::task::spawn_blocking(move || {
                        let (judged, with_proof) = 'judged: {
                            let exchange = Exchange {
                                incarnation,
                                mark,
                                credential: holds.as_deref(),
                                delegation: None,
                            };
                            let admitted = store.admit_as(&member, &exchange, terms, now)?;
                            // docs/adr/0116, the amendment of 2026-12-27: a proof sent again because
                            // the answer it was confirmed by was lost. It is a JSON object, which no
                            // envelope begins as, and it was judged.
                            let repeated = people.is_some()
                                && key.is_some()
                                && proof.first() == Some(&b'{')
                                && matches!(
                                    admitted,
                                    sce_rust_session_store::Admission::Current { .. }
                                );
                            let (
                                sce_rust_session_store::Admission::Unproved,
                                Some((port, login, addresses)),
                                Some(key),
                            ) = (admitted, people, key)
                            else {
                                break 'judged (Proved::Judged(admitted), repeated);
                            };
                            let edge = PersonEdge {
                                store: &*store,
                                port: &*port,
                                server: &server,
                                terms,
                                login,
                                addresses: &addresses,
                            };
                            let confirming = Confirming {
                                machine: &machine,
                                instance: &instance,
                                key: &key,
                                incarnation,
                                mark,
                                credential: holds.as_deref(),
                                proof: &proof,
                            };
                            let proved = edge.confirm(&confirming, now)?;
                            // Here, as a client that is gone has had its proof judged all the same.
                            if let Some(outcome) = outcome_of(&proved) {
                                counting
                                    .front
                                    .metrics()
                                    .count(Counter::PersonProofs { outcome }, 1);
                            }
                            (proved, true)
                        };
                        let confirmed = match judged {
                            Proved::Judged(sce_rust_session_store::Admission::Current {
                                ..
                            }) => Some(false),
                            Proved::Judged(sce_rust_session_store::Admission::Confirmed {
                                ..
                            }) => Some(true),
                            _ => None,
                        };
                        // docs/adr/0116, D1 and D3: the member the exchange was taken in under, as
                        // the store holds it, read where the program keeps the people behind
                        // instances: whom it acts for, which every event its envelopes raise
                        // carries, and for whom an address of it is given (the amendment of
                        // 2026-12-28).
                        let held = match confirmed {
                            Some(_) if reads_people => store.membership(&member).map(|held| {
                                held.member.filter(|held| held.incarnation == incarnation)
                            }),
                            _ => Ok(None),
                        };
                        let behind = match &held {
                            Ok(Some(held)) => held.behind(),
                            Ok(None) | Err(_) => None,
                        };
                        // Here, and not once the answer is back: an exchange whose connection
                        // closed meanwhile has confirmed its incarnation all the same, and so has one
                        // whose member could not be read.
                        if let Some(confirmed) = confirmed {
                            mailboxes.stand_under(&member, incarnation, behind, confirmed, epoch);
                        }
                        let acting = held?
                            .and_then(|held| held.delegation)
                            .map(|delegation| principal_of(&delegation.person, &instance));
                        Ok::<_, sce_rust_session_store::Failure>((
                            judged, with_proof, acting, behind,
                        ))
                    })
                    .await;
                    let judgement = |mark, confirmed, acting, behind| Judgement {
                        incarnation,
                        standing: Standing {
                            incarnation,
                            mark,
                            behind,
                        },
                        confirmed,
                        acting,
                    };
                    match admitted {
                        Ok(Ok((
                            Proved::Judged(sce_rust_session_store::Admission::Current { mark }),
                            with_proof,
                            acting,
                            behind,
                        ))) => {
                            proof_taken = with_proof;
                            Some(judgement(mark, false, acting, behind))
                        }
                        Ok(Ok((
                            Proved::Judged(sce_rust_session_store::Admission::Confirmed {
                                mark,
                                undelivered,
                                ..
                            }),
                            with_proof,
                            acting,
                            behind,
                        ))) => {
                            // docs/adr/0109, D16: what the last incarnation's outbox still owed was
                            // let go of as an expiry lets an entry go.
                            if undelivered > 0 {
                                shared
                                    .front
                                    .metrics()
                                    .count(Counter::OutboxExpiries, undelivered);
                            }
                            // A body that was a proof of a person carries no envelope.
                            proof_taken = with_proof;
                            Some(judgement(mark, true, acting, behind))
                        }
                        Ok(Ok((
                            Proved::Judged(sce_rust_session_store::Admission::Fenced { .. }),
                            _,
                            _,
                            _,
                        ))) => {
                            return fenced(&shared, answered.as_ref());
                        }
                        Ok(Ok((
                            Proved::Judged(sce_rust_session_store::Admission::Full),
                            _,
                            _,
                            _,
                        ))) => {
                            return shared.shed(
                                ServerShed::MaxInstances,
                                ResponseStatus::ServiceUnavailable,
                                settings.retry_after,
                            );
                        }
                        // Another join took the name between the reading of who holds it and this
                        // write, or between this exchange's proof and its confirmation.
                        Ok(Ok((
                            Proved::Judged(sce_rust_session_store::Admission::Held),
                            _,
                            _,
                            _,
                        ))) => {
                            shared.edge(|edge, now| edge.failed(Some(&name), address, now));
                            return shared.unauthorized();
                        }
                        // docs/adr/0116, D2: the offer waits for a proof this exchange did not
                        // carry, or the port refused the one it did: nothing was written, and the
                        // offer stands, until it runs out, for a good one.
                        // It is told no more than that, but for a proof that is good and of too old
                        // an authentication, which the page mends by another sign-in.
                        Ok(Ok((Proved::Refused(ProofRefused::NotFresh), _, _, _))) => {
                            return unproved(&shared, NOT_FRESH);
                        }
                        Ok(Ok((
                            Proved::Judged(sce_rust_session_store::Admission::Unproved)
                            | Proved::Refused(
                                ProofRefused::Malformed
                                | ProofRefused::Challenge
                                | ProofRefused::Signature
                                | ProofRefused::Audience
                                | ProofRefused::Issuer
                                | ProofRefused::Time
                                | ProofRefused::Code,
                            ),
                            _,
                            _,
                            _,
                        ))) => return unproved(&shared, INVALID_PROOF),
                        // docs/adr/0116, D8: the port could not judge the proof, since the
                        // identity provider it asks did not answer. That is no refusal: it is load
                        // the server cannot take now, and the offer stands, as after a refusal.
                        Ok(Ok((Proved::Unavailable(_), _, _, _))) => {
                            return shared.shed(
                                ServerShed::IdentityProvider,
                                ResponseStatus::ServiceUnavailable,
                                settings.retry_after,
                            );
                        }
                        _ => {
                            return shared.shed(
                                ServerShed::Store,
                                ResponseStatus::ServiceUnavailable,
                                settings.retry_after,
                            );
                        }
                    }
                }
            }
        }
    };

    // docs/adr/0109, D10: a durable client's mailbox is its outbox in the store, opened at its
    // exchange (in an incarnation drawn now when the store holds none for it) and acknowledged
    // there before the request's envelopes are taken in, the order of section 22.3. A store that
    // cannot be read or written is answered as load shed: the client is not at fault, and sends
    // again.
    // Named apart from the checkpoint's verdict below, which says whether the exchange's
    // envelopes are durable; this one is the outboxes the client is answered from.
    //
    // docs/adr/0109, D15: the acknowledgement is committed through the pool's committer with the
    // checkpoints handed meanwhile, and waits for that commit, so it runs on the blocking pool
    // rather than on the runtime's workers.
    let incarnation = judged.as_ref().map(|judged| judged.incarnation);
    let durable_outboxes = shared.mailboxes.outboxes_of(&name).cloned();
    if let Some(outboxes) = &durable_outboxes {
        let now = unix_millis();
        let Ok(drawn) = draw_epoch() else {
            return shared.shed(
                ServerShed::RandomSource,
                ResponseStatus::ServiceUnavailable,
                settings.retry_after,
            );
        };
        let outboxes = Arc::clone(outboxes);
        let client = name.clone();
        let acked_in = acked_in.clone();
        let kept = tokio::task::spawn_blocking(move || {
            let Ok(numbered_in) = outboxes.open(&client, incarnation, &drawn, now) else {
                return false;
            };
            let acknowledges = ack > 0 && acked_in.as_deref() == Some(numbered_in.as_str());
            !acknowledges
                || outboxes
                    .acknowledge(&client, &numbered_in, ack, now)
                    .is_ok()
        })
        .await
        .unwrap_or(false);
        if !kept {
            return shared.shed(
                ServerShed::Store,
                ResponseStatus::ServiceUnavailable,
                settings.retry_after,
            );
        }
    }

    // The body is split as §mesh-22.2 frames it, a CBOR sequence whose unreadable tail reaches the
    // core as one last envelope. docs/adr/0152, D4: its value envelopes are none of the mailbox's:
    // they reach no engine and pass no window; each `valueSubscribe` names a subscription and the
    // cursor the client holds of it, and what a client states of the other three is dropped.
    let (envelopes, subscribes) = if proof_taken {
        (Vec::new(), Vec::new())
    } else {
        taken_apart(split_sequence(&body), version)
    };
    // What an answer says was not taken in is bounded by what the request carried.
    if partly && envelopes.len() > PARTIAL_MOST {
        return answer(ResponseStatus::BadRequest);
    }
    let named: Vec<u64> = subscribes
        .iter()
        .map(|subscribe| subscribe.number)
        .collect();
    let (ends, live) = match (shared.subscriptions.get(), incarnation) {
        _ if subscribes.is_empty() => (Vec::new(), Vec::new()),
        // docs/adr/0152, D9: a subscription is served only over a binding whose requests and
        // responses are signed, since its cursors and what it is owed are not numbered.
        _ if !signs(&shared) => (
            subscriptions::unserved(&subscribes, ValueEndReason::NotSigned),
            Vec::new(),
        ),
        (Some(subscriptions), Some(incarnation)) => {
            let subscriptions = Arc::clone(subscriptions);
            let subscriber = name.clone();
            let now = unix_millis();
            let judging = tokio::task::spawn_blocking(move || {
                subscriptions.judge(&subscriber, incarnation, &subscribes, now)
            })
            .await;
            match judging {
                Ok(Ok(judging)) => {
                    // D5: an exchange held since before does not name what was made now, so it is
                    // woken to be answered.
                    if judging.made {
                        if let Some(client) = shared.mailboxes.lock().get(&name) {
                            client.arrived.notify_waiters();
                        }
                    }
                    (judging.ends, judging.live)
                }
                Ok(Err(Refused::Fenced)) => return fenced(&shared, answered.as_ref()),
                _ => {
                    return shared.shed(
                        ServerShed::Store,
                        ResponseStatus::ServiceUnavailable,
                        settings.retry_after,
                    )
                }
            }
        }
        // An audience lists only the instances of open machines, and a server that serves no
        // subscription lists none.
        _ => (
            subscriptions::unserved(&subscribes, ValueEndReason::NotInAudience),
            Vec::new(),
        ),
    };

    // Taken in: the acknowledgement, readiness and the envelopes, told in the order decided
    // (§mesh-22.3), under the client's own order (docs/adr/0109, D15): the exchanges of other
    // clients reach the host at once.
    let (arrived, held_by) = {
        let telling = order.lock().await;
        let (became_ready, arrived) = {
            let mut clients = shared.mailboxes.lock();
            // The exchange is in flight, so its entry is held: no sweep removes it.
            let client = match shared.mailboxes.entry(&mut clients, &name) {
                Ok(client) => client,
                Err(why) => {
                    return shared.shed(
                        why.shed(),
                        ResponseStatus::ServiceUnavailable,
                        settings.retry_after,
                    )
                }
            };
            let current = client.epoch.clone();
            client.acknowledge(ack, acked_in.as_deref(), &current);
            client.version = Some(version);
            let became_ready = !client.ready;
            client.ready = true;
            (became_ready, Arc::clone(&client.arrived))
        };
        let carried = envelopes.len();
        let mut events = Vec::new();
        if became_ready {
            events.push(LinkEvent::Ready(name.clone()));
        }
        events.extend(
            envelopes
                .into_iter()
                .map(|message| frame::arrived(&name, version, message)),
        );
        // docs/adr/0113, D5: an instance's envelopes reach the host with the judgement of its
        // edge, and so does a confirmation that ended an incarnation, which the host tells the
        // sessions that hold the instance.
        let mut made = match judged {
            Some(judged) if judged.confirmed || !events.is_empty() => {
                tell_exchange(&shared, &name, events, Some(judged), partly).await
            }
            _ if events.is_empty() => Durability::Now.into(),
            _ => tell_exchange(&shared, &name, events, None, partly).await,
        };
        drop(telling);
        made.untaken.retain(|place| *place < carried);
        made.untaken.sort_unstable();
        made.untaken.dedup();
        // Only what the request carried waits for a checkpoint: a poll took nothing in.
        (
            arrived,
            if carried > 0 {
                made
            } else {
                Durability::Now.into()
            },
        )
    };
    let InPart {
        durability: held_by,
        untaken,
    } = held_by;

    // A checkpointing host's envelopes are acknowledged by a `200` only once a durable checkpoint
    // holds them (SCE_MESH.md section 10.11). Ones the host could not make durable, or that are
    // not durable within the longest hold, are answered as load shed: the client carries them
    // again, and the duplicate window drops what was taken.
    let durable = match held_by {
        Durability::Now => true,
        Durability::After(sealed) => durable_past(&shared, sealed, settings.max_hold).await,
        Durability::NotDurable => false,
        // docs/adr/0113, D5: a session judged an envelope again as it ran it, found its
        // incarnation ended, and took nothing of it in.
        Durability::Fenced { .. } => return fenced(&shared, answered.as_ref()),
    };
    if !durable {
        return shared.shed(
            ServerShed::Durability,
            ResponseStatus::ServiceUnavailable,
            settings.retry_after,
        );
    }

    // Held while the mailbox is empty and nothing is owed, for at most the shorter of the two
    // bounds: the long poll of §mesh-22.3, answered as soon as an envelope arrives or a
    // subscription becomes due.
    let hold = Duration::from_millis(hold_ms).min(settings.max_hold);
    let until = tokio::time::Instant::now() + hold;
    // docs/adr/0109, D16: counted held from its first wait until it is answered, or dropped
    // with its connection.
    let mut holding: Option<Holding> = None;
    let mut owes = Owes::default();
    // docs/adr/0152, D5: while the exchange may wait, a change past a cursor it named makes its
    // client due. Said before what is owed is read, so that no change falls between the two.
    let waiting_for = shared
        .subscriptions
        .get()
        .filter(|_| !hold.is_zero() && !live.is_empty())
        .map(|subscriptions| subscriptions.wait(&name, &live));
    loop {
        let notified = arrived.notified();
        tokio::pin!(notified);
        notified.as_mut().enable();
        // docs/adr/0109, D10: a stop answers a held exchange at once, with what its mailbox
        // holds.
        let stopped = shared.front.stopped();
        tokio::pin!(stopped);
        stopped.as_mut().enable();
        let waiting = match &durable_outboxes {
            Some(outboxes) => outboxes.holds(&name),
            None => shared
                .mailboxes
                .lock()
                .get(&name)
                .is_some_and(|client| !client.entries.is_empty()),
        };
        // docs/adr/0152, D4: what the subscriptions the request named are owed, each session read
        // at one version, read once the wait is armed, so a change a write keeps meanwhile wakes
        // it: a subscription that becomes due answers the exchange as an envelope that arrives
        // does.
        if !live.is_empty() {
            let Some(read) = owed(&shared, &name, &live, settings.max_response_bytes).await else {
                return shared.shed(
                    ServerShed::Store,
                    ResponseStatus::ServiceUnavailable,
                    settings.retry_after,
                );
            };
            owes = read;
        }
        let owing = !ends.is_empty() || !owes.is_empty();
        if waiting || owing || shared.front.is_stopping() || tokio::time::Instant::now() >= until {
            break;
        }
        // docs/adr/0152, D5: an exchange that leaves out what its client subscribed to beside it
        // would carry no change of it, so it does not wait: the client's next one names all.
        let left_out = match (shared.subscriptions.get(), incarnation) {
            (Some(subscriptions), Some(incarnation)) => {
                subscriptions.leaves_out(&name, incarnation, &named)
            }
            _ => false,
        };
        if left_out {
            break;
        }
        if holding.is_none() {
            holding = Some(Holding::new(Arc::clone(shared.front.metrics())));
        }
        tokio::select! {
            _ = &mut notified => {}
            _ = &mut stopped => {}
            _ = tokio::time::sleep_until(until) => {}
        }
    }
    drop(holding);
    // What is answered waits for nothing: a change from now on is the next exchange's.
    drop(waiting_for);

    // At most `max_response_bytes` of the mailbox (docs/adr/0109, D1); the rest at the next
    // exchange, which the numbering of §mesh-22.3 allows. A durable client's is its outbox
    // (docs/adr/0109, D10), numbered in the outbox's incarnation.
    let (epoch, first, mut body) = match &durable_outboxes {
        Some(outboxes) => match outboxes.response(&name, settings.max_response_bytes) {
            Some(carried) => (
                Some(carried.incarnation),
                carried.first,
                written_in(carried.body, version),
            ),
            None => (None, None, Vec::new()),
        },
        None => {
            let clients = shared.mailboxes.lock();
            match clients.get(&name) {
                Some(client) => {
                    let (first, body) = client.response(settings.max_response_bytes, version);
                    (Some(client.epoch.clone()), first, body)
                }
                None => (None, None, Vec::new()),
            }
        }
    };
    drop(in_flight);
    let Some(epoch) = epoch else {
        // The entry an exchange in flight holds is never removed, so a mailbox of the server's
        // own always numbers; a durable client's outbox the process let go (another process
        // appended to it) is read again at the next exchange. A response naming no incarnation
        // would number nothing, so this one is shed as a store not read.
        return shared.shed(
            ServerShed::Store,
            ResponseStatus::ServiceUnavailable,
            settings.retry_after,
        );
    };
    // docs/adr/0152, D4: what is owed follows the mailbox, in what remains of one budget, each
    // part whole and always the first, so neither starves the other; it is numbered by nothing.
    if let Some(source) = value_source(&shared) {
        let room = settings.max_response_bytes.saturating_sub(body.len());
        body.extend(subscriptions::carry(source, &ends, owes, room, version));
    }
    // docs/adr/0116, D1: what the exchange carries was read after its incarnation was judged, and
    // a held one may have waited long since. Were it ended then, what was read may be the next
    // incarnation's, so it is judged again now that nothing more is read; one that carries nothing
    // gives nothing away.
    if let Some(incarnation) = incarnation.filter(|_| !body.is_empty()) {
        match stands_under(&shared, &name, incarnation).await {
            Some(true) => {}
            Some(false) => return fenced(&shared, answered.as_ref()),
            None => {
                return shared.shed(
                    ServerShed::Store,
                    ResponseStatus::ServiceUnavailable,
                    settings.retry_after,
                )
            }
        }
    }
    // §mesh-22.2: the body is the unacknowledged envelopes it carries as a CBOR sequence,
    // `Sce-Mesh-First` numbers its first (absent when it is empty), and every `200` names its
    // incarnation; the value envelopes after them are numbered by nothing.
    // §mesh-22.9: under `sign:`, a `200` answering a request that carries a nonce is
    // signed over its status, its body's digest and its numbering, and over the request's method,
    // target, acknowledgement and nonce, so that it answers that request alone.
    let first = first.map(|first| first.to_string());
    // docs/adr/0117, D4: every `200` gives the present value of the freshness step, which the
    // client's next request signs, and is signed over it.
    let fresh = shared.present_value(&name);
    // docs/adr/0248, D5: what of the request was not taken in, which its client carries again.
    let untaken = Untaken {
        places: untaken,
        after: settings.retry_after,
    }
    .field();
    let mut fields: Vec<(&str, String)> = alloc::vec![(EPOCH_HEADER, epoch)];
    fields.extend(first.map(|first| (FIRST_HEADER, first)));
    fields.extend(fresh.map(|fresh| (FRESH_HEADER, fresh)));
    fields.extend(untaken.map(|untaken| (UNTAKEN_HEADER, untaken)));
    let mut fields: Vec<(String, String)> = fields
        .into_iter()
        .map(|(name, value)| (name.to_string(), value))
        .collect();
    if let (Some(signer), Some(answered)) = (&settings.signer, &answered) {
        fields.push((CONTENT_DIGEST_HEADER.to_string(), content_digest(&body)));
        let signature = signer.sign_answer(200, &fields, answered);
        fields.extend(signature.into_iter().flatten());
    }
    let mut answered = answer(ResponseStatus::Ok);
    let response = &mut answered.response;
    *response.body_mut() = Full::new(Bytes::from(body));
    response
        .headers_mut()
        .insert(CONTENT_TYPE_NAME, HeaderValue::from_static(CONTENT_TYPE));
    for (name, value) in fields {
        if let (Ok(name), Ok(value)) = (
            HeaderName::from_bytes(name.as_bytes()),
            HeaderValue::from_str(&value),
        ) {
            response.headers_mut().insert(name, value);
        }
    }
    answered
}

/// The messages of a request's body apart from the `valueSubscribe`s they carry (docs/adr/0152,
/// D4), each message of a link of `version` read for the envelope it carries: the messages that
/// are no value envelope, which reach the host, and the subscribes. A value envelope of another
/// pattern, or one whose record does not decode, is dropped: a client sends none, and a repeat
/// states nothing a later request does not.
fn taken_apart(messages: Vec<Vec<u8>>, version: LinkVersion) -> (Vec<Vec<u8>>, Vec<Subscribe>) {
    let mut envelopes = Vec::with_capacity(messages.len());
    let mut subscribes = Vec::new();
    for message in messages {
        let read = match version {
            LinkVersion::Framed => value_wire::read_envelope(&frame::envelope_of(&message)),
            LinkVersion::Bare => value_wire::read_envelope(&message),
        };
        match read {
            None => envelopes.push(message),
            Some((_, Ok(WireValue::Subscribe(subscribe)))) => subscribes.push(subscribe),
            Some(_) => {}
        }
    }
    (envelopes, subscribes)
}

/// Whether the server's binding signs its requests and its responses (docs/adr/0152, D9): the
/// `key` authenticator, and a signer of its responses.
fn signs(shared: &Shared) -> bool {
    matches!(shared.authenticator, Authenticator::Key(_)) && shared.settings.signer.is_some()
}

/// What `subscriber` is owed of `live` (docs/adr/0152, D4), read on the blocking pool, a page of a reset holding
/// no more rows than `budget` bytes could; nothing for a server that serves no subscription.
/// `None` when the store did not answer.
async fn owed(shared: &Shared, subscriber: &str, live: &[Live], budget: usize) -> Option<Owes> {
    let subscriptions = match shared.subscriptions.get() {
        Some(subscriptions) if !live.is_empty() => Arc::clone(subscriptions),
        _ => return Some(Owes::default()),
    };
    let (subscriber, live) = (subscriber.to_string(), live.to_vec());
    tokio::task::spawn_blocking(move || {
        subscriptions.owe(&subscriber, &live, budget, unix_millis())
    })
    .await
    .ok()?
    .ok()
}

/// The machine whose name the value envelopes of a response carry as their source: the server
/// machine, as the subscriptions or the members it serves name it. A server that serves neither
/// is bound to no instance, which alone subscribes (docs/adr/0152, D9), and sends none.
fn value_source(shared: &Shared) -> Option<&str> {
    shared
        .subscriptions
        .get()
        .map(|subscriptions| subscriptions.machine())
        .or_else(|| shared.members.get().map(|members| members.server.as_str()))
}

/// A TLS configuration for the server: `chain` (each certificate DER, the server's own first)
/// with `key` (DER: PKCS#8, PKCS#1 or SEC1), offering HTTP/2 and HTTP/1.1, on `provider`, the
/// host's choice (docs/adr/0079, the amendments of 2026-12-18). With `client_authorities` (each
/// DER) every client must present a certificate one of them issued, which is the `mtls`
/// authenticator's half that TLS keeps, verified on the same provider.
pub fn server_tls(
    chain: Vec<Vec<u8>>,
    key: Vec<u8>,
    client_authorities: Option<Vec<Vec<u8>>>,
    provider: Arc<crate::tls::CryptoProvider>,
) -> Result<Arc<rustls::ServerConfig>, crate::tls::Error> {
    use rustls::pki_types::{CertificateDer, PrivateKeyDer};
    use rustls::server::WebPkiClientVerifier;
    use rustls::{RootCertStore, ServerConfig};

    let key =
        PrivateKeyDer::try_from(key).map_err(|why| rustls::Error::General(why.to_string()))?;
    let chain: Vec<CertificateDer<'static>> = chain.into_iter().map(CertificateDer::from).collect();
    let builder = ServerConfig::builder_with_provider(Arc::clone(&provider))
        .with_safe_default_protocol_versions()?;
    let mut config = match client_authorities {
        None => builder.with_no_client_auth().with_single_cert(chain, key)?,
        Some(authorities) => {
            let mut roots = RootCertStore::empty();
            for authority in authorities {
                roots.add(CertificateDer::from(authority))?;
            }
            let verifier = WebPkiClientVerifier::builder_with_provider(Arc::new(roots), provider)
                .build()
                .map_err(|why| rustls::Error::General(why.to_string()))?;
            builder
                .with_client_cert_verifier(verifier)
                .with_single_cert(chain, key)?
        }
    };
    config.alpn_protocols = alloc::vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    Ok(Arc::new(config))
}

#[cfg(test)]
mod tests {
    use core::sync::atomic::{AtomicBool, AtomicUsize};

    use super::*;
    use crate::addressed::{Addressee, PersonTag};

    mod blobs;
    mod holding;
    mod incarnations;
    mod leaving;
    mod partly;
    mod waiting;

    /// §mesh-22.1: a server serves both versions of the binding and refuses any other at the path.
    /// Red if a version the server does not speak is taken, so that a client writing frames of a
    /// later version would be read as one of these.
    #[test]
    fn a_client_is_named_by_the_last_segment_of_its_versioned_path() {
        assert_eq!(
            client_of("", "/sce-mesh/1/phone"),
            Some((LinkVersion::Bare, "phone"))
        );
        assert_eq!(
            client_of("/api", "/api/sce-mesh/1/phone"),
            Some((LinkVersion::Bare, "phone"))
        );
        assert_eq!(
            client_of("", "/sce-mesh/2/phone"),
            Some((LinkVersion::Framed, "phone"))
        );
        assert_eq!(client_of("", "/sce-mesh/3/phone"), None, "another version");
        assert_eq!(
            client_of("", "/sce-mesh/02/phone"),
            None,
            "not its spelling"
        );
        assert_eq!(
            client_of("", "/sce-mesh/1/a/b/c"),
            None,
            "not one segment, nor a pair"
        );
        assert_eq!(
            client_of("", "/sce-mesh/1/phone/a1"),
            Some((LinkVersion::Bare, "phone/a1")),
            "an instance of an open machine is named by its pair (docs/adr/0113, D2)"
        );
        assert_eq!(
            client_of("", "/sce-mesh/1/phone/a 1"),
            None,
            "no instance id"
        );
        assert_eq!(client_of("", "/sce-mesh/1/"), None, "no name");
        assert_eq!(
            client_of("/api", "/sce-mesh/1/phone"),
            None,
            "not under the base"
        );
    }

    const EPOCH: &str = "00112233445566778899aabbccddeeff";
    const EARLIER: &str = "ffeeddccbbaa99887766554433221100";

    /// An acknowledgement drops what it names, and only when it counts in the incarnation the
    /// mailbox numbers in: one of another incarnation, or of none, names a numbering the mailbox
    /// does not hold.
    #[test]
    fn an_acknowledgement_drops_what_it_names_in_this_incarnation_and_no_more() {
        let mut client = Client::new(EPOCH.to_string());
        for n in 0..5u8 {
            client.entries.push_back((client.next, alloc::vec![n]));
            client.next += 1;
        }
        client.acknowledge(3, None, EPOCH);
        assert_eq!(
            client.entries.len(),
            5,
            "a client that has seen no incarnation"
        );
        client.acknowledge(3, Some(EARLIER), EPOCH);
        assert_eq!(client.entries.len(), 5, "an earlier incarnation's numbers");
        client.acknowledge(3, Some(EPOCH), EPOCH);
        assert_eq!(client.entries.front().map(|(n, _)| *n), Some(4));
        client.acknowledge(5, Some(EPOCH), EPOCH);
        assert!(client.entries.is_empty());
        assert_eq!(client.next, 6, "numbers go on where they were");
    }

    #[test]
    fn a_full_mailbox_refuses_as_a_full_queue_with_its_depth() {
        let mailboxes = Arc::new(Mailboxes {
            capacity: 2,
            max_clients: 2,
            clients: Mutex::new(HashMap::new()),
            durable: OnceLock::new(),
        });
        let mut transport = MailboxTransport {
            mailboxes: Arc::clone(&mailboxes),
        };
        transport.transmit("phone", &[1]).unwrap();
        transport.transmit("phone", &[2]).unwrap();
        let refused = transport.transmit("phone", &[3]).unwrap_err();
        assert_eq!(refused.queue_full, Some(2));
        assert!(!refused.retryable);
        // Another client's mailbox is its own.
        transport.transmit("tablet", &[1]).unwrap();
        let clients = mailboxes.lock();
        let numbers: Vec<u64> = clients["phone"].entries.iter().map(|(n, _)| *n).collect();
        assert_eq!(numbers, [1, 2]);
        assert_ne!(
            clients["phone"].epoch, clients["tablet"].epoch,
            "each mailbox draws its own incarnation"
        );
    }

    /// A mailbox of `capacity` entries per client and room for `max_clients`, and the transport
    /// that puts in it.
    fn mailbox_transport(
        capacity: usize,
        max_clients: usize,
    ) -> (Arc<Mailboxes>, MailboxTransport) {
        let mailboxes = Arc::new(Mailboxes {
            capacity,
            max_clients,
            clients: Mutex::new(HashMap::new()),
            durable: OnceLock::new(),
        });
        let transport = MailboxTransport {
            mailboxes: Arc::clone(&mailboxes),
        };
        (mailboxes, transport)
    }

    /// docs/adr/0116, D1: a mailbox holds what was written for the incarnation that stands and no
    /// other. An envelope of a session that knows the last one alone, sent once an exchange of the
    /// next was admitted, is refused for good, whether the last ever filled the mailbox or not; and
    /// one of a session that knows a later one, which an exchange confirmed at another process,
    /// begins the mailbox anew, so that the last one's numbers count no more. What was put in before
    /// any incarnation was known stays, as at the first exchange. Red if the mailbox asks of an
    /// envelope no incarnation: the next exchange carries it, and the instance may act for another
    /// person by then.
    #[test]
    fn a_mailbox_takes_nothing_written_for_an_incarnation_that_ended() {
        let (mailboxes, mut transport) = mailbox_transport(4, 4);
        let mut put = |bytes: &[u8], under: Option<u64>| {
            transport.transmit_attempt(
                "phone/a1",
                Sending {
                    under,
                    ..Sending::new(bytes)
                },
            )
        };
        let held = || {
            let clients = mailboxes.lock();
            let client = &clients["phone/a1"];
            let entries: Vec<(u64, u8)> = client.entries.iter().map(|(n, e)| (*n, e[0])).collect();
            (client.epoch.clone(), entries)
        };
        put(&[1], None).unwrap();
        put(&[2], Some(7)).unwrap();
        let (first, entries) = held();
        assert_eq!(entries, [(1, 1), (2, 2)]);

        put(&[3], Some(9)).unwrap();
        let (second, entries) = held();
        assert_ne!(first, second, "it numbers in an incarnation of its own");
        assert_eq!(entries, [(1, 3)]);
        let refused = put(&[4], Some(7)).unwrap_err();
        assert!(!refused.retryable);
        assert_eq!(refused.queue_full, None);
        assert_eq!(held(), (second, alloc::vec![(1, 3)]));

        // An exchange of the next one begins the mailbox as an envelope of it does.
        mailboxes.stand_under("phone/a1", 11, None, true, EPOCH.to_string());
        assert_eq!(held(), (EPOCH.to_string(), Vec::new()));
        assert!(put(&[5], Some(9)).is_err());
        put(&[6], Some(11)).unwrap();
        assert_eq!(held(), (EPOCH.to_string(), alloc::vec![(1, 6)]));
    }

    /// docs/adr/0116, the amendment of 2026-12-28: a mailbox takes an envelope for whom its address
    /// was given for alone, by the later of what the session was told and what an exchange here
    /// confirmed, and one refused makes no mailbox. Red if the mailbox judges by the session's word
    /// alone: it was told of alice, and bob signed in since at another process.
    #[test]
    fn a_mailbox_takes_only_what_is_for_whoever_stands_there() {
        let alice = Behind::Person(PersonTag([1; PersonTag::BYTES]));
        let bob = Behind::Person(PersonTag([2; PersonTag::BYTES]));
        let (mailboxes, mut transport) = mailbox_transport(4, 4);
        let mut put = |under, behind, addressed| {
            transport.transmit_attempt(
                "phone/a1",
                Sending {
                    under,
                    behind,
                    addressed,
                    ..Sending::new(&[1])
                },
            )
        };
        let refused = |put: Result<(), TransportFailure>| {
            let refused = put.expect_err("it is for someone else");
            assert!(!refused.retryable, "sent again, it is still not theirs");
            refused.message.expect("why")
        };
        for (under, behind) in [(None, None), (Some(7), Some(alice))] {
            assert_eq!(
                refused(put(under, behind, Addressee::Behind(bob))),
                addressed::GIVEN_FOR_ANOTHER
            );
            assert_eq!(
                refused(put(under, behind, Addressee::Unsaid)),
                addressed::GIVEN_FOR_UNSAID
            );
        }
        assert!(mailboxes.lock().is_empty());

        put(Some(7), Some(alice), Addressee::Behind(alice)).unwrap();
        mailboxes.stand_under("phone/a1", 9, Some(bob), true, EPOCH.to_string());
        assert_eq!(
            refused(put(Some(7), Some(alice), Addressee::Behind(alice))),
            addressed::GIVEN_FOR_ANOTHER
        );
        put(None, None, Addressee::Behind(bob)).unwrap();
        assert_eq!(mailboxes.lock()["phone/a1"].entries.len(), 1);
    }

    /// docs/adr/0085, section 3.4: an answer to one member of the group a client realises waits in
    /// that client's mailbox and leaves in a link frame naming the member, which the client, the
    /// group's relay, forwards to that member alone; the frames before and after it name no one,
    /// and an acknowledgement forgets the member with the entry. Red if the frame names no member,
    /// or the answer is put in the member's own mailbox.
    #[test]
    fn an_answer_to_one_member_leaves_in_a_frame_naming_it() {
        let (mailboxes, mut transport) = mailbox_transport(4, 4);
        {
            let mut clients = mailboxes.lock();
            let relay = mailboxes.entry(&mut clients, "people").expect("room");
            relay.version = Some(LinkVersion::Framed);
        }
        transport.transmit("people", &[6]).unwrap();
        transport.transmit_to("people", "tablet", &[7]).unwrap();
        transport.transmit("people", &[8]).unwrap();

        let mut clients = mailboxes.lock();
        assert!(!clients.contains_key("tablet"), "the member's mailbox");
        let relay = clients.get_mut("people").expect("the relay's mailbox");
        let mut expected = frame::frame(&[6], None).unwrap();
        expected.extend(frame::frame(&[7], Some("tablet")).unwrap());
        expected.extend(frame::frame(&[8], None).unwrap());
        assert_eq!(
            relay.response(usize::MAX, LinkVersion::Framed),
            (Some(1), expected)
        );
        relay.acknowledge(2, Some(EPOCH), EPOCH);
        assert!(relay.members.is_empty(), "the member left with its entry");
    }

    /// §mesh-22.2: a client that posts under `bare`, whose responses have no place for a member,
    /// or that has not posted at all, is refused an answer to one member, which then waits nowhere.
    /// Red if the server queues it, to leave as a bare envelope its relay would send to the whole
    /// group.
    #[test]
    fn an_answer_to_one_member_is_refused_for_a_client_of_version_one() {
        let (mailboxes, mut transport) = mailbox_transport(4, 4);
        let refused = transport
            .transmit_to("people", "tablet", &[7])
            .expect_err("no exchange of the client says how it reads");
        assert!(!refused.retryable);
        {
            let mut clients = mailboxes.lock();
            let relay = mailboxes.entry(&mut clients, "people").expect("room");
            relay.version = Some(LinkVersion::Bare);
        }
        assert!(transport.transmit_to("people", "tablet", &[7]).is_err());
        assert!(mailboxes.lock()["people"].entries.is_empty());
    }

    /// docs/adr/0109, D1: at `max_clients` entries a send to a client the server holds none for
    /// is refused, not queued, and makes no entry. Red if the transport makes an entry past the
    /// bound.
    #[test]
    fn a_send_to_a_client_past_max_clients_makes_no_entry() {
        let mailboxes = Arc::new(Mailboxes {
            capacity: 4,
            max_clients: 1,
            clients: Mutex::new(HashMap::new()),
            durable: OnceLock::new(),
        });
        let mut transport = MailboxTransport {
            mailboxes: Arc::clone(&mailboxes),
        };
        transport.transmit("phone", &[1]).unwrap();
        let refused = transport.transmit("tablet", &[1]).unwrap_err();
        assert_eq!(refused.queue_full, None);
        assert!(!refused.retryable);
        assert_eq!(mailboxes.lock().len(), 1);
        transport
            .transmit("phone", &[2])
            .expect("a held client is still sent to");
    }

    /// docs/adr/0109, D1: an entry that holds nothing (an empty mailbox, no exchange in flight,
    /// not ready) is removed by a sweep, and one the server still owes envelopes, one with an
    /// exchange in flight and one that is ready are kept. Red if the sweep keeps an entry that
    /// holds nothing.
    #[test]
    fn a_sweep_removes_only_the_entries_that_hold_nothing() {
        let mailboxes = Mailboxes {
            capacity: 4,
            max_clients: 8,
            clients: Mutex::new(HashMap::new()),
            durable: OnceLock::new(),
        };
        {
            let mut clients = mailboxes.lock();
            for name in ["gone", "owed", "busy", "ready"] {
                mailboxes.entry(&mut clients, name).expect("room");
            }
            clients
                .get_mut("owed")
                .unwrap()
                .entries
                .push_back((1, alloc::vec![1]));
            clients.get_mut("busy").unwrap().in_flight = 1;
            clients.get_mut("ready").unwrap().ready = true;
        }
        mailboxes.sweep();
        let mut kept: Vec<String> = mailboxes.lock().keys().cloned().collect();
        kept.sort_unstable();
        assert_eq!(kept, ["busy", "owed", "ready"]);
    }

    /// docs/adr/0109, D1: a response carries the oldest envelopes that fit in
    /// `max_response_bytes`, always at least one, and names the first it carries; the rest wait
    /// for the next exchange. Red if a response carries the whole mailbox.
    #[test]
    fn a_response_carries_at_most_its_bound_of_the_mailbox() {
        let mut client = Client::new(EPOCH.to_string());
        for n in 1..=3u64 {
            client.entries.push_back((n, alloc::vec![n as u8; 4]));
        }
        let bare = LinkVersion::Bare;
        assert_eq!(
            client.response(8, bare),
            (Some(1), alloc::vec![1, 1, 1, 1, 2, 2, 2, 2])
        );
        assert_eq!(client.response(7, bare), (Some(1), alloc::vec![1, 1, 1, 1]));
        assert_eq!(
            client.response(2, bare),
            (Some(1), alloc::vec![1, 1, 1, 1]),
            "an envelope larger than the bound still leaves, alone"
        );
        assert_eq!(client.response(usize::MAX, bare).1.len(), 12);
        client.acknowledge(1, Some(EPOCH), EPOCH);
        assert_eq!(
            client.response(8, bare),
            (Some(2), alloc::vec![2, 2, 2, 2, 3, 3, 3, 3])
        );
    }

    /// docs/adr/0109, D1 and D2: an address is counted by the block one subscriber holds: IPv4
    /// as it is, IPv6 by its /64, an IPv4 address mapped into IPv6 as IPv4.
    #[test]
    fn an_address_is_counted_by_its_ipv4_address_or_ipv6_block() {
        let key = |text: &str| address_key(text.parse().expect("an address"));
        assert_eq!(key("192.0.2.7"), key("192.0.2.7"));
        assert_ne!(key("192.0.2.7"), key("192.0.2.8"));
        assert_eq!(key("2001:db8:1:2:aaaa::1"), key("2001:db8:1:2:bbbb::2"));
        assert_ne!(key("2001:db8:1:2::1"), key("2001:db8:1:3::1"));
        assert_eq!(key("::ffff:192.0.2.7"), key("192.0.2.7"));
    }

    fn accepted(
        name: &'static str,
        listen: &'static str,
        authenticator: HttpsAuthenticator,
        mailbox: u32,
    ) -> crate::peers::Peer {
        crate::peers::Peer {
            name,
            config: crate::router::PeerConfig {
                transport: "https",
                buffer: None,
                retry: None,
                stamp_sequence: false,
                delivery: crate::inbound::Delivery {
                    dedup: true,
                    ordered: false,
                },
                responders: crate::router::Responders::Named(&[]),
                deadline_ms: None,
                reply_events: &[],
                causal: None,
            },
            link: PeerLink::HttpsAccept {
                listen,
                authenticator,
                max_hold_ms: 20_000,
                max_body_bytes: 4096,
                absence_ms: 60_000,
                mailbox,
                // Told apart per binding by its mailbox, so the smallest is seen to be taken.
                max_clients: mailbox * 100,
                max_response_bytes: u64::from(mailbox) * 64,
                rate: crate::peers::EdgeRates::DEFAULT,
                trusted_proxies: &[],
                sign: None,
                max_skew_ms: 300_000,
                fresh_ms: None,
                receipt: crate::peers::Receipt::Transport,
                retain_ms: 2_592_000_000,
                blobs: None,
            },
        }
    }

    /// A server built for one address serves every peer accepted there, under the smallest bound
    /// any of their bindings declares; peers on another address are another server's.
    #[test]
    fn an_address_is_served_under_the_smallest_bounds_its_bindings_declare() {
        let peers: &'static [crate::peers::Peer] = Box::leak(Box::new([
            accepted("phone", "0.0.0.0:8443", HttpsAuthenticator::Bearer, 64),
            accepted("tablet", "0.0.0.0:8443", HttpsAuthenticator::Bearer, 16),
            accepted("kiosk", "0.0.0.0:9443", HttpsAuthenticator::Mtls, 8),
        ]));
        let machine = Machine {
            name: "cloud",
            dedup_window: 8,
            gap_timeout_ms: 50,
            peers,
            open_peers: &[],
            instances: crate::peers::Instances::One,
            sessions: None,
        };
        let listening = Listening::on(&machine, "0.0.0.0:8443").expect("two peers there");
        assert_eq!(listening.peers, ["phone", "tablet"]);
        assert_eq!(listening.authenticator, HttpsAuthenticator::Bearer);
        assert_eq!(listening.settings.mailbox, 16);
        assert_eq!(listening.settings.max_hold, Duration::from_millis(20_000));
        assert_eq!(listening.settings.max_body_bytes, 4096);
        assert_eq!(listening.settings.absence, Duration::from_millis(60_000));
        assert_eq!(listening.settings.max_clients, 1_600);
        assert_eq!(listening.settings.max_response_bytes, 1_024);
        assert_eq!(
            Listening::on(&machine, "0.0.0.0:9443").map(|l| l.peers),
            Some(alloc::vec!["kiosk"])
        );
        assert!(Listening::on(&machine, "0.0.0.0:1").is_none());

        let mixed: &'static [crate::peers::Peer] = Box::leak(Box::new([
            accepted("phone", "0.0.0.0:8443", HttpsAuthenticator::Bearer, 64),
            accepted("tablet", "0.0.0.0:8443", HttpsAuthenticator::Install, 64),
        ]));
        let machine = Machine {
            peers: mixed,
            ..machine
        };
        assert!(
            Listening::on(&machine, "0.0.0.0:8443").is_none(),
            "two authenticators on one address"
        );
    }

    /// docs/adr/0109, D9: an address served by one server signs with the one key its bindings
    /// name and holds signed requests to the smallest skew any declares; bindings that name two
    /// keys cannot be one server's. Red if `Listening::on` drops `sign` or takes either key.
    #[test]
    fn an_address_signs_with_the_one_key_its_bindings_name() {
        let signing = |name: &'static str, sign: Option<&'static str>, max_skew_ms: u32| {
            let mut peer = accepted(name, "0.0.0.0:9443", HttpsAuthenticator::Key, 64);
            if let PeerLink::HttpsAccept {
                sign: at,
                max_skew_ms: skew,
                ..
            } = &mut peer.link
            {
                *at = sign;
                *skew = max_skew_ms;
            }
            peer
        };
        let peers: &'static [crate::peers::Peer] = Box::leak(Box::new([
            signing("phone", Some("generated:0a"), 300_000),
            signing("tablet", Some("generated:0a"), 60_000),
        ]));
        let machine = Machine {
            name: "cloud",
            dedup_window: 8,
            gap_timeout_ms: 50,
            peers,
            open_peers: &[],
            instances: crate::peers::Instances::One,
            sessions: None,
        };
        let listening = Listening::on(&machine, "0.0.0.0:9443").expect("two peers there");
        assert_eq!(listening.sign, Some("generated:0a"));
        assert_eq!(listening.settings.max_skew, Duration::from_secs(60));
        assert_eq!(
            listening.settings.signer, None,
            "the key is the host's to resolve"
        );

        let two: &'static [crate::peers::Peer] = Box::leak(Box::new([
            signing("phone", Some("generated:0a"), 300_000),
            signing("tablet", Some("generated:0b"), 300_000),
        ]));
        let machine = Machine {
            peers: two,
            ..machine
        };
        assert!(
            Listening::on(&machine, "0.0.0.0:9443").is_none(),
            "two signing keys on one address"
        );
    }

    /// The `Authorization` value of the installation secret of 32 bytes of `byte`.
    fn install(byte: u8) -> String {
        use base64::Engine as _;

        alloc::format!(
            "{INSTALL_SCHEME} {}",
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode([byte; 32])
        )
    }

    /// §mesh-22.5, ADR 0109 D3: a name is pinned, in the store the server was given, to the first
    /// secret it brings, and any other secret is answered `401` naming the scheme; once the pin is
    /// removed from the store, the next secret the name brings is pinned.
    #[test]
    fn a_name_is_pinned_to_the_first_secret_and_refuses_any_other() {
        use super::super::HttpsTransport;

        let pins = MemoryCredentials::new();
        let Serving {
            _runtime,
            server: _,
            address,
            port,
        } = serving_authenticated(
            Authenticator::Install(Arc::new(pins.clone())),
            |_events: Vec<LinkEvent>| {},
            Duration::from_secs(5),
        );
        let exchange = |byte: u8| {
            port.exchange(request_authorized(
                "phone",
                address,
                Vec::new(),
                install(byte).as_str(),
            ))
            .expect("a response")
        };
        assert_eq!(exchange(1).status, 200, "the first secret");
        assert_eq!(
            pins.pinned("phone").expect("the pin"),
            Some(install_digest(&[1; 32]).to_vec()),
            "the name is pinned to the secret's SHA-256 in the store given"
        );
        assert_eq!(exchange(1).status, 200, "the same secret again");
        let refused = exchange(2);
        assert_eq!(refused.status, 401, "a second secret");
        assert_eq!(refused.header("WWW-Authenticate"), Some(INSTALL_SCHEME));
        assert_eq!(
            pins.pinned("phone").expect("the pin"),
            Some(install_digest(&[1; 32]).to_vec()),
            "a second secret replaced nothing"
        );
        assert!(pins.unpin("phone").expect("the operator removes the pin"));
        assert_eq!(
            exchange(2).status,
            200,
            "an unpinned name pins the next secret it brings"
        );
        assert_eq!(exchange(1).status, 401, "and refuses the first now");
    }

    /// A pin store whose medium fails: on every read when `reads_fail`, else only when it is
    /// asked to pin.
    struct FailingPins {
        reads_fail: bool,
    }

    impl PinStore for FailingPins {
        fn pinned(&self, _: &str) -> Result<Option<Vec<u8>>, sce_rust_session_store::Failure> {
            if self.reads_fail {
                Err(sce_rust_session_store::Failure::new("the medium is gone"))
            } else {
                Ok(None)
            }
        }

        fn pin(&self, _: &str, _: &[u8]) -> Result<Vec<u8>, sce_rust_session_store::Failure> {
            Err(sce_rust_session_store::Failure::new("the medium is gone"))
        }

        fn unpin(&self, _: &str) -> Result<bool, sce_rust_session_store::Failure> {
            Err(sce_rust_session_store::Failure::new("the medium is gone"))
        }

        fn pins(
            &self,
        ) -> Result<Vec<sce_rust_session_store::PinRow>, sce_rust_session_store::Failure> {
            Err(sce_rust_session_store::Failure::new("the medium is gone"))
        }

        fn repin(
            &self,
            _: &str,
            _: &[u8],
            _: &[u8],
        ) -> Result<bool, sce_rust_session_store::Failure> {
            Err(sce_rust_session_store::Failure::new("the medium is gone"))
        }
    }

    /// ADR 0109, D3: a pin store that cannot be read, or cannot keep the pin, answers the exchange
    /// `503` with `Retry-After`, as load shed: the client is not at fault, and is not told `401`.
    #[test]
    fn a_pin_store_that_fails_is_answered_as_load_shed() {
        use super::super::HttpsTransport;

        for reads_fail in [true, false] {
            let Serving {
                _runtime,
                server: _,
                address,
                port,
            } = serving_authenticated(
                Authenticator::Install(Arc::new(FailingPins { reads_fail })),
                |_events: Vec<LinkEvent>| {},
                Duration::from_secs(5),
            );
            let shed = port
                .exchange(request_authorized(
                    "phone",
                    address,
                    Vec::new(),
                    install(1).as_str(),
                ))
                .expect("a response");
            assert_eq!(shed.status, 503, "reads fail: {reads_fail}");
            assert_eq!(shed.header("Retry-After"), Some("1"));
        }
    }

    /// ADR 0109, D3: the `bearer` authenticator over a credential store admits a token the store
    /// holds for the name the path claims, and answers `401` for another name, an expired token
    /// and a revoked one.
    #[test]
    fn a_stored_token_admits_its_name_until_it_expires_or_is_revoked() {
        use super::super::HttpsTransport;
        use sce_rust_crypto::credential::{token_digest, token_text};
        use sce_rust_session_store::{CredentialStore, TokenRow, TokenStore};

        let store = MemoryCredentials::new();
        let token = token_text(&[0x42; 32]);
        let other = token_text(&[0x43; 32]);
        for (text, name) in [(token.as_str(), "phone"), (other.as_str(), "tablet")] {
            store
                .issue(&TokenRow {
                    digest: token_digest(text),
                    name: name.to_string(),
                    issued_ms: 1_000,
                    expires_ms: 2_000,
                    revoked: false,
                    sealed: Vec::new(),
                })
                .expect("issuing a token");
        }
        let now = Arc::new(AtomicU64::new(1_500));
        let Serving {
            _runtime,
            server: _,
            address,
            port,
        } = serving_authenticated(
            Authenticator::stored_tokens(StoredTokens::with_clock(Arc::new(store.clone()), {
                let now = Arc::clone(&now);
                Box::new(move || now.load(Ordering::SeqCst))
            })),
            |_events: Vec<LinkEvent>| {},
            Duration::from_secs(5),
        );
        let status = |text: &str| {
            port.exchange(request_authorized(
                "phone",
                address,
                Vec::new(),
                &alloc::format!("{BEARER_SCHEME} {text}"),
            ))
            .expect("a response")
            .status
        };
        assert_eq!(status(token.as_str()), 200, "phone's token");
        assert_eq!(
            status(other.as_str()),
            401,
            "tablet's token claims no phone"
        );
        assert_eq!(status("t"), 401, "a text that is no token");
        now.store(2_000, Ordering::SeqCst);
        assert_eq!(status(token.as_str()), 401, "expired");
        now.store(1_500, Ordering::SeqCst);
        assert_eq!(status(token.as_str()), 200, "before its expiry again");
        store.revoke("phone").expect("revoking phone");
        assert_eq!(status(token.as_str()), 401, "revoked");
    }

    /// A host whose endpoint checkpoints, its endpoint sealed through `sealed` whenever envelopes
    /// are admitted; it counts the envelopes it is handed.
    struct Checkpointing {
        sealed: u64,
        received: Arc<AtomicUsize>,
    }

    impl ServerHost for Checkpointing {
        fn deliver(&self, events: Vec<LinkEvent>) -> Durability {
            let carried = events
                .iter()
                .filter(|event| matches!(event, LinkEvent::Received(..)))
                .count();
            self.received.fetch_add(carried, Ordering::SeqCst);
            Durability::After(self.sealed)
        }
    }

    /// A host that could not make durable what it took in, as a keyed pool whose store failed
    /// the checkpoint's write reports it; it counts the envelopes it is handed.
    struct Unwritten {
        received: Arc<AtomicUsize>,
    }

    impl ServerHost for Unwritten {
        fn deliver(&self, events: Vec<LinkEvent>) -> Durability {
            let carried = events
                .iter()
                .filter(|event| matches!(event, LinkEvent::Received(..)))
                .count();
            self.received.fetch_add(carried, Ordering::SeqCst);
            Durability::NotDurable
        }
    }

    /// A server on a loopback port, the runtime it runs on, and the reference adapter that reaches
    /// it directly.
    struct Serving {
        // Held so that the server runs for as long as the test does.
        _runtime: tokio::runtime::Runtime,
        server: HttpsServer,
        address: std::net::SocketAddr,
        port: Arc<super::super::adapter::HyperTransport>,
    }

    /// A server of `phone` on a loopback port, with `host` behind it, holding an exchange at most
    /// `max_hold`, admitting the bearer token `t` for `phone`.
    fn serving(host: impl ServerHost, max_hold: Duration) -> Serving {
        serving_with(
            ServerSettings {
                max_hold,
                ..ServerSettings::default()
            },
            |name: &str| name == "phone",
            host,
        )
    }

    /// A server with `settings` on a loopback port, with `host` behind it, binding every name
    /// `bound` names, each proving it with the token `t`.
    fn serving_with(
        settings: ServerSettings,
        bound: impl Fn(&str) -> bool + Send + Sync + 'static,
        host: impl ServerHost,
    ) -> Serving {
        let bound = Arc::new(bound);
        let checked = Arc::clone(&bound);
        let server = HttpsServer::new(
            settings,
            Authenticator::Bearer(Arc::new(move |name: &str, token: &str| {
                checked(name) && token == "t"
            })),
            move |name| bound(name),
            host,
        )
        .expect("a server");
        listening(server)
    }

    /// A server of `phone` on a loopback port, checking names with `authenticator`, with `host`
    /// behind it, holding an exchange at most `max_hold`.
    fn serving_authenticated(
        authenticator: Authenticator,
        host: impl ServerHost,
        max_hold: Duration,
    ) -> Serving {
        let server = HttpsServer::new(
            ServerSettings {
                max_hold,
                ..ServerSettings::default()
            },
            authenticator,
            |name| name == "phone",
            host,
        )
        .expect("a server");
        listening(server)
    }

    /// `server` on a loopback port, the runtime it runs on, and the reference adapter.
    fn listening(server: HttpsServer) -> Serving {
        listening_on(server, 2)
    }

    /// [`listening`] on a runtime of `threads` threads.
    fn listening_on(server: HttpsServer, threads: usize) -> Serving {
        use super::super::adapter::{AdapterSettings, HyperTransport, ProxyPolicy};

        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(threads)
            .enable_all()
            .build()
            .expect("a runtime");
        let listener = runtime
            .block_on(TcpListener::bind("127.0.0.1:0"))
            .expect("a loopback port");
        let address = listener.local_addr().expect("its address");
        runtime.spawn({
            let server = server.clone();
            async move {
                let _ = server.serve(listener, None).await;
            }
        });
        let port = Arc::new(
            HyperTransport::new(
                AdapterSettings {
                    proxy: ProxyPolicy::Direct,
                    ..AdapterSettings::default()
                },
                sce_rust_tls::default_provider(),
            )
            .expect("an adapter"),
        );
        Serving {
            _runtime: runtime,
            server,
            address,
            port,
        }
    }

    /// An exchange of `phone` with the server at `address`, carrying `body`, asking for no hold,
    /// with the bearer token `t`.
    fn request_to(address: std::net::SocketAddr, body: Vec<u8>) -> super::super::HttpsRequest {
        request_as("phone", address, body)
    }

    /// An exchange of `name` with the server at `address`, carrying `body`, asking for no hold,
    /// with the bearer token `t`.
    fn request_as(
        name: &str,
        address: std::net::SocketAddr,
        body: Vec<u8>,
    ) -> super::super::HttpsRequest {
        request_authorized(name, address, body, "Bearer t")
    }

    /// An exchange of `name` with the server at `address`, carrying `body`, asking for no hold,
    /// with `authorization` as its `Authorization` header.
    fn request_authorized(
        name: &str,
        address: std::net::SocketAddr,
        body: Vec<u8>,
        authorization: &str,
    ) -> super::super::HttpsRequest {
        super::super::HttpsRequest {
            method: RequestMethod::Post,
            url: alloc::format!("http://{address}/sce-mesh/1/{name}"),
            headers: alloc::vec![
                ("Content-Type".to_string(), CONTENT_TYPE.to_string()),
                (ACK_HEADER.to_string(), "0".to_string()),
                (HOLD_HEADER.to_string(), "0".to_string()),
                ("Authorization".to_string(), authorization.to_string()),
            ],
            body,
            timeout: Duration::from_secs(10),
        }
    }

    /// [`request_as`], posted under `framed` (§mesh-22.1): each item of its body a link frame.
    fn framed_request(
        name: &str,
        address: std::net::SocketAddr,
        body: Vec<u8>,
    ) -> super::super::HttpsRequest {
        super::super::HttpsRequest {
            url: alloc::format!("http://{address}{}{name}", super::super::PATH_PREFIX),
            ..request_as(name, address, body)
        }
    }

    /// A host that is a group's relay: it runs no machine, and forwards what each member posts
    /// through the server's own transport (docs/adr/0085, section 3.2).
    struct Relaying {
        relay: Mutex<crate::relay::GroupRelay>,
        transport: Arc<OnceLock<MailboxTransport>>,
    }

    impl ServerHost for Relaying {
        fn deliver(&self, events: Vec<LinkEvent>) -> Durability {
            if let Some(transport) = self.transport.get() {
                let mut transport = transport.clone();
                let mut relay = self.relay.lock().expect(HELD);
                for event in events {
                    relay.take(event, &mut transport);
                }
            }
            Durability::Now
        }
    }

    /// docs/adr/0085, section 3.4: over the HTTPS binding a group's relay is a server whose host
    /// forwards what each member posts. An answer a member posts in a frame naming another reaches
    /// that member's mailbox alone, which it reads under the group's name, and a change for the
    /// group reaches every other member. Red if the server reads no member from a frame, or the
    /// relay forwards the answer to the whole group.
    #[test]
    fn an_answer_reaches_one_member_through_a_relay_over_https() {
        use super::super::HttpsTransport;

        let transport = Arc::new(OnceLock::new());
        let Serving {
            _runtime,
            server,
            address,
            port,
        } = serving_with(
            ServerSettings::default(),
            |name: &str| ["alice", "bob", "carol"].contains(&name),
            Relaying {
                relay: Mutex::new(crate::relay::GroupRelay::new()),
                transport: Arc::clone(&transport),
            },
        );
        assert!(transport.set(server.transport()).is_ok());
        let exchange = |name: &str, body: Vec<u8>| {
            let response = port
                .exchange(framed_request(name, address, body))
                .expect("a response");
            assert_eq!(response.status, 200, "{name}");
            response.body
        };
        for name in ["alice", "bob", "carol"] {
            assert!(exchange(name, Vec::new()).is_empty(), "{name} joins");
        }

        let answer = frame::frame(&[0x42], Some("bob")).unwrap();
        assert!(exchange("alice", answer).is_empty());
        let to_bob = frame::frame(&[0x42], None).unwrap();
        assert_eq!(exchange("bob", Vec::new()), to_bob, "bob's answer");
        assert!(exchange("carol", Vec::new()).is_empty(), "not carol's");
        assert!(exchange("alice", Vec::new()).is_empty(), "nor its sender's");

        let change = frame::frame(&[0x43], None).unwrap();
        assert!(exchange("carol", change.clone()).is_empty());
        assert_eq!(exchange("alice", Vec::new()), change, "the group's change");
        let mut both = to_bob;
        both.extend_from_slice(&change);
        assert_eq!(
            exchange("bob", Vec::new()),
            both,
            "bob acknowledged nothing yet"
        );
    }

    /// A server whose host's endpoint checkpoints answers an exchange that carried envelopes only
    /// once the host reports durable a checkpoint above the one sealed when they were admitted
    /// (SCE_MESH.md section 10.11); an exchange that carried none is answered at once, and every
    /// `200` names the server's incarnation.
    #[test]
    fn a_checkpointing_host_answers_once_a_checkpoint_holding_the_envelopes_is_durable() {
        use super::super::HttpsTransport;

        let received = Arc::new(AtomicUsize::new(0));
        let Serving {
            _runtime,
            server,
            address,
            port,
        } = serving(
            Checkpointing {
                sealed: 4,
                received: Arc::clone(&received),
            },
            Duration::from_secs(5),
        );
        assert_eq!(
            server.epoch_of("phone"),
            None,
            "no entry before an exchange"
        );

        let poll = port
            .exchange(request_to(address, Vec::new()))
            .expect("a response");
        assert_eq!(poll.status, 200, "a poll waits for no checkpoint");
        let epoch = server.epoch_of("phone").expect("an entry for the client");
        assert!(is_epoch(&epoch), "{epoch}");
        assert_eq!(poll.header(EPOCH_HEADER), Some(epoch.as_str()));

        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn({
            let port = Arc::clone(&port);
            move || {
                let _ = tx.send(port.exchange(request_to(address, alloc::vec![0x01])));
            }
        });
        assert!(
            rx.recv_timeout(Duration::from_millis(300)).is_err(),
            "answered before a checkpoint holding the envelope was durable"
        );
        server.durable(4);
        assert!(
            rx.recv_timeout(Duration::from_millis(300)).is_err(),
            "the checkpoint sealed before the envelope was admitted does not hold it"
        );
        server.durable(5);
        let answered = rx
            .recv_timeout(Duration::from_secs(5))
            .expect("answered once durable")
            .expect("a response");
        assert_eq!(answered.status, 200);
        assert_eq!(answered.header(EPOCH_HEADER), Some(epoch.as_str()));
        assert_eq!(received.load(Ordering::SeqCst), 1);
    }

    /// An exchange whose envelopes the host could not make durable (its checkpoint's write failed,
    /// or a fence refused it) is answered `503` with `Retry-After` at once, as load shed, never
    /// `200` (SCE_MESH.md section 10.11): the client carries them again. A poll, which carries
    /// nothing, is answered `200` whatever the host says.
    #[test]
    fn an_exchange_whose_envelopes_the_host_could_not_make_durable_is_shed() {
        use super::super::HttpsTransport;

        let received = Arc::new(AtomicUsize::new(0));
        let max_hold = Duration::from_secs(5);
        let Serving {
            _runtime,
            server,
            address,
            port,
        } = serving(
            Unwritten {
                received: Arc::clone(&received),
            },
            max_hold,
        );

        let poll = port
            .exchange(request_to(address, Vec::new()))
            .expect("a response");
        assert_eq!(poll.status, 200, "a poll waits for no checkpoint");
        assert_eq!(
            poll.header(EPOCH_HEADER),
            server.epoch_of("phone").as_deref()
        );

        for _ in 0..2 {
            let started = Instant::now();
            let shed = port
                .exchange(request_to(address, alloc::vec![0x01]))
                .expect("a response");
            assert_eq!(shed.status, 503, "acknowledged what is not durable");
            assert_eq!(shed.header("Retry-After"), Some("1"));
            assert_eq!(shed.header(EPOCH_HEADER), None, "a 503 numbers nothing");
            assert!(shed.body.is_empty());
            assert!(
                started.elapsed() < max_hold,
                "a host that could not make them durable is not waited for"
            );
        }
        assert_eq!(
            received.load(Ordering::SeqCst),
            2,
            "each copy reached the host"
        );
    }

    /// What [`Meeting`] saw of the calls its server made.
    #[derive(Default)]
    struct Met {
        /// The client of each call inside `deliver` now.
        inside: Mutex<Vec<String>>,
        changed: std::sync::Condvar,
        /// The most clients that were inside at once.
        most: AtomicUsize,
        /// Whether two calls for one client were ever inside at once.
        overlapped: AtomicBool,
    }

    /// A host that notes whose deliveries are inside it at once (docs/adr/0109, D15): each call
    /// waits, at most half a second, until a call for another client is inside too.
    struct Meeting(Arc<Met>);

    impl ServerHost for Meeting {
        fn deliver(&self, events: Vec<LinkEvent>) -> Durability {
            let client = events
                .iter()
                .find_map(|event| match event {
                    LinkEvent::Ready(name)
                    | LinkEvent::Received(name, _)
                    | LinkEvent::Lost(name, _) => Some(name.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            let clients = |inside: &[String]| {
                let mut names = inside.to_vec();
                names.sort_unstable();
                names.dedup();
                names.len()
            };
            let met = &self.0;
            let mut inside = met.inside.lock().expect(HELD);
            if inside.contains(&client) {
                met.overlapped.store(true, Ordering::SeqCst);
            }
            inside.push(client.clone());
            met.most.fetch_max(clients(&inside), Ordering::SeqCst);
            met.changed.notify_all();
            let until = Instant::now() + Duration::from_millis(500);
            while clients(&inside) < 2 {
                let left = until.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    break;
                }
                inside = met.changed.wait_timeout(inside, left).expect(HELD).0;
            }
            if let Some(at) = inside.iter().position(|name| *name == client) {
                inside.remove(at);
            }
            met.changed.notify_all();
            Durability::Now
        }
    }

    /// docs/adr/0109, D15: the server tells its host the exchanges of different clients at once,
    /// and those of one client one at a time. Two clients that post together are inside the
    /// host's `deliver` together; two exchanges of one client never are. Red if the server holds
    /// one lock across every client's delivery (the two clients never meet: at most one is
    /// inside), or no order for a client (its two exchanges overlap).
    #[test]
    fn clients_are_delivered_at_once_and_each_one_at_a_time() {
        use super::super::HttpsTransport;

        let met = Arc::new(Met::default());
        let Serving {
            _runtime,
            server: _,
            address,
            port,
        } = serving_with(
            ServerSettings {
                rates: EdgeRates::NONE,
                ..ServerSettings::default()
            },
            |name: &str| name == "phone" || name == "tablet",
            Meeting(Arc::clone(&met)),
        );
        let post = |name: &'static str| {
            let port = Arc::clone(&port);
            std::thread::spawn(move || {
                port.exchange(request_as(name, address, alloc::vec![0x01]))
                    .expect("a response")
                    .status
            })
        };

        for exchange in [post("phone"), post("tablet")] {
            assert_eq!(exchange.join().expect("no exchange panicked"), 200);
        }
        assert_eq!(
            met.most.load(Ordering::SeqCst),
            2,
            "two clients' exchanges did not reach the host at once"
        );

        for exchange in [post("phone"), post("phone")] {
            assert_eq!(exchange.join().expect("no exchange panicked"), 200);
        }
        assert!(
            !met.overlapped.load(Ordering::SeqCst),
            "two exchanges of one client were inside the host at once"
        );
    }

    /// Wait, at most five seconds, until `holds` is true of the server; whether it became so.
    fn eventually(server: &HttpsServer, holds: impl Fn(&HttpsServer) -> bool) -> bool {
        let until = Instant::now() + Duration::from_secs(5);
        while Instant::now() < until {
            if holds(server) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        holds(server)
    }

    /// docs/adr/0109, D1: a server shown ten thousand names that each make one exchange and go
    /// away holds none of them once they are absent: each entry is removed when it holds nothing.
    /// Red if an entry is never removed: ten thousand stay.
    #[test]
    fn names_that_make_one_exchange_and_go_away_cost_nothing_once_absent() {
        use super::super::HttpsTransport;

        let Serving {
            _runtime,
            server,
            address,
            port,
        } = serving_with(
            ServerSettings {
                absence: Duration::from_millis(100),
                // Ten thousand exchanges from one address as fast as the loopback carries them:
                // what is judged here is what they leave behind, not their rate.
                rates: EdgeRates::NONE,
                ..ServerSettings::default()
            },
            |name: &str| name.starts_with('n'),
            |_: Vec<LinkEvent>| {},
        );
        for n in 0..10_000u32 {
            let name = alloc::format!("n{n}");
            let answered = port
                .exchange(request_as(&name, address, Vec::new()))
                .expect("a response");
            assert_eq!(answered.status, 200, "{name}");
        }
        assert!(
            eventually(&server, |server| server.clients() == 0),
            "{} entries are still held",
            server.clients()
        );
    }

    /// docs/adr/0109, D1: at `max_clients` entries an exchange for a name the server holds none
    /// for is answered `503` with `Retry-After`, and the names it holds are still served. Red if
    /// an entry is made past the bound.
    #[test]
    fn an_exchange_for_a_name_past_max_clients_is_shed() {
        use super::super::HttpsTransport;

        let Serving {
            _runtime,
            server,
            address,
            port,
        } = serving_with(
            ServerSettings {
                max_clients: 2,
                ..ServerSettings::default()
            },
            |_: &str| true,
            |_: Vec<LinkEvent>| {},
        );
        for name in ["a", "b"] {
            let answered = port
                .exchange(request_as(name, address, Vec::new()))
                .expect("a response");
            assert_eq!(answered.status, 200, "{name}");
        }
        let shed = port
            .exchange(request_as("c", address, Vec::new()))
            .expect("a response");
        assert_eq!(shed.status, 503);
        assert_eq!(shed.header("Retry-After"), Some("1"));
        assert_eq!(server.clients(), 2);
        let served = port
            .exchange(request_as("a", address, Vec::new()))
            .expect("a response");
        assert_eq!(served.status, 200, "a held name is still served");
    }

    /// Bytes `request` written on a plain connection to `address`, and what the server sent back
    /// until it closed the connection, sent a whole response head, or `wait` passed.
    fn raw_exchange(address: std::net::SocketAddr, request: &[u8], wait: Duration) -> Vec<u8> {
        use std::io::{Read, Write};

        let mut stream = std::net::TcpStream::connect(address).expect("a connection");
        stream.write_all(request).expect("written");
        stream.set_read_timeout(Some(wait)).expect("a read timeout");
        let mut answer = Vec::new();
        let mut buffer = [0u8; 1024];
        loop {
            match stream.read(&mut buffer) {
                Ok(0) | Err(_) => break,
                Ok(read) => answer.extend_from_slice(&buffer[..read]),
            }
            if answer.windows(4).any(|end| end == b"\r\n\r\n") {
                break;
            }
        }
        answer
    }

    /// docs/adr/0109, D1: a client that sends a request's head too slowly has its connection
    /// closed at `header_timeout`, and one that sends its body too slowly is answered `408` at
    /// `body_timeout`. Red if either bound is not applied: the connection then stays open, unread,
    /// until the test's wait of five seconds passes.
    #[test]
    fn a_slow_head_and_a_slow_body_are_cut_off_at_their_bounds() {
        let Serving {
            _runtime, address, ..
        } = serving_with(
            ServerSettings {
                header_timeout: Duration::from_millis(200),
                body_timeout: Duration::from_millis(200),
                ..ServerSettings::default()
            },
            |name: &str| name == "phone",
            |_: Vec<LinkEvent>| {},
        );

        let started = Instant::now();
        let head = raw_exchange(
            address,
            b"POST /sce-mesh/1/phone HTTP/1.1\r\nHost: x\r\n",
            Duration::from_secs(5),
        );
        assert!(
            started.elapsed() < Duration::from_secs(4),
            "a head that never ends is cut off: {:?}",
            String::from_utf8_lossy(&head)
        );

        let started = Instant::now();
        let body = raw_exchange(
            address,
            b"POST /sce-mesh/1/phone HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer t\r\n\
              Content-Type: application/cbor-seq\r\nContent-Length: 10\r\n\r\n",
            Duration::from_secs(5),
        );
        assert!(
            body.starts_with(b"HTTP/1.1 408"),
            "{:?}",
            String::from_utf8_lossy(&body)
        );
        assert!(started.elapsed() < Duration::from_secs(4));
    }

    /// docs/adr/0109, D1: a connection past `max_connections_per_address` from one address is
    /// closed at accept; once the first closes, the address is served again. Red if the bound is
    /// not applied: the second connection is then held open, unread, past the test's wait.
    #[test]
    fn a_connection_past_its_address_bound_is_closed_at_accept() {
        use super::super::HttpsTransport;

        let Serving {
            _runtime,
            address,
            port,
            ..
        } = serving_with(
            ServerSettings {
                max_connections_per_address: 1,
                ..ServerSettings::default()
            },
            |name: &str| name == "phone",
            |_: Vec<LinkEvent>| {},
        );
        let first = std::net::TcpStream::connect(address).expect("a connection");
        let started = Instant::now();
        let second = raw_exchange(address, b"", Duration::from_secs(5));
        assert!(second.is_empty());
        assert!(
            started.elapsed() < Duration::from_secs(4),
            "the second connection was closed at accept"
        );
        drop(first);
        let mut served = None;
        let until = Instant::now() + Duration::from_secs(5);
        while Instant::now() < until {
            if let Ok(answered) = port.exchange(request_to(address, Vec::new())) {
                served = Some(answered.status);
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(served, Some(200), "the address is served again");
    }

    /// docs/adr/0109, D2: a `401` storm from one address stops reaching the authenticator once
    /// its failures are past their rate: each exchange after is answered `429` with
    /// `Retry-After`, the authenticator is not run for it, and an established client is still
    /// served. Red if the server runs the authenticator before asking the failure limiters.
    #[test]
    fn a_storm_of_failed_authentications_stops_reaching_the_authenticator() {
        use super::super::HttpsTransport;

        let checked = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&checked);
        let server = HttpsServer::new(
            ServerSettings {
                rates: EdgeRates {
                    failed_auth: Some(EdgeRate {
                        interval_ms: 60_000,
                        burst: 3,
                    }),
                    ..EdgeRates::NONE
                },
                ..ServerSettings::default()
            },
            Authenticator::Bearer(Arc::new(move |name: &str, token: &str| {
                counted.fetch_add(1, Ordering::SeqCst);
                name == "phone" && token == "t"
            })),
            |_: &str| true,
            |_: Vec<LinkEvent>| {},
        )
        .expect("a server");
        let Serving {
            _runtime,
            address,
            port,
            ..
        } = listening(server);
        let guess = |name: &str| {
            let mut request = request_as(name, address, Vec::new());
            for header in &mut request.headers {
                if header.0 == "Authorization" {
                    header.1 = "Bearer guess".to_string();
                }
            }
            port.exchange(request).expect("a response")
        };
        for _ in 0..3 {
            assert_eq!(guess("victim").status, 401);
        }
        assert_eq!(checked.load(Ordering::SeqCst), 3);
        for _ in 0..20 {
            let refused = guess("victim");
            assert_eq!(refused.status, 429);
            let wait: u64 = refused
                .header("Retry-After")
                .and_then(|value| value.parse().ok())
                .expect("a wait in seconds");
            assert!((1..=60).contains(&wait), "{wait}");
        }
        assert_eq!(
            checked.load(Ordering::SeqCst),
            3,
            "no guess past the rate reached the authenticator"
        );
        assert_eq!(
            guess("phone").status,
            429,
            "every name from the guessing address waits"
        );
    }

    /// docs/adr/0109, D2: every exchange from one address is held to the address's rate, and one
    /// past it is answered `429` with the limiter's wait rounded up to a second. Red if the
    /// address limiter is not asked.
    #[test]
    fn exchanges_past_the_rate_of_their_address_are_answered_429() {
        use super::super::HttpsTransport;

        let Serving {
            _runtime,
            address,
            port,
            ..
        } = serving_with(
            ServerSettings {
                rates: EdgeRates {
                    address: Some(EdgeRate {
                        interval_ms: 60_000,
                        burst: 2,
                    }),
                    ..EdgeRates::NONE
                },
                ..ServerSettings::default()
            },
            |name: &str| name == "phone",
            |_: Vec<LinkEvent>| {},
        );
        for _ in 0..2 {
            let answered = port
                .exchange(request_to(address, Vec::new()))
                .expect("a response");
            assert_eq!(answered.status, 200);
        }
        let refused = port
            .exchange(request_to(address, Vec::new()))
            .expect("a response");
        assert_eq!(refused.status, 429);
        let wait: u64 = refused
            .header("Retry-After")
            .and_then(|value| value.parse().ok())
            .expect("a wait in seconds");
        assert!((59..=60).contains(&wait), "{wait}");
    }

    /// docs/adr/0109, D2: the server's bounds of one address merge the bindings there by taking
    /// the stricter of each limiter, and trusting only the proxies every binding trusts.
    #[test]
    fn an_address_takes_the_stricter_rates_of_its_bindings() {
        assert_eq!(
            stricter(
                Some(EdgeRate {
                    interval_ms: 10,
                    burst: 200
                }),
                Some(EdgeRate {
                    interval_ms: 50,
                    burst: 300
                })
            ),
            Some(EdgeRate {
                interval_ms: 50,
                burst: 200
            })
        );
        let on = Some(EdgeRate {
            interval_ms: 1,
            burst: 1,
        });
        assert_eq!(stricter(on, None), on);
        assert_eq!(stricter(None, on), on);
        assert_eq!(stricter(None, None), None);
    }

    use super::super::signature::{
        field_value, normalize_target_uri, verify_response, RequestSigner, SIGNATURE_HEADER,
    };
    use sce_rust_crypto::cose::TrustedKey;
    use sce_rust_crypto::ed25519::KeyPair;

    /// The nonce the signing tests send.
    const NONCE: &str = "AAECAwQFBgcICQoLDA0ODw";

    /// What a response to `request` answers, as the client that sent it reads it.
    fn answered_by(request: &super::super::HttpsRequest) -> Answered {
        let field = |name: &str| field_value(&request.headers, name).expect("a field it carried");
        Answered {
            method: request.method,
            target_uri: normalize_target_uri(&request.url).expect("a URL"),
            ack: field(ACK_HEADER),
            nonce: field(NONCE_HEADER),
            content_digest: field_value(&request.headers, CONTENT_DIGEST_HEADER),
            if_match: field_value(&request.headers, super::super::IF_MATCH_HEADER),
        }
    }

    /// SCE_MESH.md section 22.9: under `sign:`, every `200` answering a request with a nonce is
    /// signed for that request, a poll's and one that carries the mailbox's envelope alike, and
    /// verifies under the trust set that holds the key by its id; it does not verify as the
    /// answer to another nonce. A request without a nonce, from a client that does not verify, is
    /// answered unsigned. Red if the server signs over another target or acknowledgement than the
    /// request's, or leaves a `200` unsigned.
    #[test]
    fn a_signing_server_signs_each_200_for_the_request_it_answers() {
        use super::super::HttpsTransport;

        let key = KeyPair::from_seed(&[3u8; 32]);
        let trusted = alloc::vec![TrustedKey {
            id: "server-2026".to_string(),
            public_key: key.public_key(),
        }];
        let Serving {
            _runtime,
            server,
            address,
            port,
        } = serving_with(
            ServerSettings {
                max_hold: Duration::from_secs(5),
                signer: Some(ResponseSigner::new("server-2026", key)),
                ..ServerSettings::default()
            },
            |name: &str| name == "phone",
            |_: Vec<LinkEvent>| {},
        );
        let mut request = request_to(address, Vec::new());
        request
            .headers
            .push((NONCE_HEADER.to_string(), NONCE.to_string()));
        let poll = port.exchange(request.clone()).expect("a response");
        assert_eq!(poll.status, 200);
        let field = |name: &str| field_value(&poll.headers, name);
        assert_eq!(
            verify_response(
                &trusted,
                poll.status,
                &field,
                &poll.body,
                &answered_by(&request)
            ),
            Ok(())
        );
        let other = Answered {
            nonce: "BBECAwQFBgcICQoLDA0ODw".to_string(),
            ..answered_by(&request)
        };
        assert!(
            verify_response(&trusted, poll.status, &field, &poll.body, &other).is_err(),
            "a response answers its own request's nonce alone"
        );

        server
            .transport()
            .transmit("phone", &[0x05])
            .expect("room in the mailbox");
        let carrying = port.exchange(request.clone()).expect("a response");
        assert_eq!(carrying.body, [0x05]);
        assert_eq!(carrying.header(FIRST_HEADER), Some("1"));
        let field = |name: &str| field_value(&carrying.headers, name);
        assert_eq!(
            verify_response(
                &trusted,
                carrying.status,
                &field,
                &carrying.body,
                &answered_by(&request)
            ),
            Ok(())
        );

        let unsigned = port
            .exchange(request_to(address, Vec::new()))
            .expect("a response");
        assert_eq!(unsigned.status, 200);
        assert_eq!(unsigned.header(SIGNATURE_HEADER), None);
    }

    /// A request of `name` to the server at `address`, carrying `body`, signed by `key` as made at
    /// `created`.
    fn signed_request(
        name: &str,
        address: std::net::SocketAddr,
        body: Vec<u8>,
        key: &KeyPair,
        created: i64,
    ) -> super::super::HttpsRequest {
        signed_fresh_request(name, address, body, key, created, None)
    }

    /// [`signed_request`], signing the value of the freshness step `fresh` when it carries one
    /// (docs/adr/0117, D4).
    fn signed_fresh_request(
        name: &str,
        address: std::net::SocketAddr,
        body: Vec<u8>,
        key: &KeyPair,
        created: i64,
        fresh: Option<&str>,
    ) -> super::super::HttpsRequest {
        let url = alloc::format!("http://{address}/sce-mesh/1/{name}");
        let mut headers = alloc::vec![
            ("Content-Type".to_string(), CONTENT_TYPE.to_string()),
            (ACK_HEADER.to_string(), "0".to_string()),
            (HOLD_HEADER.to_string(), "0".to_string()),
            (NONCE_HEADER.to_string(), NONCE.to_string()),
            (CONTENT_DIGEST_HEADER.to_string(), content_digest(&body)),
        ];
        if let Some(fresh) = fresh {
            headers.push((FRESH_HEADER.to_string(), fresh.to_string()));
        }
        let signed = RequestSigner::new(key.clone())
            .sign(
                RequestMethod::Post,
                &normalize_target_uri(&url).expect("a URL"),
                &headers,
                created,
            )
            .expect("every covered field");
        headers.extend(signed);
        super::super::HttpsRequest {
            method: RequestMethod::Post,
            url,
            headers,
            body,
            timeout: Duration::from_secs(10),
        }
    }

    /// SCE_MESH.md sections 22.5 and 22.9: the `key` authenticator pins a name to the key that
    /// signed its first exchange answered `200`, in the store given and as that key's `COSE_Key`;
    /// a request signed by a second key is refused `401` and replaces nothing; and a request whose
    /// body is not the one its signature's digest covers is refused. Red if the server pins the
    /// offered key of a name already pinned, or does not hold the body to its digest.
    #[test]
    fn a_name_is_pinned_to_the_key_of_its_first_200_and_refuses_a_second() {
        use super::super::HttpsTransport;

        let pins = MemoryCredentials::new();
        let Serving {
            _runtime,
            server: _,
            address,
            port,
        } = serving_authenticated(
            Authenticator::Key(KeyPins::first_use(Arc::new(pins.clone()))),
            |_events: Vec<LinkEvent>| {},
            Duration::from_secs(5),
        );
        let first = KeyPair::from_seed(&[1u8; 32]);
        let second = KeyPair::from_seed(&[2u8; 32]);
        let send = |key: &KeyPair| {
            port.exchange(signed_request(
                "phone",
                address,
                Vec::new(),
                key,
                unix_seconds(),
            ))
            .expect("a response")
        };
        assert_eq!(send(&first).status, 200, "the first key");
        assert_eq!(
            pins.pinned("phone").expect("the pin"),
            Some(KeyPins::pin_of(&first.public_key())),
            "the name is pinned to the key in the store given"
        );
        assert_eq!(send(&first).status, 200, "the same key again");
        let refused = send(&second);
        assert_eq!(refused.status, 401, "a second key");
        assert_eq!(refused.header("WWW-Authenticate"), Some(KEY_SCHEME));
        assert_eq!(
            pins.pinned("phone").expect("the pin"),
            Some(KeyPins::pin_of(&first.public_key())),
            "a second key replaced nothing"
        );

        let mut altered =
            signed_request("phone", address, alloc::vec![0x05], &first, unix_seconds());
        altered.body = alloc::vec![0x06];
        assert_eq!(
            port.exchange(altered).expect("a response").status,
            401,
            "a body that is not the one signed"
        );
    }

    /// docs/adr/0194, A1: whom an envelope quotes is of what the sending instance signed, so an
    /// exchange whose quote names another principal than the one signed is refused `401` and nothing
    /// of it reaches the host, and the one signed does. Red if the quote is read outside what the
    /// request's digest covers.
    #[test]
    fn a_quote_altered_after_it_was_signed_is_refused() {
        use super::super::HttpsTransport;
        use crate::generated::envelope::Envelope;
        use crate::generated::pattern_kind::PatternKind;
        use crate::router::within;

        let taken = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&taken);
        let Serving {
            _runtime,
            server: _,
            address,
            port,
        } = serving_authenticated(
            Authenticator::Key(KeyPins::first_use(Arc::new(MemoryCredentials::new()))),
            move |events: Vec<LinkEvent>| {
                for event in events {
                    if let LinkEvent::Received(_, bytes) = event {
                        kept.lock().expect("nothing panics holding it").push(bytes);
                    }
                }
            },
            Duration::from_secs(5),
        );
        let quoting = |subject: &str| {
            Envelope {
                source: within("phone").expect("within its bound"),
                event_type: within("service.request.tasks").expect("within its bound"),
                pattern: PatternKind::RpcRequest,
                invoke_id: Some((&[9; 16]).into()),
                quoted_subject: Some(within(subject).expect("within its bound")),
                quoted_issuer: Some(within("https://id.example").expect("within its bound")),
                ..Envelope::new()
            }
            .encode_to_vec()
        };
        let key = KeyPair::from_seed(&[1u8; 32]);
        let signed = signed_request("phone", address, quoting("alice"), &key, unix_seconds());
        let mut altered = signed.clone();
        altered.body = quoting("carol");
        assert_eq!(
            altered.body.len(),
            signed.body.len(),
            "one name for another"
        );
        assert_eq!(port.exchange(altered).expect("a response").status, 401);
        assert!(taken.lock().expect("nothing panics holding it").is_empty());
        assert_eq!(port.exchange(signed).expect("a response").status, 200);
        assert_eq!(
            *taken.lock().expect("nothing panics holding it"),
            [quoting("alice")]
        );
    }

    /// SCE_MESH.md section 22.9: under the `key` authenticator a request whose `created` lies
    /// further from the server's clock than `max_skew` is refused, whichever way; and a server
    /// that takes only registered keys refuses a name the host pinned to none and takes one it
    /// registered. Red if `created` is not held to the server's clock.
    #[test]
    fn a_request_created_too_far_from_the_clock_is_refused() {
        use super::super::HttpsTransport;

        let pins = MemoryCredentials::new();
        let server = HttpsServer::new(
            ServerSettings {
                max_skew: Duration::from_secs(300),
                ..ServerSettings::default()
            },
            Authenticator::Key(KeyPins::registered(Arc::new(pins.clone()))),
            |name| name == "phone",
            |_: Vec<LinkEvent>| {},
        )
        .expect("a server");
        let Serving {
            _runtime,
            server: _,
            address,
            port,
        } = listening(server);
        let key = KeyPair::from_seed(&[1u8; 32]);
        let at = |created: i64| {
            port.exchange(signed_request("phone", address, Vec::new(), &key, created))
                .expect("a response")
                .status
        };
        assert_eq!(at(unix_seconds()), 401, "a key the host never registered");
        pins.pin("phone", &KeyPins::pin_of(&key.public_key()))
            .expect("the host registers the key");
        assert_eq!(at(unix_seconds()), 200, "the registered key");
        assert_eq!(at(unix_seconds() - 1_000), 401, "created too long ago");
        assert_eq!(at(unix_seconds() + 1_000), 401, "created too far ahead");
    }

    /// docs/adr/0117, D4: under the `key` authenticator and a freshness step, a request that signs
    /// no value, a value two steps old or a value of another name is refused `401` with
    /// `use_fresh`, takes nothing in, and is given the present value, signed under `sign:` for
    /// the request it answers; one that signs the value it was given, or the step before's, is
    /// taken, and its `200` gives the present value, signed. Red if `exchange` takes a request
    /// without a value, or `stale` gives none.
    #[test]
    fn a_request_signs_a_value_of_the_freshness_step_or_is_refused_and_given_it() {
        use super::super::signature::verify_refusal;
        use super::super::HttpsTransport;

        let pins = MemoryCredentials::new();
        let client = KeyPair::from_seed(&[1u8; 32]);
        pins.pin("phone", &KeyPins::pin_of(&client.public_key()))
            .expect("the host registers the key");
        let key = KeyPair::from_seed(&[3u8; 32]);
        let trusted = alloc::vec![TrustedKey {
            id: "server-2026".to_string(),
            public_key: key.public_key(),
        }];
        let taken_in = Arc::new(Mutex::new(Vec::<LinkEvent>::new()));
        let server = HttpsServer::new(
            ServerSettings {
                // An hour, so that no step ends while the test runs.
                fresh: Some(Duration::from_secs(3_600)),
                signer: Some(ResponseSigner::new("server-2026", key)),
                ..ServerSettings::default()
            },
            Authenticator::Key(KeyPins::registered(Arc::new(pins.clone()))),
            |name| name == "phone",
            {
                let taken_in = Arc::clone(&taken_in);
                move |events: Vec<LinkEvent>| taken_in.lock().expect("held").extend(events)
            },
        )
        .expect("a server");
        let freshness = server.shared.fresh.clone().expect("a freshness step");
        let Serving {
            _runtime,
            server: _,
            address,
            port,
        } = listening(server);
        let send = |fresh: Option<&str>| {
            let request = signed_fresh_request(
                "phone",
                address,
                alloc::vec![0x05],
                &client,
                unix_seconds(),
                fresh,
            );
            let response = port.exchange(request.clone()).expect("a response");
            (request, response)
        };

        let (request, refused) = send(None);
        assert_eq!(refused.status, 401, "no value");
        assert_eq!(
            refused.header("WWW-Authenticate"),
            Some("SCE-Signature error=\"use_fresh\"")
        );
        let given = refused
            .header(FRESH_HEADER)
            .expect("the present value")
            .to_string();
        let field = |name: &str| field_value(&refused.headers, name);
        assert_eq!(
            verify_refusal(
                &trusted,
                refused.status,
                &field,
                &refused.body,
                &answered_by(&request)
            ),
            Ok(())
        );
        assert!(
            taken_in.lock().expect("held").is_empty(),
            "a refused request takes nothing in"
        );

        let (request, taken) = send(Some(given.as_str()));
        assert_eq!(taken.status, 200, "the value given");
        assert!(
            taken.header(FRESH_HEADER).is_some(),
            "a `200` gives the present value"
        );
        let field = |name: &str| field_value(&taken.headers, name);
        assert_eq!(
            verify_response(&trusted, 200, &field, &taken.body, &answered_by(&request)),
            Ok(())
        );
        assert!(taken_in
            .lock()
            .expect("held")
            .contains(&LinkEvent::Received("phone".to_string(), alloc::vec![0x05])));

        let present = freshness.step_at(unix_millis());
        let before = freshness.value_of("phone", present - 1);
        assert_eq!(send(Some(before.as_str())).1.status, 200, "the step before");
        let older = freshness.value_of("phone", present - 2);
        assert_eq!(send(Some(older.as_str())).1.status, 401, "two steps old");
        let another = freshness.value_of("tablet", present);
        assert_eq!(send(Some(another.as_str())).1.status, 401, "another name's");
    }

    /// docs/adr/0117, D4: an address holds requests to the one freshness step its bindings name;
    /// bindings that name two, or one and none, cannot be one server's. Red if `Listening::on`
    /// drops `fresh_ms` or takes either of two.
    #[test]
    fn an_address_holds_requests_to_the_one_freshness_step_its_bindings_name() {
        let fresh = |name: &'static str, fresh_ms: Option<u32>| {
            let mut peer = accepted(name, "0.0.0.0:9443", HttpsAuthenticator::Key, 64);
            if let PeerLink::HttpsAccept { fresh_ms: at, .. } = &mut peer.link {
                *at = fresh_ms;
            }
            peer
        };
        let machine = |peers: [crate::peers::Peer; 2]| Machine {
            name: "cloud",
            dedup_window: 8,
            gap_timeout_ms: 50,
            peers: Box::leak(Box::new(peers)),
            open_peers: &[],
            instances: crate::peers::Instances::One,
            sessions: None,
        };
        let one = machine([fresh("phone", Some(60_000)), fresh("tablet", Some(60_000))]);
        assert_eq!(
            Listening::on(&one, "0.0.0.0:9443").map(|l| l.settings.fresh),
            Some(Some(Duration::from_secs(60)))
        );
        let two = machine([fresh("phone", Some(60_000)), fresh("tablet", Some(30_000))]);
        assert!(Listening::on(&two, "0.0.0.0:9443").is_none(), "two steps");
        let some = machine([fresh("phone", Some(60_000)), fresh("tablet", None)]);
        assert!(
            Listening::on(&some, "0.0.0.0:9443").is_none(),
            "a step and none"
        );
    }

    /// An exchange of `phone` with the server at `address` acknowledging `ack` in `epoch` (none
    /// when `None`), asking for a hold of `hold_ms`, with the bearer token `t`.
    fn request_acknowledging(
        address: std::net::SocketAddr,
        ack: u64,
        epoch: Option<&str>,
        hold_ms: u64,
    ) -> super::super::HttpsRequest {
        let mut request = request_to(address, Vec::new());
        request
            .headers
            .retain(|(name, _)| name != ACK_HEADER && name != HOLD_HEADER);
        request
            .headers
            .push((ACK_HEADER.to_string(), ack.to_string()));
        request
            .headers
            .push((HOLD_HEADER.to_string(), hold_ms.to_string()));
        if let Some(epoch) = epoch {
            request
                .headers
                .push((EPOCH_HEADER.to_string(), epoch.to_string()));
        }
        request.timeout = Duration::from_secs(10).saturating_add(Duration::from_millis(hold_ms));
        request
    }

    /// The outboxes of `phone`, a client whose binding is durable, kept in `store`.
    fn phone_outboxes(store: &sce_rust_session_store::MemoryStore) -> Arc<Outboxes> {
        Arc::new(Outboxes::new(
            Arc::new(crate::commit::Committer::new(
                Arc::new(store.clone()),
                Duration::ZERO,
            )),
            [(
                "phone".to_string(),
                crate::outbox::OutboxBinding {
                    window: 8,
                    retain_ms: 2_592_000_000,
                },
            )]
            .into_iter()
            .collect(),
        ))
    }

    /// docs/adr/0109, D10: a durable client is answered from its outbox in the store, numbered
    /// in the outbox's incarnation; its acknowledgement deletes what it covers in the store; a
    /// server started again on the same store answers in the same incarnation and numbers on;
    /// and the transport refuses an envelope for it, which only a checkpoint's write appends.
    /// Red if the exchange answers a durable client from the in-memory mailbox, or acknowledges
    /// only there.
    #[test]
    fn a_durable_client_is_answered_from_its_outbox_and_acknowledges_in_the_store() {
        use super::super::HttpsTransport;
        use sce_rust_session_store::{Append, MemoryStore, SessionStore};

        let store = MemoryStore::new();
        // Two CBOR items, the envelopes a pool's writes appended.
        let appended = store
            .append(
                &[
                    Append {
                        client: "phone",
                        incarnation: EPOCH,
                        sender: Some("k"),
                        under: None,
                        envelope: &[0x01],
                        addressed: Addressee::Incarnation,
                        blobs: &[],
                    },
                    Append {
                        client: "phone",
                        incarnation: EPOCH,
                        sender: Some("k"),
                        under: None,
                        envelope: &[0x02],
                        addressed: Addressee::Incarnation,
                        blobs: &[],
                    },
                ],
                1_000,
            )
            .expect("two appends");
        assert_eq!(appended.len(), 2);

        let before = serving(|_: Vec<LinkEvent>| {}, Duration::from_secs(5));
        before.server.keep_outboxes(phone_outboxes(&store));
        assert!(
            before
                .server
                .transport()
                .transmit("phone", &[0x03])
                .is_err(),
            "the transport takes nothing for a durable client"
        );
        let first = before
            .port
            .exchange(request_acknowledging(before.address, 0, None, 0))
            .expect("a response");
        assert_eq!(first.status, 200);
        assert_eq!(first.header(EPOCH_HEADER), Some(EPOCH));
        assert_eq!(first.header(FIRST_HEADER), Some("1"));
        assert_eq!(first.body, alloc::vec![0x01, 0x02]);

        let acked = before
            .port
            .exchange(request_acknowledging(before.address, 1, Some(EPOCH), 0))
            .expect("a response");
        assert_eq!(acked.status, 200);
        assert_eq!(acked.header(FIRST_HEADER), Some("2"));
        assert_eq!(acked.body, alloc::vec![0x02]);
        let held = store
            .outbox("phone")
            .expect("the outbox read")
            .expect("the outbox");
        assert_eq!(
            held.entries
                .iter()
                .map(|entry| entry.number)
                .collect::<Vec<_>>(),
            alloc::vec![2],
            "the acknowledgement deleted entry 1 in the store"
        );
        drop(before);

        let again = serving(|_: Vec<LinkEvent>| {}, Duration::from_secs(5));
        again.server.keep_outboxes(phone_outboxes(&store));
        let restarted = again
            .port
            .exchange(request_acknowledging(again.address, 1, Some(EPOCH), 0))
            .expect("a response");
        assert_eq!(
            restarted.header(EPOCH_HEADER),
            Some(EPOCH),
            "the incarnation outlives the server"
        );
        assert_eq!(restarted.header(FIRST_HEADER), Some("2"));
        assert_eq!(restarted.body, alloc::vec![0x02]);
    }

    /// docs/adr/0109, D10, and SCE_MESH.md section 22.3: a durable client takes all its outbox was
    /// appended, whatever order the process is told of the appends in. Two writes were made durable,
    /// as entries 1 and 2, the process is told of the second, and an exchange is answered then. Of
    /// the first it is told after that exchange, or never: another process made that write. Each
    /// step begins once the one before it ended, so the order is this test's, and no clock's.
    /// Red if that exchange is answered from entry 2 on: the client acknowledges the number it was
    /// handed, the store deletes entry 1 with entry 2, and the client never takes it.
    #[test]
    fn a_durable_client_takes_all_its_outbox_holds_in_whatever_order_it_is_told() {
        use super::super::client_mailbox::Mailbox;
        use super::super::HttpsTransport;
        use sce_rust_session_store::{Append, MemoryStore, SessionStore};

        let mut handed = Vec::new();
        for first_is_told in [true, false] {
            let store = MemoryStore::new();
            let outboxes = phone_outboxes(&store);
            let Serving {
                _runtime,
                server,
                address,
                port,
            } = serving(|_: Vec<LinkEvent>| {}, Duration::from_secs(5));
            server.keep_outboxes(Arc::clone(&outboxes));

            // The phone, which counts as the core of its binding does.
            let mut mailbox = Mailbox::new(false);
            let mut taken: Vec<u8> = Vec::new();
            let mut poll = || {
                let sent = mailbox.acknowledging();
                let counted = sent.epoch.map(|epoch| alloc::format!("{epoch:032x}"));
                let answered = port
                    .exchange(request_acknowledging(
                        address,
                        sent.ack,
                        counted.as_deref(),
                        0,
                    ))
                    .expect("a response");
                assert_eq!(answered.status, 200);
                let epoch = answered.header(EPOCH_HEADER).expect("an incarnation");
                let epoch = u128::from_str_radix(epoch, 16).expect("sixteen bytes");
                let numbering = mailbox.enter(&sent, epoch);
                if let Some(first) = answered.header(FIRST_HEADER) {
                    let first = first.parse().expect("a number");
                    // Every envelope of this test is one byte.
                    let count = answered.body.len();
                    let passed = mailbox
                        .take(&sent, numbering, first, count as u64)
                        .expect("a mailbox's numbers");
                    taken.extend_from_slice(&answered.body[passed as usize..]);
                }
            };
            let append = |envelope: u8| {
                let appends = [Append {
                    client: "phone",
                    incarnation: EPOCH,
                    sender: Some("k"),
                    under: None,
                    envelope: &[envelope],
                    addressed: Addressee::Incarnation,
                    blobs: &[],
                }];
                store.append(&appends, 1_000).expect("an append")
            };

            // The process holds the outbox, empty, from the phone's first exchange on.
            poll();
            let first = append(0x01);
            let second = append(0x02);
            outboxes.committed(&second, [("phone", [0x02].as_slice())], 1_000, false);
            poll();
            if first_is_told {
                outboxes.committed(&first, [("phone", [0x01].as_slice())], 1_000, false);
            }
            poll();
            poll();
            handed.push(taken);
        }
        assert_eq!(
            handed,
            [alloc::vec![0x01, 0x02], alloc::vec![0x01, 0x02]],
            "what the phone took: told of the first write late, and never told of it"
        );
    }

    /// docs/adr/0109, D10: a stop answers a held exchange at once with what its mailbox holds,
    /// and takes no exchange in after it. Red if the hold waits out its bound, or a new exchange
    /// is answered `200`.
    #[test]
    fn a_stop_answers_a_held_exchange_at_once_and_takes_nothing_in_after_it() {
        use super::super::HttpsTransport;

        let Serving {
            _runtime,
            server,
            address,
            port,
        } = serving(|_: Vec<LinkEvent>| {}, Duration::from_secs(20));
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn({
            let port = Arc::clone(&port);
            move || {
                let started = Instant::now();
                let answered = port.exchange(request_acknowledging(address, 0, None, 20_000));
                let _ = tx.send((answered, started.elapsed()));
            }
        });
        assert!(
            rx.recv_timeout(Duration::from_millis(300)).is_err(),
            "the exchange is held"
        );
        let ended = _runtime.block_on(server.stop(Duration::from_secs(5)));
        assert!(ended, "every exchange in flight ended");
        let (answered, took) = rx
            .recv_timeout(Duration::from_secs(5))
            .expect("the held exchange was answered");
        assert_eq!(answered.expect("a response").status, 200);
        assert!(
            took < Duration::from_secs(10),
            "answered at the stop, took {took:?}"
        );
        let after = port.exchange(request_acknowledging(address, 0, None, 0));
        assert!(
            !matches!(&after, Ok(response) if response.status == 200),
            "an exchange after the stop was taken in: {after:?}"
        );
    }

    /// A server of `phone` with `settings` on a loopback port, admitting the bearer token `t`,
    /// with `host` behind it, reporting to a recording adapter it answers with (docs/adr/0109,
    /// D16).
    fn serving_recorded(
        settings: ServerSettings,
        host: impl ServerHost,
    ) -> (Serving, Arc<sce_rust_metrics::recording::Recording>) {
        let recording = Arc::new(sce_rust_metrics::recording::Recording::new());
        let server = HttpsServer::observed(
            settings,
            Authenticator::Bearer(Arc::new(|name: &str, token: &str| {
                name == "phone" && token == "t"
            })),
            |name: &str| name == "phone",
            host,
            Arc::clone(&recording) as Arc<dyn Metrics>,
        )
        .expect("a server");
        (listening(server), recording)
    }

    /// Wait, at most five seconds, until `holds`; whether it did.
    fn within_five_seconds(holds: impl Fn() -> bool) -> bool {
        let until = Instant::now() + Duration::from_secs(5);
        while !holds() {
            if Instant::now() >= until {
                return false;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        true
    }

    /// docs/adr/0109, D16: every exchange is counted by the status it was answered, a `401` by
    /// the authenticator that refused it, and an exchange whose envelopes the host could not make
    /// durable as a shed of durability; a refusal that sheds nothing (`404`, `401`) moves no shed.
    /// Red if the server counts an exchange before it knows the answer, or counts a `401` or a
    /// `404` as a shed.
    #[test]
    fn the_server_reports_each_exchange_by_status_and_each_401_by_its_authenticator() {
        use super::super::HttpsTransport;
        use sce_rust_metrics::SERVER_SHEDS;

        let (
            Serving {
                _runtime,
                address,
                port,
                ..
            },
            recording,
        ) = serving_recorded(
            ServerSettings::default(),
            Unwritten {
                received: Arc::new(AtomicUsize::new(0)),
            },
        );
        let status = |request: super::super::HttpsRequest| {
            port.exchange(request).expect("a response").status
        };
        assert_eq!(status(request_to(address, Vec::new())), 200, "a poll");
        assert_eq!(status(request_as("tablet", address, Vec::new())), 404);
        assert_eq!(
            status(request_authorized(
                "phone",
                address,
                Vec::new(),
                "Bearer guess"
            )),
            401
        );
        assert_eq!(
            status(request_to(address, alloc::vec![0x01])),
            503,
            "an envelope the host could not make durable"
        );

        let exchanges = |status| recording.counted(Counter::ServerExchanges { status });
        assert_eq!(exchanges(ResponseStatus::Ok), 1);
        assert_eq!(exchanges(ResponseStatus::NotFound), 1);
        assert_eq!(exchanges(ResponseStatus::Unauthorized), 1);
        assert_eq!(exchanges(ResponseStatus::ServiceUnavailable), 1);
        assert_eq!(
            recording.counted(Counter::AuthenticationFailures {
                authenticator: AuthenticatorKind::Bearer
            }),
            1
        );
        assert_eq!(
            recording.counted(Counter::ServerSheds {
                reason: ServerShed::Durability
            }),
            1
        );
        assert_eq!(recording.counted_in(&SERVER_SHEDS), 1);
    }

    /// docs/adr/0109, D16: an exchange past the address's rate is a shed of rate, one past
    /// `max_exchanges` a shed of concurrency, one whose name would pass `max_clients` a shed of
    /// that bound. Red if `Shared::shed` is handed another reason than the refusal it answers.
    #[test]
    fn the_server_reports_each_shed_by_the_limit_that_refused_it() {
        use super::super::HttpsTransport;

        let cases = [
            (
                ServerSettings {
                    rates: EdgeRates {
                        address: Some(EdgeRate {
                            interval_ms: 60_000,
                            burst: 1,
                        }),
                        ..EdgeRates::NONE
                    },
                    ..ServerSettings::default()
                },
                ServerShed::Rate,
                429,
            ),
            (
                ServerSettings {
                    max_exchanges: 0,
                    ..ServerSettings::default()
                },
                ServerShed::Concurrency,
                503,
            ),
            (
                ServerSettings {
                    max_clients: 0,
                    ..ServerSettings::default()
                },
                ServerShed::MaxClients,
                503,
            ),
        ];
        for (settings, reason, refused) in cases {
            let (
                Serving {
                    _runtime,
                    address,
                    port,
                    ..
                },
                recording,
            ) = serving_recorded(settings, |_: Vec<LinkEvent>| {});
            let mut statuses = Vec::new();
            for _ in 0..2 {
                statuses.push(
                    port.exchange(request_to(address, Vec::new()))
                        .expect("a response")
                        .status,
                );
            }
            assert_eq!(statuses.last(), Some(&refused), "{reason:?}: {statuses:?}");
            let shed = statuses.iter().filter(|status| **status == refused).count() as u64;
            assert_eq!(
                recording.counted(Counter::ServerSheds { reason }),
                shed,
                "{reason:?}"
            );
            assert_eq!(
                recording.counted_in(&sce_rust_metrics::SERVER_SHEDS),
                shed,
                "{reason:?}: no other reason"
            );
        }
    }

    /// docs/adr/0109, D16: a connection past `max_connections_per_address` is closed at accept
    /// and counted as a shed of that bound. Red if the front refuses without the bound it met.
    #[test]
    fn a_connection_closed_at_accept_is_reported_as_a_shed_of_its_bound() {
        let (
            Serving {
                _runtime, address, ..
            },
            recording,
        ) = serving_recorded(
            ServerSettings {
                max_connections_per_address: 1,
                ..ServerSettings::default()
            },
            |_: Vec<LinkEvent>| {},
        );
        let _first = std::net::TcpStream::connect(address).expect("a connection");
        let second = raw_exchange(address, b"", Duration::from_secs(5));
        assert!(second.is_empty());
        let shed = Counter::ServerSheds {
            reason: ServerShed::MaxConnectionsPerAddress,
        };
        assert!(
            within_five_seconds(|| recording.counted(shed) == 1),
            "{:?}",
            recording.calls()
        );
        assert_eq!(
            recording.counted(Counter::ServerSheds {
                reason: ServerShed::MaxConnections
            }),
            0
        );
    }

    /// docs/adr/0109, D16: an exchange held while its client's mailbox is empty counts held
    /// until the stop answers it; after the stop the server neither accepts nor stops, and an
    /// exchange on a connection it accepted before is shed as the server stopping. Red if the
    /// held count is not given back when a hold ends, or a stopping server's refusal is counted
    /// under another reason.
    #[test]
    fn the_server_reports_its_held_exchanges_and_a_shed_while_stopping() {
        use super::super::HttpsTransport;
        use std::io::{Read, Write};

        let (
            Serving {
                _runtime,
                server,
                address,
                port,
            },
            recording,
        ) = serving_recorded(
            ServerSettings {
                max_hold: Duration::from_secs(20),
                ..ServerSettings::default()
            },
            |_: Vec<LinkEvent>| {},
        );
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn({
            let port = Arc::clone(&port);
            move || {
                let _ = tx.send(port.exchange(request_acknowledging(address, 0, None, 20_000)));
            }
        });
        assert!(
            within_five_seconds(|| recording.level(Gauge::HeldExchanges) == 1),
            "the poll is held"
        );
        // A connection the server accepted before its stop, served after it.
        let mut open = std::net::TcpStream::connect(address).expect("a connection");
        assert!(within_five_seconds(|| {
            server.shared.front.connections() >= 2
        }));

        assert!(_runtime.block_on(server.stop(Duration::from_secs(5))));
        let answered = rx
            .recv_timeout(Duration::from_secs(5))
            .expect("the held exchange was answered")
            .expect("a response");
        assert_eq!(answered.status, 200);
        assert_eq!(recording.level(Gauge::HeldExchanges), 0);
        assert_eq!(recording.peak(Gauge::HeldExchanges), 1);
        let stopped = server.health();
        assert!(stopped.stopped(), "{stopped:?}");

        open.write_all(
            b"POST /sce-mesh/1/phone HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer t\r\n\
              Content-Length: 0\r\n\r\n",
        )
        .expect("written");
        open.set_read_timeout(Some(Duration::from_secs(5)))
            .expect("a read timeout");
        let mut head = [0u8; 12];
        open.read_exact(&mut head).expect("a response head");
        assert_eq!(&head, b"HTTP/1.1 503");
        assert!(within_five_seconds(|| {
            recording.counted(Counter::ServerSheds {
                reason: ServerShed::Stopping,
            }) == 1
        }));
    }

    /// A host whose `deliver` waits until the test opens it.
    #[derive(Clone, Default)]
    struct Gate(Arc<(Mutex<bool>, std::sync::Condvar)>);

    impl Gate {
        fn set(&self, open: bool) {
            let (state, signal) = &*self.0;
            *state.lock().expect(HELD) = open;
            signal.notify_all();
        }
    }

    impl ServerHost for Gate {
        fn deliver(&self, _: Vec<LinkEvent>) -> Durability {
            let (state, signal) = &*self.0;
            let until = Instant::now() + Duration::from_secs(5);
            let mut open = state.lock().expect(HELD);
            while !*open && Instant::now() < until {
                open = signal
                    .wait_timeout(open, Duration::from_millis(10))
                    .expect(HELD)
                    .0;
            }
            Durability::Now
        }
    }

    /// docs/adr/0109, D16: a server accepts until its stop, is stopping while an exchange it took
    /// in is still in flight, and stopped once that exchange ended. Red if `HttpsServer::health`
    /// reads its state from the stop's flag alone.
    #[test]
    fn the_server_says_it_is_stopping_while_an_exchange_is_in_flight() {
        use super::super::HttpsTransport;

        let gate = Gate::default();
        gate.set(true);
        let (
            Serving {
                _runtime,
                server,
                address,
                port,
            },
            _recording,
        ) = serving_recorded(ServerSettings::default(), gate.clone());
        assert_eq!(
            port.exchange(request_to(address, Vec::new()))
                .expect("a response")
                .status,
            200,
            "the poll that makes the client ready"
        );
        assert!(server.health().ready());

        gate.set(false);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn({
            let port = Arc::clone(&port);
            move || {
                let _ = tx.send(port.exchange(request_to(address, alloc::vec![0x01])));
            }
        });
        assert!(within_five_seconds(|| server.shared.front.in_flight() == 1));
        assert!(
            !_runtime.block_on(server.stop(Duration::from_millis(100))),
            "the exchange in flight did not end"
        );
        let stopping = server.health();
        assert!(stopping.stopping && !stopping.accepting, "{stopping:?}");

        gate.set(true);
        rx.recv_timeout(Duration::from_secs(5))
            .expect("the exchange in flight ended")
            .expect("a response");
        assert!(within_five_seconds(|| server.health().stopped()));
    }

    /// docs/adr/0109, D16: a server whose pin store cannot be read is not ready, and one whose
    /// authenticator reads no store of the server's reaches every store it reads. Red if
    /// `HttpsServer::health` does not ask the pin store.
    #[test]
    fn a_server_whose_pin_store_cannot_be_read_is_not_ready() {
        for reads_fail in [true, false] {
            let server = HttpsServer::new(
                ServerSettings::default(),
                Authenticator::Install(Arc::new(FailingPins { reads_fail })),
                |name: &str| name == "phone",
                |_: Vec<LinkEvent>| {},
            )
            .expect("a server");
            let health = server.health();
            assert_eq!(
                health.store_reachable, !reads_fail,
                "reads fail: {reads_fail}"
            );
            assert_eq!(health.ready(), !reads_fail);
            assert!(health.accepting && !health.stopping);
        }
        let server = HttpsServer::new(
            ServerSettings::default(),
            Authenticator::Bearer(Arc::new(|_: &str, _: &str| false)),
            |_: &str| true,
            |_: Vec<LinkEvent>| {},
        )
        .expect("a server");
        assert!(server.health().ready());
    }

    /// The open machine `phone` a server of these tests binds the instances of (docs/adr/0113):
    /// one member at a time, a minute after its last exchange.
    const OPEN: Machine = Machine {
        name: "cloud",
        dedup_window: 8,
        gap_timeout_ms: 50,
        peers: &[],
        open_peers: &[crate::peers::OpenPeer {
            peer: crate::peers::Peer {
                name: "phone",
                config: crate::router::PeerConfig {
                    transport: "https",
                    buffer: None,
                    retry: None,
                    stamp_sequence: false,
                    delivery: crate::inbound::Delivery {
                        dedup: true,
                        ordered: false,
                    },
                    responders: crate::router::Responders::Instance,
                    deadline_ms: None,
                    reply_events: &[],
                    causal: None,
                },
                link: PeerLink::HttpsAccept {
                    listen: "127.0.0.1:0",
                    authenticator: HttpsAuthenticator::Bearer,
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
                    receipt: crate::peers::Receipt::Transport,
                    retain_ms: 60_000,
                    blobs: None,
                },
            },
            members: Members {
                lease_ms: 60_000,
                provisional_ms: 60_000,
                max_instances: 1,
                max_subscriptions: 0,
                person: None,
            },
        }],
        instances: crate::peers::Instances::One,
        sessions: None,
    };

    /// A host of instances: it records each judgement it is handed with how many envelopes came
    /// with it, and answers as it is told to.
    #[derive(Clone)]
    struct OfInstances {
        judged: Arc<Mutex<Vec<(Judgement, usize)>>>,
        answer: Arc<Mutex<Durability>>,
    }

    impl ServerHost for OfInstances {
        fn deliver(&self, _: Vec<LinkEvent>) -> Durability {
            Durability::Now
        }

        fn deliver_member(
            &self,
            member: &str,
            events: Vec<LinkEvent>,
            judged: Judgement,
        ) -> Durability {
            assert!(member.starts_with("phone/"), "{member}");
            let carried = events
                .iter()
                .filter(|event| matches!(event, LinkEvent::Received(..)))
                .count();
            self.judged.lock().expect("held").push((judged, carried));
            *self.answer.lock().expect("held")
        }
    }

    /// An exchange of `name`, an instance of `phone`, carrying `body` and the nonce `nonce`,
    /// under the incarnation `under` with the mark 1 when it names one: a join when it does not.
    fn instance_request(
        name: &str,
        address: std::net::SocketAddr,
        body: Vec<u8>,
        nonce: &str,
        under: Option<u64>,
    ) -> super::super::HttpsRequest {
        let mut request = request_as(name, address, body);
        request
            .headers
            .push((NONCE_HEADER.to_string(), nonce.to_string()));
        if let Some(incarnation) = under {
            request
                .headers
                .push((IF_MATCH_HEADER.to_string(), entity_tag(incarnation)));
            request
                .headers
                .push((super::super::MARK_HEADER.to_string(), "1".to_string()));
        }
        request
    }

    /// docs/adr/0113, D4 and D6, and docs/formal/OpenInstances.tla: a server binds an instance no
    /// list names. A join is offered an incarnation, again for a join repeated with its nonce; the
    /// exchange that names it confirms it and reaches the host with its judgement; an exchange
    /// under an incarnation that ended is fenced `412`, signed over the incarnation it names, and
    /// so is one whose session found it fenced; an instance past `max_instances` is shed `503`.
    /// Red if the server takes in an exchange of an incarnation the store does not hold.
    #[test]
    fn an_instance_joins_is_confirmed_and_an_ended_incarnation_is_fenced() {
        use super::super::signature::{field_value, normalize_target_uri, verify_response};
        use super::super::HttpsTransport;

        let key = sce_rust_crypto::ed25519::KeyPair::from_seed(&[3u8; 32]);
        let trusted = alloc::vec![sce_rust_crypto::cose::TrustedKey {
            id: "server-2026".to_string(),
            public_key: key.public_key(),
        }];
        let host = OfInstances {
            judged: Arc::new(Mutex::new(Vec::new())),
            answer: Arc::new(Mutex::new(Durability::Now)),
        };
        let accepted = Listening {
            settings: ServerSettings::default(),
            authenticator: HttpsAuthenticator::Bearer,
            sign: None,
            peers: Vec::new(),
            open: OPEN
                .open_peers
                .iter()
                .map(|open| (open.peer.name, open.members))
                .collect(),
        };
        assert!(accepted.admits("phone/a1"));
        assert!(!accepted.admits("phone"), "the machine's name binds no one");
        assert!(!accepted.admits("tablet/a1"));
        let server = HttpsServer::new(
            ServerSettings {
                signer: Some(ResponseSigner::new("server-2026", key)),
                ..ServerSettings::default()
            },
            Authenticator::Bearer(Arc::new(|_: &str, token: &str| token == "t")),
            move |name| accepted.admits(name),
            host.clone(),
        )
        .expect("a server");
        let store = Arc::new(sce_rust_session_store::MemoryStore::new());
        server.keep_members(store, &OPEN);
        let Serving {
            _runtime,
            address,
            port,
            ..
        } = listening(server);
        let verified = |request: &super::super::HttpsRequest,
                        response: &super::super::HttpsResponse| {
            let field = |name: &str| response.header(name).map(str::to_string);
            let sent = |name: &str| field_value(&request.headers, name);
            let answered = Answered {
                method: request.method,
                target_uri: normalize_target_uri(&request.url).expect("a URL"),
                ack: sent(ACK_HEADER).expect("an acknowledgement"),
                nonce: sent(NONCE_HEADER).expect("a nonce"),
                content_digest: sent(CONTENT_DIGEST_HEADER),
                if_match: sent(IF_MATCH_HEADER),
            };
            verify_response(&trusted, response.status, &field, &response.body, &answered)
        };
        let offer_of = |response: &super::super::HttpsResponse| {
            response
                .header(ETAG_HEADER)
                .and_then(incarnation_of)
                .expect("an offer")
        };

        let join = instance_request("phone/a1", address, Vec::new(), "n1", None);
        let offered = port.exchange(join.clone()).expect("a response");
        assert_eq!(offered.status, 200);
        assert_eq!(verified(&join, &offered), Ok(()), "the offer is signed");
        let first = offer_of(&offered);
        let again = port.exchange(join).expect("a response");
        assert_eq!(
            offer_of(&again),
            first,
            "a join repeated is offered the same"
        );
        assert!(
            host.judged.lock().expect("held").is_empty(),
            "a join takes nothing in"
        );

        let confirming =
            instance_request("phone/a1", address, alloc::vec![0x05], "n2", Some(first));
        let confirmed = port.exchange(confirming.clone()).expect("a response");
        assert_eq!(confirmed.status, 200);
        assert_eq!(verified(&confirming, &confirmed), Ok(()));
        {
            let judged = host.judged.lock().expect("held");
            let (judgement, carried) = judged.last().cloned().expect("handed to the host");
            assert_eq!(carried, 1);
            assert!(judgement.confirmed);
            assert_eq!(judgement.incarnation, first);
            assert_eq!(judgement.standing.incarnation, first);
        }

        let rejoin = instance_request("phone/a1", address, Vec::new(), "n3", None);
        let second = offer_of(&port.exchange(rejoin).expect("a response"));
        assert_ne!(second, first);
        let under_second = instance_request("phone/a1", address, Vec::new(), "n4", Some(second));
        assert_eq!(port.exchange(under_second).expect("a response").status, 200);
        let handed = host.judged.lock().expect("held").len();
        let stale = instance_request("phone/a1", address, alloc::vec![0x06], "n5", Some(first));
        let fence = port.exchange(stale.clone()).expect("a response");
        assert_eq!(fence.status, 412);
        assert_eq!(verified(&stale, &fence), Ok(()), "the fence is signed");
        assert_eq!(
            host.judged.lock().expect("held").len(),
            handed,
            "nothing of a fenced exchange reaches the host"
        );

        *host.answer.lock().expect("held") = Durability::Fenced {
            current: second + 1,
        };
        let found = instance_request("phone/a1", address, alloc::vec![0x07], "n6", Some(second));
        assert_eq!(port.exchange(found).expect("a response").status, 412);
        *host.answer.lock().expect("held") = Durability::Now;

        let other = instance_request("phone/b2", address, Vec::new(), "n1", None);
        let other_offer = offer_of(&port.exchange(other).expect("a response"));
        let past = instance_request("phone/b2", address, Vec::new(), "n2", Some(other_offer));
        assert_eq!(
            port.exchange(past.clone()).expect("a response").status,
            503,
            "no member is taken past max_instances, and none is put out"
        );

        let leaves = |incarnation| super::super::HttpsRequest {
            method: RequestMethod::Delete,
            ..instance_request("phone/a1", address, Vec::new(), "n7", Some(incarnation))
        };
        for (incarnation, status) in [(first, 412), (second, 200), (second, 412)] {
            let leave = leaves(incarnation);
            let answered = port.exchange(leave.clone()).expect("a response");
            assert_eq!(answered.status, status, "the leave of {incarnation}");
            assert_eq!(verified(&leave, &answered), Ok(()), "its answer is signed");
        }
        assert_eq!(
            port.exchange(past).expect("a response").status,
            200,
            "whoever leaves gives their place up"
        );
    }

    use super::super::principal::{
        Awaited, Challenge, Offering, PersonProof, ProofError, Unjudged,
    };
    use super::super::principal_conformance::TestProof;

    /// The key the identity provider a server's [`TestProof`] trusts signs its proofs under, and
    /// the issuer it names.
    const PROOF_KEY: [u8; 32] = [7; 32];
    const ISSUER: &str = "https://id.example";

    /// A server of the open machine `phone` under the `key` authenticator that keeps the people
    /// behind its instances (docs/adr/0116, D2), judging their proofs by a port of the test's, with
    /// a host of instances behind it, reporting to a recording adapter; and the key the instance
    /// `phone/a1` signs its exchanges with.
    struct Proving {
        serving: Serving,
        store: Arc<sce_rust_session_store::MemoryStore>,
        host: OfInstances,
        recording: Arc<sce_rust_metrics::recording::Recording>,
        key: KeyPair,
    }

    impl Proving {
        /// The server, judging proofs by `port` under a `login_ms` of 30 s and a
        /// `person_ttl_ms` of 5 s.
        fn new(port: Arc<dyn IdentityProof>) -> Self {
            Self::over(
                Arc::new(sce_rust_session_store::MemoryStore::new()),
                port,
                PersonProof::Accepted,
            )
        }

        /// The server over `store`, whose instances may act for nobody or not, as `proof` says.
        fn over(
            store: Arc<sce_rust_session_store::MemoryStore>,
            port: Arc<dyn IdentityProof>,
            proof: PersonProof,
        ) -> Self {
            Self::set(ServerSettings::default(), store, port, proof)
        }

        /// [`Self::over`], the server held to `settings`.
        fn set(
            settings: ServerSettings,
            store: Arc<sce_rust_session_store::MemoryStore>,
            port: Arc<dyn IdentityProof>,
            proof: PersonProof,
        ) -> Self {
            let host = OfInstances {
                judged: Arc::new(Mutex::new(Vec::new())),
                answer: Arc::new(Mutex::new(Durability::Now)),
            };
            let recording = Arc::new(sce_rust_metrics::recording::Recording::new());
            let server = HttpsServer::observed(
                settings,
                Authenticator::Key(KeyPins::first_use(Arc::new(MemoryCredentials::new()))),
                |name: &str| instance_of(name).is_some_and(|(machine, _)| machine == "phone"),
                host.clone(),
                Arc::clone(&recording) as Arc<dyn Metrics>,
            )
            .expect("a server");
            server.keep_members(Arc::clone(&store) as Arc<dyn MembershipStore>, &OPEN);
            server.keep_principals(
                port,
                [(
                    "phone".to_string(),
                    Login {
                        login_ms: 30_000,
                        person_ttl_ms: 5_000,
                        proof,
                    },
                )],
                AddressKey::keep(&*store, &mut sce_rust_crypto::random::SystemRandom)
                    .expect("the store keeps a secret")
                    .0,
            );
            Proving {
                serving: listening(server),
                store,
                host,
                recording,
                key: KeyPair::from_seed(&[1u8; 32]),
            }
        }

        /// An exchange of `phone/a1` that carries `body` and the fields `extra`, signed by its
        /// key.
        fn send(&self, body: Vec<u8>, extra: &[(&str, String)]) -> super::super::HttpsResponse {
            self.ask(RequestMethod::Post, body, extra)
        }

        /// [`Self::send`], a request of `method`.
        fn ask(
            &self,
            method: RequestMethod,
            body: Vec<u8>,
            extra: &[(&str, String)],
        ) -> super::super::HttpsResponse {
            use super::super::HttpsTransport;

            let url = alloc::format!("http://{}/sce-mesh/1/phone/a1", self.serving.address);
            let mut headers = alloc::vec![
                ("Content-Type".to_string(), CONTENT_TYPE.to_string()),
                (ACK_HEADER.to_string(), "0".to_string()),
                (HOLD_HEADER.to_string(), "0".to_string()),
                (NONCE_HEADER.to_string(), NONCE.to_string()),
                (CONTENT_DIGEST_HEADER.to_string(), content_digest(&body)),
            ];
            headers.extend(
                extra
                    .iter()
                    .map(|(name, value)| (name.to_string(), value.clone())),
            );
            let signed = RequestSigner::new(self.key.clone())
                .sign(
                    method,
                    &normalize_target_uri(&url).expect("a URL"),
                    &headers,
                    unix_seconds(),
                )
                .expect("every covered field");
            headers.extend(signed);
            self.serving
                .port
                .exchange(super::super::HttpsRequest {
                    method,
                    url,
                    headers,
                    body,
                    timeout: Duration::from_secs(10),
                })
                .expect("a response")
        }

        /// How many proofs came to `outcome`.
        fn proofs(&self, outcome: PersonProofOutcome) -> u64 {
            self.recording.counted(Counter::PersonProofs { outcome })
        }

        /// A join of `phone/a1` that says a proof follows: the incarnation it is offered.
        fn join(&self) -> u64 {
            self.join_saying(JOINING_PROOF)
        }

        /// A join of `phone/a1` that says `joining`: the incarnation it is offered.
        fn join_saying(&self, joining: &str) -> u64 {
            use super::super::JOINING_HEADER;

            let offered = self.send(Vec::new(), &[(JOINING_HEADER, joining.to_string())]);
            assert_eq!(offered.status, 200, "a join is offered");
            offered
                .header(ETAG_HEADER)
                .and_then(incarnation_of)
                .expect("an offer")
        }

        /// A proof of `subject` the trusted identity provider makes now for the offer of
        /// `incarnation` to `phone/a1` and its key.
        fn proof(&self, subject: &str, incarnation: u64) -> Vec<u8> {
            self.proof_made_at(unix_millis(), subject, incarnation)
        }

        /// As [`Self::proof`], of an authentication made at `made_ms`.
        fn proof_made_at(&self, made_ms: u64, subject: &str, incarnation: u64) -> Vec<u8> {
            let key = RequestSigner::new(self.key.clone()).key_id().to_string();
            TestProof::make(
                &PROOF_KEY,
                ISSUER,
                OPEN.name,
                subject,
                &Challenge::of(&Offering {
                    server: OPEN.name,
                    machine: "phone",
                    instance: "a1",
                    key: &key,
                    incarnation,
                }),
                made_ms,
            )
        }
    }

    /// docs/adr/0117, point 9 of the amendment of 2026-12-27, at the server's edge: an offer whose
    /// join announced a new authentication refuses a good proof from before it by a name of its
    /// own, counted apart, and stands for one made since; a join that says something else is no
    /// join. Red if whoever signed out is let in by what their provider still knew, or if the page
    /// is not told that the provider asked nobody.
    #[test]
    fn a_proof_from_before_an_offer_that_asks_a_new_one_is_told_as_not_fresh() {
        let proving = Proving::new(Arc::new(TestProof::new(
            PROOF_KEY, ISSUER, OPEN.name, 60_000,
        )));
        let before = unix_millis() - 5_000;
        let offer = proving.join_saying(JOINING_FRESH_PROOF);
        let under = under_offer(offer);
        let refused = proving.send(proving.proof_made_at(before, "alice", offer), &under);
        assert_eq!(refused.status, 401);
        assert_eq!(
            refused.header("WWW-Authenticate"),
            Some("SCE-Signature error=\"not_fresh\"")
        );
        assert_eq!(proving.proofs(PersonProofOutcome::NotFresh), 1);
        assert_eq!(proving.proofs(PersonProofOutcome::Time), 0);
        assert_eq!(
            proving.send(proving.proof("alice", offer), &under).status,
            200,
            "the offer stood for a new one"
        );

        let next = proving.join();
        assert_eq!(
            proving
                .send(
                    proving.proof_made_at(before, "alice", next),
                    &under_offer(next)
                )
                .status,
            200,
            "a join that asks for no new one takes it, as old as its port allows"
        );
        let other = proving.send(
            Vec::new(),
            &[(super::super::JOINING_HEADER, "proof-of-old".to_string())],
        );
        assert_eq!(other.status, 400);
    }

    /// docs/adr/0116, the amendment of 2026-12-27: where every instance acts for a person, a join
    /// that announces no proof is told that one is required, apart from a proof refused, and is
    /// offered nothing; and an instance made a member before that was asked, or offered before,
    /// is fenced, whose next join with a proof stands. Red if an instance acts for nobody there.
    #[test]
    fn an_instance_that_acts_for_nobody_does_not_stand_where_a_proof_is_required() {
        let port = || {
            Arc::new(TestProof::new(PROOF_KEY, ISSUER, OPEN.name, 60_000)) as Arc<dyn IdentityProof>
        };
        let accepted = Proving::new(port());
        let anonymous = accepted.send(Vec::new(), &[]);
        assert_eq!(anonymous.status, 200, "one may act for nobody");
        let member = anonymous
            .header(ETAG_HEADER)
            .and_then(incarnation_of)
            .expect("an offer");
        let store = Arc::clone(&accepted.store);
        let requiring = Proving::over(store, port(), PersonProof::Required);
        let offered_before = requiring.send(Vec::new(), &under_offer(member));
        assert_eq!(
            offered_before.status, 412,
            "an offer that waits for no proof"
        );
        assert_eq!(accepted.send(Vec::new(), &under_offer(member)).status, 200);
        let before = accepted.store.membership("phone/a1").expect("read");
        assert_eq!(
            requiring.send(Vec::new(), &under_offer(member)).status,
            412,
            "a member that acts for nobody"
        );
        assert_eq!(
            accepted.store.membership("phone/a1").expect("read"),
            before,
            "and is not renewed"
        );

        let refused = requiring.send(Vec::new(), &[]);
        assert_eq!(refused.status, 401);
        assert_eq!(
            refused.header("WWW-Authenticate"),
            Some("SCE-Signature error=\"proof_required\"")
        );
        assert_eq!(
            requiring.store.membership("phone/a1").expect("read"),
            before,
            "nothing was offered"
        );
        assert_eq!(requiring.proofs(PersonProofOutcome::Required), 1);

        let offer = requiring.join();
        let under = under_offer(offer);
        let proved = requiring.send(requiring.proof("alice", offer), &under);
        assert_eq!(proved.status, 200);
        assert_eq!(requiring.send(Vec::new(), &under).status, 200);
        assert_eq!(requiring.proofs(PersonProofOutcome::Accepted), 1);
        assert_eq!(accepted.proofs(PersonProofOutcome::Required), 0);
    }

    /// docs/adr/0116, the amendment of 2026-12-27: what a client is not told of a proof, the
    /// operator counts: each reason under a label of its own, and an exchange judged with no proof
    /// under none. Red if two reasons an operator mends differently are one count.
    #[test]
    fn each_reason_a_proof_bound_nobody_is_counted_apart() {
        use super::super::principal::ProofRefused;
        use sce_rust_session_store::Admission;

        let answers = [
            Proved::Judged(Admission::Confirmed {
                mark: 1,
                ended: None,
                undelivered: 0,
            }),
            Proved::Refused(ProofRefused::Malformed),
            Proved::Refused(ProofRefused::Challenge),
            Proved::Refused(ProofRefused::Signature),
            Proved::Refused(ProofRefused::Audience),
            Proved::Refused(ProofRefused::Issuer),
            Proved::Refused(ProofRefused::Time),
            Proved::Refused(ProofRefused::NotFresh),
            Proved::Refused(ProofRefused::Code),
            Proved::Unavailable(Unjudged::Busy),
            Proved::Unavailable(Unjudged::Unreachable),
            Proved::Unavailable(Unjudged::ClientRefused),
            Proved::Unavailable(Unjudged::ProviderInvalid),
        ];
        let mut counted: Vec<PersonProofOutcome> = answers.iter().filter_map(outcome_of).collect();
        counted.push(PersonProofOutcome::Required);
        for outcome in PersonProofOutcome::ALL {
            assert_eq!(
                counted.iter().filter(|counted| *counted == outcome).count(),
                1,
                "{outcome:?}"
            );
        }
        for uncounted in [
            Admission::Current { mark: 1 },
            Admission::Fenced { current: None },
            Admission::Full,
            Admission::Held,
            Admission::Unproved,
        ] {
            assert_eq!(
                outcome_of(&Proved::Judged(uncounted)),
                None,
                "{uncounted:?}"
            );
        }
    }

    /// The fields of an exchange of `phone/a1` under the offer of `incarnation`, with the mark 1.
    fn under_offer(incarnation: u64) -> [(&'static str, String); 2] {
        [
            (IF_MATCH_HEADER, entity_tag(incarnation)),
            (super::super::MARK_HEADER, "1".to_string()),
        ]
    }

    /// docs/adr/0116, D2, at the server's edge: a join that says a proof follows is offered an
    /// incarnation that only an exchange whose body is a proof of a person, made for that offer and
    /// the key that signed the exchange, confirms; one without is refused `401` and the offer
    /// stands; the proof binds the person to the incarnation, and is no envelope. Red if the edge
    /// confirms a proof-waiting offer without a proof, or hands the proof to the host as envelopes.
    #[test]
    fn a_join_that_says_a_proof_follows_is_confirmed_by_a_proof_alone() {
        let proving = Proving::new(Arc::new(TestProof::new(
            PROOF_KEY, ISSUER, OPEN.name, 60_000,
        )));
        let offer = proving.join();
        let under = under_offer(offer);
        let without = proving.send(Vec::new(), &under);
        assert_eq!(without.status, 401, "an offer waiting for a proof");
        assert_eq!(
            without.header("WWW-Authenticate"),
            Some("SCE-Signature error=\"invalid_proof\"")
        );
        assert!(proving
            .store
            .membership("phone/a1")
            .expect("read")
            .member
            .is_none());

        let confirmed = proving.send(proving.proof("alice", offer), &under);
        assert_eq!(confirmed.status, 200);
        let member = proving
            .store
            .membership("phone/a1")
            .expect("read")
            .member
            .expect("a member under the offer");
        assert_eq!(member.incarnation, offer);
        assert_eq!(
            member
                .delegation
                .map(|delegation| delegation.person.subject),
            Some("alice".to_string())
        );
        let person = |judgement: &Judgement| {
            judgement
                .acting
                .as_ref()
                .map(|acting| (acting.subject.clone(), acting.instance.clone()))
        };
        let alice = Some(("alice".to_string(), "a1".to_string()));
        {
            let judged = proving.host.judged.lock().expect("held");
            let (judgement, carried) = judged.last().cloned().expect("the host was told");
            assert!(judgement.confirmed);
            assert_eq!(carried, 0, "a proof is no envelope");
            assert_eq!(person(&judgement), alice, "the person the proof bound");
        }

        // docs/adr/0116, D1 and D3: every later exchange under the incarnation reaches the host
        // with the person the store holds for it, whatever its body says.
        let carrying = proving.send(alloc::vec![0x05], &under);
        assert_eq!(carrying.status, 200);
        let judged = proving.host.judged.lock().expect("held");
        let (judgement, carried) = judged.last().cloned().expect("the host was told");
        assert!(!judgement.confirmed);
        assert_eq!(carried, 1);
        assert_eq!(
            person(&judgement),
            alice,
            "read from the store's delegation"
        );
    }

    /// docs/adr/0116, the amendment of 2026-12-27: the exchange that confirmed, sent again because
    /// its answer was lost, is an exchange under the incarnation that stands, and the proof in it is
    /// no envelope the second time either. It confirms nothing and carries nothing, so the host is told
    /// once. Red if a client that repeats its login is told it sent an envelope that does not decode,
    /// if the proof is judged again, or if the host is told that they were confirmed twice.
    #[test]
    fn a_proof_sent_again_is_answered_from_the_store_and_is_no_envelope() {
        /// The test's port behind a JSON object's first byte, and how often it was asked.
        struct Json(TestProof, AtomicUsize);

        impl IdentityProof for Json {
            fn verify(
                &self,
                proof: &[u8],
                awaited: &Awaited<'_>,
                now_ms: u64,
            ) -> Result<sce_rust_session_store::Person, ProofError> {
                self.1.fetch_add(1, Ordering::SeqCst);
                self.0.verify(&proof[1..], awaited, now_ms)
            }
        }

        let port = Arc::new(Json(
            TestProof::new(PROOF_KEY, ISSUER, OPEN.name, 60_000),
            AtomicUsize::new(0),
        ));
        let proving = Proving::new(Arc::clone(&port) as Arc<dyn IdentityProof>);
        let offer = proving.join();
        let under = under_offer(offer);
        let mut proof = alloc::vec![b'{'];
        proof.extend(proving.proof("alice", offer));
        for sent in ["first", "again"] {
            assert_eq!(proving.send(proof.clone(), &under).status, 200, "{sent}");
            let told = proving.host.judged.lock().expect("held");
            assert_eq!(told.len(), 1, "the host is told once, {sent}");
            let (judgement, carried) = &told[0];
            assert!(judgement.confirmed);
            assert_eq!(*carried, 0, "a proof is no envelope");
        }
        assert_eq!(
            port.1.load(Ordering::SeqCst),
            1,
            "the store holds who it was"
        );
    }

    /// docs/adr/0116, the amendment of 2026-12-27: as many proofs are judged for one offer as may
    /// be; the exchange past them ends the offer and is answered as one under an incarnation that
    /// does not stand, `412`, whatever it carries. Red if an offer has its identity provider asked
    /// without end.
    #[test]
    fn an_offer_ends_past_the_proofs_it_may_be_judged_by() {
        use super::super::principal::PROOFS_AN_OFFER;

        let proving = Proving::new(Arc::new(TestProof::new(
            PROOF_KEY, ISSUER, OPEN.name, 60_000,
        )));
        let offer = proving.join();
        let under = under_offer(offer);
        for _ in 0..PROOFS_AN_OFFER {
            assert_eq!(proving.send(alloc::vec![b'x'], &under).status, 401);
            assert_eq!(
                proving.send(Vec::new(), &under).status,
                401,
                "an exchange that carries no proof counts for none"
            );
        }
        let good = proving.proof("alice", offer);
        assert_eq!(proving.send(good, &under).status, 412);
        assert_eq!(
            proving.store.membership("phone/a1").expect("read"),
            sce_rust_session_store::Membership::default(),
            "the offer ended and nobody was bound"
        );
    }

    /// docs/adr/0116, the amendment of 2026-12-27: a page reads what it signs a person in with by the
    /// name of the open machine and with no credential, for a machine that keeps people alone, and
    /// from a port that knows it alone. Red if the page is told of a machine that keeps nobody, or
    /// a provider that is away is told as a page that is not there.
    #[test]
    fn a_page_reads_what_it_signs_a_person_in_with() {
        use super::super::principal::SignIn;

        struct Knowing(Result<Option<SignIn>, Unjudged>);

        impl IdentityProof for Knowing {
            fn verify(
                &self,
                _: &[u8],
                _: &Awaited<'_>,
                _: u64,
            ) -> Result<sce_rust_session_store::Person, ProofError> {
                panic!("no proof is judged for a page")
            }

            fn sign_in(&self, _: u64) -> Result<Option<SignIn>, Unjudged> {
                self.0.clone()
            }
        }

        /// The head and the body `method path` is answered with.
        fn asked(proving: &Proving, method: &str, path: &str) -> (String, String) {
            use std::io::{Read, Write};

            let mut stream = std::net::TcpStream::connect(proving.serving.address)
                .expect("a connection to the server");
            write!(
                stream,
                "{method} {path} HTTP/1.1\r\nHost: page\r\nConnection: close\r\n\r\n"
            )
            .expect("a request");
            let mut answer = String::new();
            stream.read_to_string(&mut answer).expect("an answer");
            let (head, body) = answer.split_once("\r\n\r\n").expect("a head and a body");
            (head.to_ascii_lowercase(), body.to_string())
        }

        let known = SignIn {
            authorization_endpoint: "https://id.example/authorize?a=\"b\"".to_string(),
            parameters: alloc::vec![
                ("client_id", "the-server".to_string()),
                ("max_age", "60".to_string()),
            ],
            logout: Some("https://id.example/end?client_id=the-server".to_string()),
        };
        let unended = SignIn {
            logout: None,
            ..known.clone()
        };
        let proving = Proving::new(Arc::new(Knowing(Ok(Some(known)))));
        let (head, body) = asked(&proving, "GET", "/sce-mesh/login/phone");
        assert!(head.starts_with("http/1.1 200"), "{head}");
        assert!(head.contains("content-type: application/json"), "{head}");
        assert!(head.contains("cache-control: no-store"), "{head}");
        assert_eq!(
            body,
            r#"{"authorization_endpoint":"https://id.example/authorize?a=\"b\"","parameters":{"client_id":"the-server","max_age":"60"},"logout":"https://id.example/end?client_id=the-server","offer_ms":30000,"person_ms":5000}"#,
            "with how long the offer waits and the person stands, as the machine is held to"
        );
        let nowhere = Proving::new(Arc::new(Knowing(Ok(Some(unended)))));
        let (_, body) = asked(&nowhere, "GET", "/sce-mesh/login/phone");
        assert!(body.contains(r#""logout":null"#), "{body}");
        let (head, _) = asked(&proving, "POST", "/sce-mesh/login/phone");
        assert!(head.starts_with("http/1.1 405"), "{head}");
        assert!(head.contains("allow: get"), "{head}");
        for path in [
            "/sce-mesh/login/tablet",
            "/sce-mesh/login/",
            "/sce-mesh/login/phone/a1",
        ] {
            let (head, _) = asked(&proving, "GET", path);
            assert!(head.starts_with("http/1.1 404"), "{path}: {head}");
        }

        let silent = Proving::new(Arc::new(Knowing(Ok(None))));
        let (head, _) = asked(&silent, "GET", "/sce-mesh/login/phone");
        assert!(head.starts_with("http/1.1 404"), "{head}");
        let away = Proving::new(Arc::new(Knowing(Err(Unjudged::Unreachable))));
        let (head, _) = asked(&away, "GET", "/sce-mesh/login/phone");
        assert!(head.starts_with("http/1.1 503"), "{head}");
        assert!(head.contains("retry-after"), "{head}");
    }

    /// A port whose identity provider answers only once the test says it does: until then it
    /// judges no proof ([`ProofError::Unavailable`]), and then judges as [`TestProof`] does.
    struct Reached {
        proofs: TestProof,
        answers: Arc<AtomicBool>,
    }

    impl IdentityProof for Reached {
        fn verify(
            &self,
            proof: &[u8],
            awaited: &Awaited<'_>,
            now_ms: u64,
        ) -> Result<sce_rust_session_store::Person, ProofError> {
            if !self.answers.load(Ordering::SeqCst) {
                return Err(ProofError::Unavailable(Unjudged::Unreachable));
            }
            self.proofs.verify(proof, awaited, now_ms)
        }
    }

    /// docs/adr/0116, D8, amended 2026-11-28, at the server's edge: an exchange whose proof the
    /// port could not judge, since its identity provider did not answer, is answered as load shed,
    /// `503` with `Retry-After`, counted as a shed of the identity provider and as no failed
    /// authentication; nothing is written and the offer stands, so a later exchange with a good
    /// proof confirms it. Red if the server answers it `401` as a refusal, or ends the offer.
    #[test]
    fn a_proof_the_port_could_not_judge_is_shed_and_the_offer_stands() {
        let answers = Arc::new(AtomicBool::new(false));
        let proving = Proving::new(Arc::new(Reached {
            proofs: TestProof::new(PROOF_KEY, ISSUER, OPEN.name, 60_000),
            answers: Arc::clone(&answers),
        }));
        let offer = proving.join();
        let under = under_offer(offer);

        let shed = proving.send(proving.proof("alice", offer), &under);
        assert_eq!(shed.status, 503, "load the server cannot take now");
        assert_eq!(shed.header("Retry-After"), Some("1"));
        assert_eq!(shed.header("WWW-Authenticate"), None, "no refusal");
        assert_eq!(
            proving.recording.counted(Counter::ServerSheds {
                reason: ServerShed::IdentityProvider
            }),
            1
        );
        assert_eq!(
            proving.recording.counted(Counter::AuthenticationFailures {
                authenticator: AuthenticatorKind::Key
            }),
            0,
            "no proof was refused"
        );
        assert_eq!(proving.proofs(PersonProofOutcome::Unreachable), 1);
        let membership = proving.store.membership("phone/a1").expect("read");
        assert!(membership.member.is_none(), "nothing was written");
        assert_eq!(
            membership.offer.map(|standing| standing.incarnation),
            Some(offer),
            "the offer stands"
        );
        assert!(
            proving.host.judged.lock().expect("held").is_empty(),
            "nothing reached the host"
        );

        answers.store(true, Ordering::SeqCst);
        let confirmed = proving.send(proving.proof("alice", offer), &under);
        assert_eq!(confirmed.status, 200, "the offer stood for a good proof");
        let member = proving
            .store
            .membership("phone/a1")
            .expect("read")
            .member
            .expect("a member under the offer");
        assert_eq!(member.incarnation, offer);
        assert_eq!(
            member
                .delegation
                .map(|delegation| delegation.person.subject),
            Some("alice".to_string())
        );
    }

    use crate::values::wire::{Asked as ValueAsked, Change, Cursor, Move, Reset, Row as WireRow};
    use crate::values::ONE_ROW;

    /// The machine `cloud` as a keyed pool of one session that publishes `board` to the
    /// instances of `phone`, each holding at most two subscriptions (docs/adr/0152, D1 and D8).
    const PUBLISHING: Machine = Machine {
        open_peers: &[crate::peers::OpenPeer {
            peer: OPEN.open_peers[0].peer,
            members: Members {
                max_subscriptions: 2,
                person: None,
                ..OPEN.open_peers[0].members
            },
        }],
        sessions: Some(crate::peers::Sessions {
            key_from: crate::peers::KeyFrom::One,
            max_key_bytes: 0,
            idle_ms: 60_000,
            max_live: 8,
            max_inbox: 8,
            commit_delay_us: 0,
            follows: crate::peers::Follows::NONE,
            position_from: None,
            observes: None,
            subscribable: &[crate::peers::Subscribable {
                value: "board",
                audience: &["phone"],
                tombstones: 8,
                tombstone_retention_ms: 60_000,
                record: "",
            }],
            readable: &[],
        }),
        ..OPEN
    };

    /// The value `board` of the pool's one session.
    const BOARD: sce_rust_session_store::Published<'static> = sce_rust_session_store::Published {
        value: "board",
        viewer: "",
    };

    /// A server of `PUBLISHING` under the `key` authenticator that signs its responses, the store
    /// its pool keeps its sessions, members and changelogs in, the changelogs, and the key the
    /// instance `phone/a1` signs with.
    struct Publishing {
        serving: Serving,
        store: Arc<sce_rust_session_store::MemoryStore>,
        values: Arc<PublishedValues>,
        /// The fence of the pool's lease on its one session.
        fence: u64,
        key: KeyPair,
    }

    impl Publishing {
        fn new() -> Self {
            let host = OfInstances {
                judged: Arc::new(Mutex::new(Vec::new())),
                answer: Arc::new(Mutex::new(Durability::Now)),
            };
            let server = HttpsServer::new(
                ServerSettings {
                    signer: Some(ResponseSigner::new(
                        "server-2026",
                        KeyPair::from_seed(&[3u8; 32]),
                    )),
                    ..ServerSettings::default()
                },
                Authenticator::Key(KeyPins::first_use(Arc::new(MemoryCredentials::new()))),
                |name: &str| instance_of(name).is_some_and(|(machine, _)| machine == "phone"),
                host,
            )
            .expect("a server");
            let store = Arc::new(sce_rust_session_store::MemoryStore::new());
            server.keep_members(Arc::clone(&store) as Arc<dyn MembershipStore>, &PUBLISHING);
            let values = Arc::new(PublishedValues::new(
                Arc::clone(&store) as Arc<dyn sce_rust_session_store::PublishingStore>
            ));
            server.keep_subscriptions(Arc::clone(&values), &PUBLISHING);
            let fence = sce_rust_session_store::SessionStore::acquire(
                &*store,
                "",
                "a",
                sce_rust_session_store::LATEST_MOMENT,
                0,
            )
            .expect("a lease on the session")
            .fence;
            Publishing {
                serving: listening(server),
                store,
                values,
                fence,
                key: KeyPair::from_seed(&[1u8; 32]),
            }
        }

        /// The exchange of `phone/a1` that carries `values` and the fields `extra`, asking to be
        /// held `hold_ms`, signed by its key.
        fn request(
            &self,
            values: &[WireValue],
            hold_ms: u64,
            extra: &[(&str, String)],
        ) -> super::super::HttpsRequest {
            let url = alloc::format!("http://{}/sce-mesh/1/phone/a1", self.serving.address);
            let mut body = Vec::new();
            for value in values {
                body.extend(value.envelope("phone", Some("a1")).expect("an envelope"));
            }
            let mut headers = alloc::vec![
                ("Content-Type".to_string(), CONTENT_TYPE.to_string()),
                (ACK_HEADER.to_string(), "0".to_string()),
                (HOLD_HEADER.to_string(), hold_ms.to_string()),
                (NONCE_HEADER.to_string(), NONCE.to_string()),
                (CONTENT_DIGEST_HEADER.to_string(), content_digest(&body)),
            ];
            headers.extend(
                extra
                    .iter()
                    .map(|(name, value)| (name.to_string(), value.clone())),
            );
            let signed = RequestSigner::new(self.key.clone())
                .sign(
                    RequestMethod::Post,
                    &normalize_target_uri(&url).expect("a URL"),
                    &headers,
                    unix_seconds(),
                )
                .expect("every covered field");
            headers.extend(signed);
            super::super::HttpsRequest {
                method: RequestMethod::Post,
                url,
                headers,
                body,
                timeout: Duration::from_secs(10),
            }
        }

        fn send(&self, request: super::super::HttpsRequest) -> super::super::HttpsResponse {
            use super::super::HttpsTransport;

            self.serving.port.exchange(request).expect("a response")
        }

        /// A join of `phone/a1`, confirmed by an exchange under its offer that carries
        /// `values`: the incarnation, and the response of the confirming exchange.
        fn joined(&self, values: &[WireValue]) -> (u64, super::super::HttpsResponse) {
            let offered = self.send(self.request(&[], 0, &[]));
            assert_eq!(offered.status, 200, "a join is offered");
            let offer = offered
                .header(ETAG_HEADER)
                .and_then(incarnation_of)
                .expect("an offer");
            let confirmed = self.send(self.request(values, 0, &under_offer(offer)));
            assert_eq!(confirmed.status, 200);
            (offer, confirmed)
        }

        /// Keep the session's state `state` at `version` with `edit` of `board`: its new
        /// version, which is told to the server as a write of the pool would.
        fn keep(&self, state: &[u8], version: u64, edit: sce_rust_session_store::Edit<'_>) -> u64 {
            use sce_rust_session_store::{SessionStore, ValueWrite, Write};

            let fence = self.fence;
            let written = self
                .store
                .write(
                    "",
                    &Write {
                        values: &[ValueWrite { of: BOARD, edit }],
                        now_ms: 1_000,
                        ..Write::put(state, None, version, fence)
                    },
                )
                .expect("a write the store keeps")
                .version;
            self.values.changed("", "board", written);
            written
        }
    }

    /// The value envelopes of a response.
    fn values_of(response: &super::super::HttpsResponse) -> Vec<WireValue> {
        split_sequence(&response.body)
            .iter()
            .filter_map(|message| crate::values::wire::read_envelope(&frame::envelope_of(message)))
            .map(|(source, value)| {
                assert_eq!(source, "cloud", "a value envelope is the server machine's");
                value.expect("a value that decodes")
            })
            .collect()
    }

    fn subscribe(cursor: Cursor) -> WireValue {
        numbered(1, cursor)
    }

    /// The subscription `number` to `board`, of which the client holds `cursor`.
    fn numbered(number: u64, cursor: Cursor) -> WireValue {
        WireValue::Subscribe(Subscribe {
            number,
            asked: Some(ValueAsked {
                value: "board".to_string(),
                session_key: None,
                cursor,
            }),
        })
    }

    /// docs/adr/0152, D3 to D5: the exchange that subscribes is answered with the value whole, a
    /// reset's last page with the unit that completes it, numbered by nothing; a cursor at the
    /// session's version is owed nothing and is held; a change kept meanwhile answers the held
    /// exchange at once with the session's unit. Red if `exchange` hands a `valueSubscribe` to
    /// the host, if a response leaves out what is owed, or if a change does not wake the held
    /// exchange (`Subscriptions::new`'s watch).
    #[test]
    fn a_subscription_is_answered_with_its_value_and_woken_by_its_change() {
        use sce_rust_session_store::{Edit, Markers, Row};

        let publishing = Publishing::new();
        let first = publishing.keep(
            b"1",
            0,
            Edit::Start {
                generation: &[1; 16],
                rows: &[Row::new(ONE_ROW, &[0x01], &[])],
            },
        );
        let (offer, confirmed) = publishing.joined(&[subscribe(Cursor::Nothing)]);
        assert_eq!(confirmed.header(FIRST_HEADER), None, "a value was numbered");
        assert_eq!(
            values_of(&confirmed),
            [
                WireValue::Reset(Reset {
                    number: 1,
                    generation: [1; 16],
                    version: first,
                    first,
                    after: None,
                    through: Some(ONE_ROW.to_vec()),
                    rows: alloc::vec![WireRow {
                        key: ONE_ROW.to_vec(),
                        bytes: alloc::vec![0x01],
                    }],
                    last: true,
                }),
                WireValue::Change(Change {
                    version: first,
                    moves: alloc::vec![Move {
                        number: 1,
                        from: first,
                        rows: Vec::new(),
                        removed: Vec::new(),
                    }],
                }),
            ]
        );
        let whole = subscribe(Cursor::Whole {
            generation: [1; 16],
            version: first,
        });
        let silent = publishing.send(publishing.request(
            core::slice::from_ref(&whole),
            0,
            &under_offer(offer),
        ));
        assert_eq!(silent.status, 200);
        assert!(
            values_of(&silent).is_empty(),
            "a cursor at its version is owed nothing"
        );

        let held = publishing.request(core::slice::from_ref(&whole), 5_000, &under_offer(offer));
        let started = Instant::now();
        let (woken, second) = std::thread::scope(|scope| {
            let answer = scope.spawn(|| publishing.send(held));
            std::thread::sleep(Duration::from_millis(300));
            let second = publishing.keep(
                b"2",
                first,
                Edit::Change {
                    rows: &[Row::new(ONE_ROW, &[0x02], &[])],
                    removed: &[],
                    markers: Markers {
                        tombstones: 8,
                        retention_ms: 60_000,
                    },
                },
            );
            (answer.join().expect("the held exchange"), second)
        });
        assert!(
            started.elapsed() < Duration::from_millis(4_000),
            "the held exchange waited out its hold"
        );
        assert_eq!(
            values_of(&woken),
            [WireValue::Change(Change {
                version: second,
                moves: alloc::vec![Move {
                    number: 1,
                    from: first,
                    rows: alloc::vec![WireRow {
                        key: ONE_ROW.to_vec(),
                        bytes: alloc::vec![0x02],
                    }],
                    removed: Vec::new(),
                }],
            })]
        );
    }

    /// docs/adr/0152, D5: a poll that reaches the server after an exchange that subscribed to more
    /// than it names is not held, since it would not carry a change of what it does not name; the
    /// client's next poll names all. It is answered so once for each subscription made: one that
    /// names no more after that is held as asked. Red if the late poll is held, or if every poll
    /// that names less than was once subscribed to is answered at once.
    #[test]
    fn a_poll_older_than_a_subscription_is_answered_at_once_and_only_once() {
        use sce_rust_session_store::{Edit, Row};

        let publishing = Publishing::new();
        let first = publishing.keep(
            b"1",
            0,
            Edit::Start {
                generation: &[1; 16],
                rows: &[Row::new(ONE_ROW, &[0x01], &[])],
            },
        );
        let whole = subscribe(Cursor::Whole {
            generation: [1; 16],
            version: first,
        });
        let (offer, _) = publishing.joined(&[subscribe(Cursor::Nothing)]);
        let subscribed = publishing.send(publishing.request(
            &[whole.clone(), numbered(2, Cursor::Nothing)],
            0,
            &under_offer(offer),
        ));
        assert!(
            !values_of(&subscribed).is_empty(),
            "the second subscription is given its value"
        );

        let polled = |hold_ms: u64| {
            let poll =
                publishing.request(core::slice::from_ref(&whole), hold_ms, &under_offer(offer));
            let started = Instant::now();
            let answer = publishing.send(poll);
            assert_eq!(answer.status, 200);
            assert!(values_of(&answer).is_empty(), "it is owed nothing");
            started.elapsed()
        };
        let late = polled(5_000);
        assert!(
            late < Duration::from_millis(2_500),
            "a poll that names less than was subscribed to was held {late:?}"
        );
        let again = polled(1_500);
        assert!(
            again >= Duration::from_millis(1_500),
            "a poll after the first was answered after {again:?}, before its hold ran out"
        );
    }

    /// docs/adr/0152, D5: what a held poll waits for is what it named, whatever another exchange of
    /// the client names while it is held. Red if an exchange that names less takes the held one off
    /// what a change makes due.
    #[test]
    fn an_exchange_that_names_less_takes_nothing_from_a_held_poll() {
        use sce_rust_session_store::{Edit, Markers, Row};

        let publishing = Publishing::new();
        let first = publishing.keep(
            b"1",
            0,
            Edit::Start {
                generation: &[1; 16],
                rows: &[Row::new(ONE_ROW, &[0x01], &[])],
            },
        );
        let (offer, _) = publishing.joined(&[subscribe(Cursor::Nothing)]);
        let held = publishing.request(
            &[subscribe(Cursor::Whole {
                generation: [1; 16],
                version: first,
            })],
            5_000,
            &under_offer(offer),
        );
        let started = Instant::now();
        let woken = std::thread::scope(|scope| {
            let answer = scope.spawn(|| publishing.send(held));
            std::thread::sleep(Duration::from_millis(300));
            let beside = publishing.send(publishing.request(&[], 0, &under_offer(offer)));
            assert_eq!(beside.status, 200);
            publishing.keep(
                b"2",
                first,
                Edit::Change {
                    rows: &[Row::new(ONE_ROW, &[0x02], &[])],
                    removed: &[],
                    markers: Markers {
                        tombstones: 8,
                        retention_ms: 60_000,
                    },
                },
            );
            answer.join().expect("the held exchange")
        });
        let took = started.elapsed();
        assert!(
            took < Duration::from_millis(2_500),
            "the change waited {took:?} for the poll's hold to run out"
        );
        assert_eq!(values_of(&woken).len(), 1, "the one unit of the change");
    }

    /// docs/adr/0152, D8 and D9: a value the deployment does not list is gone, a subscribe past
    /// `max_subscriptions` is refused with its bound, and a subscribe over a binding that does
    /// not sign is refused as such. Red if `signs` lets an unsigned binding serve a
    /// subscription, or a refusal is answered with nothing.
    #[test]
    fn a_subscribe_is_refused_past_its_bound_for_a_gone_value_and_unsigned() {
        use crate::values::wire::End;

        let publishing = Publishing::new();
        let named = |number: u64, value: &str| {
            WireValue::Subscribe(Subscribe {
                number,
                asked: Some(ValueAsked {
                    value: value.to_string(),
                    session_key: None,
                    cursor: Cursor::Nothing,
                }),
            })
        };
        let (_, confirmed) = publishing.joined(&[
            named(1, "board"),
            named(2, "gone"),
            named(3, "board"),
            named(4, "board"),
        ]);
        let ends: Vec<End> = values_of(&confirmed)
            .into_iter()
            .filter_map(|value| match value {
                WireValue::End(end) => Some(end),
                _ => None,
            })
            .collect();
        assert_eq!(
            ends,
            [
                End {
                    number: 2,
                    reason: ValueEndReason::ValueGone,
                },
                End {
                    number: 4,
                    reason: ValueEndReason::BoundReached,
                },
            ]
        );

        // The same subscribe over a bearer binding, which signs nothing.
        let server = HttpsServer::new(
            ServerSettings::default(),
            Authenticator::Bearer(Arc::new(|_: &str, token: &str| token == "t")),
            |name: &str| instance_of(name).is_some_and(|(machine, _)| machine == "phone"),
            OfInstances {
                judged: Arc::new(Mutex::new(Vec::new())),
                answer: Arc::new(Mutex::new(Durability::Now)),
            },
        )
        .expect("a server");
        let store = Arc::new(sce_rust_session_store::MemoryStore::new());
        server.keep_members(store, &OPEN);
        let Serving {
            _runtime,
            address,
            port,
            ..
        } = listening(server);
        let offered = {
            use super::super::HttpsTransport;
            port.exchange(instance_request(
                "phone/a1",
                address,
                Vec::new(),
                "n1",
                None,
            ))
            .expect("a response")
        };
        let offer = offered
            .header(ETAG_HEADER)
            .and_then(incarnation_of)
            .expect("an offer");
        let body = named(1, "board")
            .envelope("phone", Some("a1"))
            .expect("an envelope");
        let refused = {
            use super::super::HttpsTransport;
            port.exchange(instance_request(
                "phone/a1",
                address,
                body,
                "n2",
                Some(offer),
            ))
            .expect("a response")
        };
        assert_eq!(refused.status, 200);
        assert_eq!(
            values_of(&refused),
            [WireValue::End(End {
                number: 1,
                reason: ValueEndReason::NotSigned,
            })]
        );
    }
}
