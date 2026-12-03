// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! Passwords (docs/SCE_HOST_FEATURES.md, section 17; docs/adr/0183): a
//! statechart keeps a person's password as the Argon2id hash its host makes,
//! and asks its host whether a later attempt is that password.
//!
//! - `sce-host-password-hash` answers the PHC string of the request's
//!   `password` under a salt of 16 bytes the host draws from its random source,
//!   at the cost of the host's [`PasswordPolicy`] (`sce_rust_crypto::password`).
//!   The document keeps it in its own state; the host keeps nothing.
//! - `sce-host-password-verify` answers whether `password` is the one `hash`
//!   was made of (`valid`), and whether the hash is to be made again at the
//!   cost of today (`rehash`). A `hash` the host cannot use, the empty one
//!   included, costs a computation at the policy's cost all the same and is not
//!   valid.
//!
//! A hash asks tens of MiB for tens of milliseconds, so the host neither holds
//! the lock it shares with every session while it computes nor computes more
//! than its policy's bound at once (docs/adr/0183, D6 and D7). Under the lock a
//! start is judged, a permit taken and the salt drawn ([`begin`]); the hash is
//! a [`Work`] that owns what it needs and is computed after the lock is let go
//! ([`Work::finish`], which [`crate::serve`] calls). A start past the bound
//! fails `busy` at once.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

pub use sce_rust_crypto::password::Cost;
use sce_rust_crypto::password::{hash, verify, Verdict, PHC_MAX, SALT_BYTES};
use sce_rust_crypto::random::RandomSource as _;
use sce_rust_metrics::Metrics;
use serde_json::json;
use zeroize::Zeroizing;

use crate::cose::UNAVAILABLE;
use crate::{failure, record, Begun, Invocation, Outcome, Params, ReferenceHost, Transport};

/// The operation that hashes a password.
pub const PASSWORD_HASH: &str = "sce-host-password-hash";
/// The operation that verifies a password against a hash.
pub const PASSWORD_VERIFY: &str = "sce-host-password-verify";

/// The two operations, in the order the specification lists them.
pub const OPERATIONS: [&str; 2] = [PASSWORD_HASH, PASSWORD_VERIFY];

/// The bound of a request's `password`, in bytes.
pub const PASSWORD_MAX: usize = 1024;

/// The bound of a request's `hash` and of a result's, in bytes.
pub const HASH_MAX: usize = PHC_MAX;

/// The failure of a start past the bound on hashes in flight.
const BUSY: &str = "busy";

/// What the host's passwords cost: the cost it hashes at, the most a stored
/// hash may ask before it is not computed, and the most hashes and
/// verifications it computes at once (docs/adr/0183, D3, D5 and D6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PasswordPolicy {
    cost: Cost,
    ceiling: Cost,
    in_flight: usize,
}

impl PasswordPolicy {
    /// The cost [`Cost::STANDARD`] (64 MiB, 3 passes, 1 lane), the ceiling
    /// [`Cost::CEILING`], and four at once: 256 MiB at the standard cost.
    pub const STANDARD: PasswordPolicy = PasswordPolicy {
        cost: Cost::STANDARD,
        ceiling: Cost::CEILING,
        in_flight: 4,
    };

    /// A policy that hashes at `cost`, computes no stored hash past
    /// `ceiling`, and computes `in_flight` at most at once; `None` when
    /// Argon2id does not compute at `cost` or `ceiling` does not hold it, since
    /// a host could then verify no hash it made.
    pub fn new(cost: Cost, ceiling: Cost, in_flight: usize) -> Option<Self> {
        (cost.is_computable() && cost.within(ceiling)).then_some(Self {
            cost,
            ceiling,
            in_flight,
        })
    }

    /// The cost the host hashes at.
    pub fn cost(&self) -> Cost {
        self.cost
    }

    /// The most a stored hash may ask.
    pub fn ceiling(&self) -> Cost {
        self.ceiling
    }

    /// The most hashes and verifications computed at once.
    pub fn in_flight(&self) -> usize {
        self.in_flight
    }
}

impl Default for PasswordPolicy {
    fn default() -> Self {
        Self::STANDARD
    }
}

/// The host's passwords: its policy and the count of hashes in flight, which
/// a [`Work`] holds a share of until it ends.
#[derive(Default)]
pub(crate) struct Passwords {
    pub(crate) policy: PasswordPolicy,
    in_flight: Arc<AtomicUsize>,
}

impl Passwords {
    /// A permit to compute one hash, or `None` when the policy's bound is
    /// reached.
    fn permit(&self) -> Option<Permit> {
        // A compare-and-swap loop: fetch_update is deprecated by the pinned
        // toolchain and try_update is newer than the crate's MSRV.
        let most = self.policy.in_flight;
        let mut n = self.in_flight.load(Ordering::Acquire);
        loop {
            if n >= most {
                return None;
            }
            match self.in_flight.compare_exchange_weak(
                n,
                n + 1,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => return Some(Permit(Arc::clone(&self.in_flight))),
                Err(seen) => n = seen,
            }
        }
    }

    /// How many hashes and verifications are in flight.
    pub(crate) fn in_flight(&self) -> usize {
        self.in_flight.load(Ordering::Acquire)
    }
}

/// One hash in flight, given back when it is dropped.
struct Permit(Arc<AtomicUsize>);

impl Drop for Permit {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

/// What a start computes after the host's lock is let go.
enum Job {
    /// Hash `password` under `salt`.
    Hash {
        password: Zeroizing<Vec<u8>>,
        salt: [u8; SALT_BYTES],
    },
    /// Verify `password` against `stored`.
    Verify {
        password: Zeroizing<Vec<u8>>,
        stored: Zeroizing<String>,
    },
}

/// A hash or a verification the host began and computes apart from its state:
/// it owns the password, which is wiped when it is dropped, the salt or the
/// stored hash, the policy of the start, its permit and the metrics port, so
/// nothing of the host is borrowed while it computes.
pub struct Work {
    operation: &'static str,
    job: Job,
    policy: PasswordPolicy,
    _permit: Permit,
    metrics: Option<Arc<dyn Metrics>>,
    began: Instant,
}

impl Work {
    /// Compute the hash or the verification, report it, and answer the start:
    /// the result record, or the failure `unavailable` when the hash's memory
    /// could not be had. The permit is given back as it returns.
    pub fn finish(self) -> Outcome {
        let outcome = match &self.job {
            Job::Hash { password, salt } => match hash(password, salt, self.policy.cost) {
                Ok(text) => record(json!({ "hash": text })),
                Err(_) => failure(self.operation, UNAVAILABLE),
            },
            Job::Verify { password, stored } => {
                match verify(password, stored, self.policy.cost, self.policy.ceiling) {
                    Ok(verdict) => record(json!({
                        "valid": verdict != Verdict::NoMatch,
                        "rehash": verdict == Verdict::NeedsRehash,
                    })),
                    Err(_) => failure(self.operation, UNAVAILABLE),
                }
            }
        };
        crate::report_to(self.metrics.as_ref(), self.operation, &outcome, self.began);
        outcome
    }
}

/// Whether the host refuses `params`: a `password` past [`PASSWORD_MAX`],
/// or a `hash` past [`HASH_MAX`], which a typed request cannot carry. No rule
/// of length or composition is the host's: those are the document's.
pub(crate) fn refuses(params: &Params) -> bool {
    let past = |name: &str, most: usize| params.get(name).is_some_and(|v| v.len() > most);
    past("password", PASSWORD_MAX) || past("hash", HASH_MAX)
}

/// `params` as the host records a start of `operation` (`ReferenceHost::take_starts`):
/// a password operation's `password` and `hash` as `sce-secret`, so the host
/// keeps neither past the start (docs/adr/0183, D8); any other operation's as given.
pub(crate) fn recorded(operation: &str, params: &Params) -> Params {
    let mut recorded = params.clone();
    if OPERATIONS.contains(&operation) {
        for name in ["password", "hash"] {
            if let Some(value) = recorded.get_mut(name) {
                *value = crate::audit::SECRET_MARKER.to_string();
            }
        }
    }
    recorded
}

/// Begin `operation`, a password operation whose request [`refuses`]
/// accepted, under the host's lock: `busy` past the policy's bound, the
/// failure `unavailable` when a hash's salt could not be drawn, and otherwise
/// the [`Work`] that computes it apart from the host.
pub(crate) fn begin<T: Transport>(
    host: &mut ReferenceHost<T>,
    operation: &str,
    invocation: &Invocation,
    params: &Params,
    began: Instant,
) -> Begun {
    let operation = if operation == PASSWORD_HASH {
        PASSWORD_HASH
    } else {
        PASSWORD_VERIFY
    };
    let Some(permit) = host.passwords.permit() else {
        sce_rust_runtime::sce_log_info!(
            "{operation} {}: busy, {} in flight",
            invocation.id,
            host.passwords.in_flight()
        );
        return Begun::Answered(failure(operation, BUSY));
    };
    let argument = |name: &str| params.get(name).map(String::as_str).unwrap_or("");
    let password = Zeroizing::new(argument("password").as_bytes().to_vec());
    let job = if operation == PASSWORD_HASH {
        let mut salt = [0u8; SALT_BYTES];
        if !host.random.fill(&mut salt) {
            sce_rust_runtime::sce_log_info!(
                "{operation} {}: the random source gave no salt",
                invocation.id
            );
            return Begun::Answered(failure(operation, UNAVAILABLE));
        }
        Job::Hash { password, salt }
    } else {
        Job::Verify {
            password,
            stored: Zeroizing::new(argument("hash").to_string()),
        }
    };
    Begun::Started(Work {
        operation,
        job,
        policy: host.passwords.policy,
        _permit: permit,
        metrics: host.metrics.clone(),
        began,
    })
}
