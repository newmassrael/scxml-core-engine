// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a deployment declares of one server program, as its generated root states it: the entry
//! of deploy.yaml's `servers:` and what the machines it serves ask of a server (docs/adr/0238,
//! D1; docs/SCE_SERVER_DEPLOY.md, section 1). Every field is a value the generator read from the
//! declaration; what belongs to the one place a process runs in is its configuration's
//! ([`crate::configuration`]).

pub use sce_rust_host_features::audit::Personal;
pub use sce_rust_host_features::destination::Scheme;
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
    /// `destinations:`: where a machine's requests may go; `None` when no machine makes one.
    pub destinations: Option<Destinations>,
    /// `exchanges:`: what the servers a machine's keyed requests reach are held to; `None` when no
    /// machine makes one (`sce-host-http-exchange`).
    pub exchanges: Option<Exchanges>,
    /// `audit:`: the streams of the audit log the machines append to.
    pub audit: &'static [AuditStream],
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
