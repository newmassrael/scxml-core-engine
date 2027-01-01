// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a deployment declares of one server program, as its generated root states it: the entry
//! of deploy.yaml's `servers:` and what the machines it serves ask of a server (docs/adr/0238,
//! D1; docs/SCE_SERVER_DEPLOY.md, section 1). Every field is a value the generator read from the
//! declaration; what belongs to the one place a process runs in is its configuration's
//! ([`crate::configuration`]).

use std::collections::BTreeSet;

pub use sce_rust_host_features::audit::Personal;
pub use sce_rust_host_features::destination::Scheme;
pub use sce_rust_mesh::https::principal::PersonProof;
pub use sce_rust_mesh::peers::HttpsAuthenticator;

/// One server program.
#[derive(Debug, Clone, Copy)]
pub struct Declaration {
    /// The name deploy.yaml gives it.
    pub name: &'static str,
    /// `lease.ttl_ms`: how long a lease on a session lasts unless it is renewed.
    pub lease_ttl_ms: u64,
    /// `lease.renew_every_ms`: how long after its last renewal a lease is renewed.
    pub renew_every_ms: u64,
    /// `store: sealed`: every value of the store is sealed under the keys of its key ring.
    pub sealed: bool,
    /// Whether the program holds a key ring, so its configuration names a key-encryption key.
    pub keyring: bool,
    /// `stop_within_ms`: how long an orderly stop may take.
    pub stop_within_ms: u64,
    /// `read_every_ms`: how long a followed journal or a queue may go unread; `None` for a server
    /// whose machines read neither.
    pub read_every_ms: Option<u64>,
    /// The addresses the machines are reached at.
    pub listeners: &'static [Listener],
    /// `members.person` of each open machine whose persons the server is proved: empty for a server
    /// proved none, whose configuration names no identity provider.
    pub people: &'static [People],
    /// `members:` of each open machine a machine of the server is bound to: empty for a server whose
    /// machines are bound to none.
    pub members: &'static [OpenMembers],
    /// The values of the deployment its machines' documents settle (`sce:settled`): what the store
    /// holds every later start to.
    pub settled: &'static [SettledValue],
    /// `destinations:`: where a machine's requests may go; `None` when no machine makes one.
    pub destinations: Option<Destinations>,
    /// `exchanges:`: what the servers a machine's keyed requests reach are held to; `None` when no
    /// machine makes one (`sce-host-http-exchange`).
    pub exchanges: Option<Exchanges>,
    /// `credentials:`: what those requests may present to the servers they reach.
    pub credentials: &'static [Credential],
    /// `audit:`: the streams of the audit log the machines append to.
    pub audit: &'static [AuditStream],
    /// `blob_bytes`: the most bytes the blobs of one session may have together, past which an
    /// operation of the host makes it no other; `None` when no machine starts one that makes any.
    pub blob_bytes: Option<u64>,
    /// Whether a machine signs, verifies, seals, opens or tags under a key the configuration may
    /// name (`keys`).
    pub keys: bool,
    /// The seams the machines import, each given a world.
    pub seams: &'static [&'static str],
    /// `seam_threads`: how many calls of seams that wait run at once; `None` when none waits.
    pub seam_threads: Option<usize>,
}

/// An address the server takes, by its deploy.yaml `listen`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Listener {
    /// The `listen` its bindings declare, by which the configuration names it.
    pub listen: &'static str,
    /// What the server accepts there.
    pub accepts: Accepts,
}

/// What a server accepts on an address: the transport of the bindings declared on it, and what
/// they ask of the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Accepts {
    /// The `https` binding: SCE's own clients.
    Https {
        /// The authenticator its bindings declare.
        authenticator: HttpsAuthenticator,
        /// `key_pins`: how the `key` authenticator learns a client's key; `None` under any other.
        key_pins: Option<KeyPinning>,
    },
    /// The `http_api` binding: another system's client, by the machine's own protocol, which
    /// proves itself by a token the configuration places (docs/adr/0238, step 8).
    HttpApi,
}

/// How the instances of an open machine come to act for a person (docs/adr/0116, the amendment of
/// 2026-12-27).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct People {
    /// The open machine.
    pub machine: &'static str,
    /// `login_ms`: how long an offer waits for its proof.
    pub login_ms: u64,
    /// `proof`: whether an instance may join for nobody.
    pub proof: PersonProof,
}

/// The terms deploy.yaml states for the instances of an open machine (`members:`), under which a
/// configuration may state its own (docs/adr/0117, point 10 of the amendment of 2026-12-27).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenMembers {
    /// The open machine.
    pub machine: &'static str,
    /// `lease_ms`: the longest lease.
    pub lease_ms: u64,
    /// `provisional_ms`: the shortest.
    pub provisional_ms: u64,
    /// `max_instances`: the most members that stand at once.
    pub max_instances: u32,
}

/// The name the store holds the issuer of the persons under, for a server that is proved them and
/// for a machine that keeps a directory of them (docs/adr/0116, the amendment of 2026-12-27): what
/// ends the acts of a person finds them by it, so the two are one.
pub const IDENTITY_ISSUER: &str = "identity.issuer";
/// The name the store holds the claim that names a person under, for a server that is proved them.
pub const IDENTITY_SUBJECT: &str = "identity.subject";

/// A value a deployment supplies a machine and its document settles (`sce:settled`): the first start
/// keeps it in the store, and one that brings another is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettledValue {
    /// The name the store holds it under, one for every server of the store.
    pub name: &'static str,
    pub machine: &'static str,
    /// The id of the machine's variable, by which its configuration gives it.
    pub value: &'static str,
}

impl Declaration {
    /// The names of what the store holds the server to: its documents' and, where it is proved
    /// persons, the issuer's and the claim's.
    pub fn settles(&self) -> BTreeSet<&'static str> {
        let identity = [IDENTITY_ISSUER, IDENTITY_SUBJECT];
        self.settled
            .iter()
            .map(|settled| settled.name)
            .chain(identity.into_iter().filter(|_| !self.people.is_empty()))
            .collect()
    }
}

/// How the `key` authenticator learns the key a name is proved by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyPinning {
    /// `first_use`: a name is pinned to the key that signed its first exchange.
    FirstUse,
    /// `registered`: a name is taken only under a key the configuration registers for it.
    Registered,
}

/// Where the requests of the machines may go.
#[derive(Debug, Clone, Copy)]
pub enum Destinations {
    /// `public_internet`: any host of the public internet, over https.
    PublicInternet,
    /// These, and nothing else.
    Only(&'static [Destination]),
}

/// One destination a machine's requests may go to.
#[derive(Debug, Clone, Copy)]
pub struct Destination {
    pub scheme: Scheme,
    /// A name, `*.` before a name for every name below it, or an address.
    pub host: &'static str,
    pub port: u16,
    /// The special-purpose networks it may reach, each a CIDR block.
    pub reaching: &'static [&'static str],
}

/// What the deployment states of the servers its machines' keyed requests reach (docs/adr/0150,
/// D6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Exchanges {
    /// `idempotency_window_ms`: how long those servers keep a request's idempotency key.
    pub idempotency_window_ms: u64,
    /// `jitter_pct`: how far each wait before another attempt is spread either way.
    pub jitter_pct: u8,
}

/// A credential the requests of the machines present (docs/adr/0150, D5), by the name a request
/// names it by. Its secret is none of the deployment's: the configuration says where it is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Credential {
    pub name: &'static str,
    /// `kind`, with what the deployment states of it.
    pub kind: Presented,
    /// `origins`: the servers it is presented to, each `https://<host>[:<port>]`, and no other.
    pub origins: &'static [&'static str],
}

/// The kinds of credential (docs/adr/0150, D5), each with what of it is no secret.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presented {
    /// `bearer`: a static token.
    Bearer,
    /// `basic`: the user, whose password is the secret.
    Basic { user: &'static str },
    /// `header`: the field, whose value is the secret.
    Header { field: &'static str },
    /// `oauth2-client-credentials`: an access token the client's own secret obtains.
    ClientCredentials {
        endpoint: TokenEndpoint,
        scope: Option<&'static str>,
        resource: Option<&'static str>,
    },
    /// `oauth2-refresh`: an access token a refresh token obtains, the client's secret beside it.
    Refresh { endpoint: TokenEndpoint },
}

/// The token endpoint of a credential the server obtains an access token for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TokenEndpoint {
    pub url: &'static str,
    pub client_id: &'static str,
    /// The access token is obtained again once less than this many seconds of it remain.
    pub refresh_before_s: u32,
}

/// What the server keeps of one stream of its audit log.
#[derive(Debug, Clone, Copy)]
pub struct AuditStream {
    pub name: &'static str,
    /// A checkpoint every this many rows; `0` signs only at a stop.
    pub checkpoint_every: u64,
    /// How many days an entry is kept.
    pub retain_days: u32,
    pub personal: Personal,
}
