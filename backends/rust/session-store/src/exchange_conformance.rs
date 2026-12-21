// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What every implementation of [`ExchangeStore`] is held to (ADR 0150, D6).
//!
//! The contract is the documentation of [`ExchangeStore`]; these functions are that documentation
//! as histories with the answers a store must give. The two stores of this crate run them
//! (`tests/every_exchange_store_keeps_one_contract.rs`), a sealing store runs them over both, and a
//! store written elsewhere runs the same functions from its own `#[test]`s, as with
//! [`crate::conformance`].
//!
//! * [`a_request_is_kept_once_under_its_identity`]: the first keep under an identity keeps its
//!   request, and every later one answers that request and writes nothing; another start, or the
//!   same start under another incarnation of the session, is another identity.
//! * [`the_requests_are_listed_a_page_at_a_time`]: every kept request is listed in the order of its
//!   identity, a page at a time.
//! * [`a_request_is_replaced_only_from_the_bytes_it_holds`]: a re-seal replaces a request's bytes
//!   and keeps its time, and only over the bytes it read.
//! * [`handles_share_the_requests`]: what one handle kept, another reads.
//! * [`a_removal_of_a_session_deletes_its_identities_requests`]: for a store that keeps the
//!   sessions too, the removal of a session deletes the requests of the sessions it names, and no
//!   other.
//!
//! Each function needs a harness whose store holds nothing when it starts.

use crate::exchanges::{ExchangeStore, Keeping, KeptIdentity, KeptRequest};
use crate::kv::Identity;
use crate::{SessionStore, Write, LATEST_MOMENT};

/// What gives the functions of this module their store.
pub trait ExchangeHarness {
    type Store: ExchangeStore;

    /// Another handle on the one store this harness holds: it sees everything every other handle
    /// wrote. For a store in a database, a connection of its own, as a second process would have.
    fn handle(&self) -> Self::Store;
}

/// The incarnation a session made again under its id holds.
const MADE_AGAIN: [u8; 16] = [7; 16];

/// The identity of start `start` of the `<invoke>` `invoke` in the session `session`, a session
/// that holds no incarnation.
fn identity<'a>(session: &'a str, invoke: &'a str, start: u64) -> Identity<'a> {
    Identity {
        session,
        incarnation: None,
        invoke,
        start,
    }
}

/// A request of `bytes` kept at `kept_ms`.
fn request(bytes: &[u8], kept_ms: u64) -> KeptRequest {
    KeptRequest {
        request: bytes.to_vec(),
        kept_ms,
    }
}

/// The request `store` keeps under `identity`.
fn kept(store: &impl ExchangeStore, identity: &Identity<'_>) -> Option<KeptRequest> {
    store
        .kept_request(identity)
        .expect("reading a kept request")
}

/// The first keep under an identity keeps its request; every later one answers it.
pub fn a_request_is_kept_once_under_its_identity(harness: &impl ExchangeHarness) {
    let store = harness.handle();
    let first = identity("s-1", "post", 1);
    assert_eq!(kept(&store, &first), None, "nothing is kept before a keep");
    assert_eq!(
        store
            .keep_request(&first, &request(b"POST /items", 1_000))
            .expect("the first start"),
        Keeping::Kept
    );
    assert_eq!(kept(&store, &first), Some(request(b"POST /items", 1_000)));
    assert_eq!(
        store
            .keep_request(&first, &request(b"POST /items with other data", 9_000))
            .expect("the start repeated"),
        Keeping::Held(request(b"POST /items", 1_000)),
        "a repeat is answered the request the first start kept"
    );
    assert_eq!(
        kept(&store, &first),
        Some(request(b"POST /items", 1_000)),
        "a repeat writes nothing"
    );
    let next = identity("s-1", "post", 2);
    assert_eq!(
        store
            .keep_request(&next, &request(b"POST /items again", 2_000))
            .expect("the next start"),
        Keeping::Kept,
        "another start is another identity"
    );
    let made_again = Identity {
        incarnation: Some(&MADE_AGAIN),
        ..first
    };
    assert_eq!(
        store
            .keep_request(&made_again, &request(b"POST /other", 3_000))
            .expect("the session made again"),
        Keeping::Kept,
        "an identity under another incarnation is another identity"
    );
    assert_eq!(kept(&store, &first), Some(request(b"POST /items", 1_000)));
    assert_eq!(
        kept(&store, &made_again),
        Some(request(b"POST /other", 3_000))
    );
}

/// Every kept request is listed in the order of its identity, a page at a time.
pub fn the_requests_are_listed_a_page_at_a_time(harness: &impl ExchangeHarness) {
    let store = harness.handle();
    let made_again = Identity {
        incarnation: Some(&MADE_AGAIN),
        ..identity("a", "x", 1)
    };
    for (n, start) in [
        identity("b", "x", 1),
        made_again,
        identity("a", "y", 1),
        identity("a", "x", 2),
        identity("a", "x", 1),
    ]
    .iter()
    .enumerate()
    {
        store
            .keep_request(start, &request(&[n as u8], n as u64))
            .expect("a keep");
    }
    let order: Vec<KeptIdentity> = [
        identity("a", "x", 1),
        identity("a", "x", 2),
        identity("a", "y", 1),
        made_again,
        identity("b", "x", 1),
    ]
    .iter()
    .map(KeptIdentity::of)
    .collect();
    let mut listed = Vec::new();
    let mut after: Option<KeptIdentity> = None;
    loop {
        let page = store
            .requests_after(after.as_ref(), 2)
            .expect("a page of requests");
        assert!(page.len() <= 2, "a page holds at most its limit");
        let Some((last, _)) = page.last() else {
            break;
        };
        after = Some(last.clone());
        listed.extend(page);
    }
    assert_eq!(
        listed.iter().map(|(of, _)| of.clone()).collect::<Vec<_>>(),
        order,
        "by session, then incarnation, none first, then invoke, then start"
    );
    assert_eq!(listed[0].1, request(&[4], 4));
    assert_eq!(listed[3].1, request(&[1], 1));
}

/// A re-seal replaces a request's bytes and keeps its time, and only over the bytes it read.
pub fn a_request_is_replaced_only_from_the_bytes_it_holds(harness: &impl ExchangeHarness) {
    let store = harness.handle();
    let first = identity("s-1", "post", 1);
    store
        .keep_request(&first, &request(b"held", 5_000))
        .expect("a keep");
    assert!(!store
        .reseal_request(&first, b"other", b"new")
        .expect("a replacement over other bytes"));
    assert_eq!(kept(&store, &first), Some(request(b"held", 5_000)));
    assert!(store
        .reseal_request(&first, b"held", b"new")
        .expect("a replacement over the bytes it read"));
    assert_eq!(
        kept(&store, &first),
        Some(request(b"new", 5_000)),
        "its time is kept"
    );
    assert!(!store
        .reseal_request(&identity("s-1", "post", 2), b"new", b"newer")
        .expect("a replacement of no request"));
}

/// What one handle kept, another reads.
pub fn handles_share_the_requests(harness: &impl ExchangeHarness) {
    let writer = harness.handle();
    let reader = harness.handle();
    let first = identity("s-1", "post", 1);
    writer
        .keep_request(&first, &request(b"POST", 1))
        .expect("a keep");
    assert_eq!(
        reader
            .keep_request(&first, &request(b"POST again", 2))
            .expect("the repeat on another handle"),
        Keeping::Held(request(b"POST", 1))
    );
}

/// The removal of a session deletes the requests of the sessions it names, in its transaction,
/// and no other; a keep deletes none.
pub fn a_removal_of_a_session_deletes_its_identities_requests<H>(harness: &H)
where
    H: ExchangeHarness,
    H::Store: SessionStore,
{
    let store = harness.handle();
    let root = identity("root-1", "post", 1);
    let child = identity("child-1", "post", 1);
    let other = identity("root-2", "post", 1);
    for start in [root, child, other] {
        store
            .keep_request(&start, &request(b"POST", 1))
            .expect("a keep under an identity");
    }
    let lease = store
        .acquire("key-1", "owner", LATEST_MOMENT, 0)
        .expect("a lease");
    let version = SessionStore::put(&store, "key-1", b"state", None, 0, lease.fence)
        .expect("the session kept");
    store
        .write(
            "key-1",
            &Write {
                sessions: &["root-1", "child-1"],
                ..Write::put(b"state again", None, version, lease.fence)
            },
        )
        .expect("a keep");
    assert!(
        kept(&store, &root).is_some(),
        "a keep of the session deletes no request"
    );
    let version = SessionStore::get(&store, "key-1")
        .expect("the session")
        .expect("held")
        .version;
    store
        .write(
            "key-1",
            &Write {
                sessions: &["root-1", "child-1"],
                ..Write::delete(version, lease.fence)
            },
        )
        .expect("the removal");
    assert_eq!(kept(&store, &root), None, "the root's");
    assert_eq!(kept(&store, &child), None, "the child's");
    assert_eq!(
        kept(&store, &other),
        Some(request(b"POST", 1)),
        "a session the removal does not name keeps its requests"
    );
}
