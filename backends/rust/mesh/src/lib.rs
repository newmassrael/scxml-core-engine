// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! SCE Mesh for Rust hosts.
//!
//! Two layers, and only the second is written by hand:
//!
//! * [`generated`] — the standard Mesh documents (`sce:std/mesh`): the
//!   envelope codec every backend generates from one document, and the pure
//!   delivery rules (duplicate suppression, receiver ordering, outbound
//!   buffering, retry). They are the same rules on every backend because
//!   they are the same documents.
//! * [`inbound`] — the router core's receive half: the state those rules are
//!   applied to, one sender at a time. It decides nothing itself; every
//!   decision is a call into [`generated`]. [`outbound`] is the send half,
//!   and [`router`] joins both to the engine's host-processor surface.
//!
//! Transport-free by design (SCE_MESH.md §mesh-6.4): bytes come in from
//! whichever transport the host wires, and the clock is an argument, so the
//! core runs the same under a test as under a socket. [`endpoint`] is where
//! a host supplies them — a transport, a clock, randomness — and where the
//! core meets an engine. [`peers`] is what the build generates from
//! deploy.yaml for one machine: its peers, each one's configuration and how
//! it is reached. [`checkpoint`] is what a machine whose deployment persists
//! it is kept as: its saved tree and its endpoints in one durable write, and
//! the session store a server keeps them in. [`pool`] serves a machine the
//! deployment declares a keyed pool as one session per key, each kept in a
//! session store as its checkpoint while it is out of memory, its checkpoints
//! committed together with other sessions' by the store's committer
//! ([`commit`]).
//!
//! [`generated_rate`] is the standard rate limiter (`sce:std/rate`), generated
//! as [`generated`] is: the HTTPS server's edge judges every limit with it
//! (docs/adr/0109, D2), so a document's rate limit and the edge's are one
//! algorithm.
//!
//! The server, the pool and the committer report what they do through the
//! metrics port of `sce-rust-metrics` (docs/adr/0109, D16), and say whether
//! they take work in and reach their store through [`health`].

#![forbid(unsafe_code)]

extern crate alloc;

pub mod addressed;
pub mod causal;
pub mod checkpoint;
pub mod commit;
#[cfg(feature = "conformance")]
pub mod conformance;
pub mod endpoint;
pub mod frame;
/// The standard Mesh documents (`sce:std/mesh`), generated: one module per
/// document, which name one another as siblings (`super::envelope_id`), so
/// they share this parent. The tree `mesh-rust`
/// (`tools/codegen/trees/mesh-rust.toml`), which `build.rs` writes into
/// `OUT_DIR` and declares there (docs/adr/0097).
pub mod generated {
    include!(concat!(env!("OUT_DIR"), "/generated.rs"));
}
/// The standard rate limiter (`sce:std/rate`), generated, written and declared
/// as [`generated`] is: one module per document, siblings of each other.
pub mod generated_rate {
    include!(concat!(env!("OUT_DIR"), "/generated_rate.rs"));
}
pub mod health;
#[cfg(feature = "https")]
pub mod http_api;
#[cfg(any(feature = "https", feature = "browser"))]
pub mod https;
pub mod inbound;
pub mod inbox;
mod key;
pub mod link;
pub mod outbound;
pub mod outbox;
#[cfg(feature = "browser")]
pub mod page;
pub mod peers;
pub mod pool;
#[cfg(feature = "conformance")]
pub mod pool_conformance;
pub mod queues;
pub mod quote;
pub mod reconnect;
pub mod relay;
pub mod router;
pub mod rpc;
pub mod served;
#[cfg(feature = "conformance")]
pub mod session_conformance;
pub mod signal;
#[cfg(test)]
mod testing;
#[cfg(feature = "tls")]
pub mod tls;
pub mod values;
#[cfg(feature = "wss")]
pub mod wss;
#[cfg(feature = "zenoh")]
pub mod zenoh;
