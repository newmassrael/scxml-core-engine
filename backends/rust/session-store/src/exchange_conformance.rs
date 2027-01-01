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
//! * [`a_call_made_for_an_entry_keeps_one_request`]: a call a follower makes for the entry of a
//!   journal is named by the entry, the follower's machine, the seam and the operation, and by
//!   nothing else (ADR 0243, D6).
//! * [`a_removal_of_a_session_deletes_its_identities_requests`]: for a store that keeps the
//!   sessions too, the removal of a session deletes the requests of the sessions it names, and no
//!   other.
//! * [`a_write_deletes_the_requests_of_the_operations_it_names`]: for a store that keeps the
//!   sessions too, a write deletes the request of each operation its session is done with, and no
//!   other.
//! * [`a_request_is_kept_only_under_the_lease_held`]: for a store that keeps the sessions too, a
//!   keep made under a lease that is not the one held on its key keeps nothing.
//! * [`a_write_that_leaves_an_entry_deletes_its_requests`]: for a store that keeps the sessions and
//!   the journal's identity, the write that leaves an entry deletes the requests its machine's calls
//!   for that entry of this store kept, and no other.
//! * [`a_result_is_kept_once_under_its_invocation`]: the first result kept under an invocation is
//!   its result, which a later keep answers, beside its request and apart from it; the results are
//!   listed and replaced as the requests are.
//! * [`what_an_invocation_keeps_holds_the_blobs_it_names`]: for a store that keeps the sessions and
//!   blobs too, the keep of a request or a result gives its invocation a grant of each blob it is
//!   said to name, in its transaction, and the write that deletes them ends the grants.
//!
//! Each function needs a harness whose store holds nothing when it starts.

use crate::blob::{invocation, named_by, GrantChange, Holder, HolderKind};
use crate::blob_conformance::keep_one;
use crate::exchanges::{
    ExchangeStore, FactIdentity, Keeping, KeepingResult, KeptIdentity, KeptRequest,
    OperationIdentity,
};
use crate::kv::Identity;
use crate::{Address, BlobStore, HeldLease, QueueStore, SessionStore, Write, LATEST_MOMENT};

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
fn identity<'a>(session: &'a str, invoke: &'a str, start: u64) -> OperationIdentity<'a> {
    OperationIdentity::Invocation(Identity {
        session,
        incarnation: None,
        invoke,
        start,
    })
}

/// [`identity`] in the session made again under its id, whose root holds [`MADE_AGAIN`].
fn made_again<'a>(session: &'a str, invoke: &'a str, start: u64) -> OperationIdentity<'a> {
    OperationIdentity::Invocation(Identity {
        session,
        incarnation: Some(&MADE_AGAIN),
        invoke,
        start,
    })
}

/// The identity of the call `create` of the seam `tracker` the machine `carrier` makes for the entry
/// at `position` of the journal of the store `store`.
fn carried<'a>(store: &'a str, position: u64, carrier: &'a str) -> FactIdentity<'a> {
    FactIdentity {
        store,
        position,
        machine: carrier,
        seam: "tracker",
        operation: "create",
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
fn kept(store: &impl ExchangeStore, identity: &OperationIdentity<'_>) -> Option<KeptRequest> {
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
            .keep_request(&first, None, &request(b"POST /items", 1_000))
            .expect("the first start"),
        Keeping::Kept
    );
    assert_eq!(kept(&store, &first), Some(request(b"POST /items", 1_000)));
    assert_eq!(
        store
            .keep_request(
                &first,
                None,
                &request(b"POST /items with other data", 9_000)
            )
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
            .keep_request(&next, None, &request(b"POST /items again", 2_000))
            .expect("the next start"),
        Keeping::Kept,
        "another start is another identity"
    );
    let made_again = made_again("s-1", "post", 1);
    assert_eq!(
        store
            .keep_request(&made_again, None, &request(b"POST /other", 3_000))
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

/// A call made for the entry of a journal is one operation whatever start of it asks, and another
/// entry, another store's entry at the position, another follower, another seam and another
/// operation are each another.
pub fn a_call_made_for_an_entry_keeps_one_request(harness: &impl ExchangeHarness) {
    let store = harness.handle();
    let first = carried("store-1", 7, "order_out");
    assert_eq!(
        store
            .keep_request(&first.into(), None, &request(b"POST /items", 1_000))
            .expect("the first start"),
        Keeping::Kept
    );
    assert_eq!(
        store
            .keep_request(
                &first.into(),
                None,
                &request(b"POST /items evaluated again", 9_000)
            )
            .expect("the document's next start"),
        Keeping::Held(request(b"POST /items", 1_000)),
        "every start for the entry sends the bytes the first sent"
    );
    let others = [
        carried("store-1", 8, "order_out"),
        carried("store-2", 7, "order_out"),
        carried("store-1", 7, "invoice_out"),
        FactIdentity {
            seam: "ledger",
            ..first
        },
        FactIdentity {
            operation: "post",
            ..first
        },
    ];
    for (n, other) in others.iter().enumerate() {
        assert_eq!(
            store
                .keep_request(&(*other).into(), None, &request(&[n as u8], n as u64))
                .expect("a start of another operation"),
            Keeping::Kept,
            "{other:?} is another operation"
        );
    }
    assert_eq!(
        kept(&store, &first.into()),
        Some(request(b"POST /items", 1_000))
    );
    for (n, other) in others.iter().enumerate() {
        assert_eq!(
            kept(&store, &(*other).into()),
            Some(request(&[n as u8], n as u64))
        );
    }
}

/// Every kept request is listed in the order of its identity, a page at a time, the invocations'
/// before the ones made for entries of a journal.
pub fn the_requests_are_listed_a_page_at_a_time(harness: &impl ExchangeHarness) {
    let store = harness.handle();
    let made_again = made_again("a", "x", 1);
    for (n, start) in [
        identity("b", "x", 1),
        made_again,
        identity("a", "y", 1),
        carried("s", 10, "a").into(),
        identity("a", "x", 2),
        identity("a", "x", 1),
        carried("s", 9, "b").into(),
        carried("s", 9, "a").into(),
    ]
    .iter()
    .enumerate()
    {
        store
            .keep_request(start, None, &request(&[n as u8], n as u64))
            .expect("a keep");
    }
    let order: Vec<KeptIdentity> = [
        identity("a", "x", 1),
        identity("a", "x", 2),
        identity("a", "y", 1),
        made_again,
        identity("b", "x", 1),
        carried("s", 9, "a").into(),
        carried("s", 9, "b").into(),
        carried("s", 10, "a").into(),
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
        "by session, then incarnation, none first, then invoke, then start, and then the \
         entries', by store, then position, then machine"
    );
    assert_eq!(listed[0].1, request(&[5], 5));
    assert_eq!(listed[3].1, request(&[1], 1));
    assert_eq!(listed[7].1, request(&[3], 3));
}

/// A re-seal replaces a request's bytes and keeps its time, and only over the bytes it read.
pub fn a_request_is_replaced_only_from_the_bytes_it_holds(harness: &impl ExchangeHarness) {
    let store = harness.handle();
    let first = identity("s-1", "post", 1);
    store
        .keep_request(&first, None, &request(b"held", 5_000))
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

    let entry = carried("store-1", 7, "order_out").into();
    store
        .keep_request(&entry, None, &request(b"held", 6_000))
        .expect("a keep for an entry");
    assert!(!store
        .reseal_request(&entry, b"other", b"new")
        .expect("a replacement over other bytes"));
    assert!(store
        .reseal_request(&entry, b"held", b"new")
        .expect("a replacement over the bytes it read"));
    assert_eq!(kept(&store, &entry), Some(request(b"new", 6_000)));
}

/// The invocation of start `start` of `put` in the session `session`.
fn put<'a>(session: &'a str, start: u64) -> Identity<'a> {
    Identity {
        session,
        incarnation: Some(&MADE_AGAIN),
        invoke: "put",
        start,
    }
}

/// The result `store` keeps under `identity`.
fn result_of(store: &impl ExchangeStore, identity: &Identity<'_>) -> Option<Vec<u8>> {
    store.kept_result(identity).expect("reading a kept result")
}

/// The first result kept under an invocation is its result, whatever a repeat comes to; it is
/// another thing than the request kept under the same identity, and is listed and replaced as that
/// one is.
pub fn a_result_is_kept_once_under_its_invocation(harness: &impl ExchangeHarness) {
    let store = harness.handle();
    let (first, second) = (put("s", 1), put("s", 2));
    assert_eq!(result_of(&store, &first), None);
    let keep = |of: &Identity<'_>, result: &[u8]| {
        store
            .keep_result(of, None, result, &[])
            .expect("the keep of a result")
    };
    assert_eq!(keep(&first, b"one"), KeepingResult::Kept);
    assert_eq!(keep(&first, b"two"), KeepingResult::Held(b"one".to_vec()));
    assert_eq!(
        result_of(&harness.handle(), &first).as_deref(),
        Some(&b"one"[..])
    );
    assert_eq!(result_of(&store, &second), None, "another start");
    let without = Identity {
        incarnation: None,
        ..first
    };
    assert_eq!(result_of(&store, &without), None, "another incarnation");
    assert_eq!(kept(&store, &first.into()), None, "it is no request");
    store
        .keep_request(&second.into(), None, &request(b"POST", 1))
        .expect("the keep of a request");
    assert_eq!(result_of(&store, &second), None, "a request is no result");

    assert_eq!(keep(&put("a", 1), b"a"), KeepingResult::Kept);
    assert_eq!(keep(&second, b"2"), KeepingResult::Kept);
    let named = |of: &Identity<'_>| KeptIdentity::of(&(*of).into());
    let mut listed = Vec::new();
    while let Some(next) = store
        .results_after(listed.last().map(|(of, _)| of), 1)
        .expect("a page of results")
        .pop()
    {
        listed.push(next);
    }
    let all = [(put("a", 1), &b"a"[..]), (first, b"one"), (second, b"2")];
    assert_eq!(
        listed,
        all.map(|(of, result)| (named(&of), result.to_vec()))
    );
    let fact = KeptIdentity::of(&carried("s", 1, "a").into());
    let past = store
        .results_after(Some(&fact), 9)
        .expect("a page past every invocation");
    assert_eq!(past, [], "a call made for an entry keeps no result");

    let reseal = |held: &[u8], result: &[u8]| {
        store
            .reseal_result(&first, held, result)
            .expect("the replacement of a result")
    };
    assert!(!reseal(b"two", b"new"));
    assert!(reseal(b"one", b"new"));
    assert_eq!(result_of(&store, &first).as_deref(), Some(&b"new"[..]));
    assert!(!store
        .reseal_result(&put("s", 3), b"", b"new")
        .expect("the replacement of none"));
}

/// An invocation holds the blobs its request and its result name from the transaction that keeps
/// each to the write that is past the invocation, and a keep that keeps nothing gives nothing.
pub fn what_an_invocation_keeps_holds_the_blobs_it_names<H>(harness: &H)
where
    H: ExchangeHarness,
    H::Store: SessionStore + BlobStore,
{
    const SENT: Address = [0x51; 32];
    const MADE: Address = [0x52; 32];
    const NEVER: Address = [0x53; 32];
    let store = harness.handle();
    let uploader = Holder {
        kind: HolderKind::Upload,
        id: "u",
    };
    let upload = |address: &Address| keep_one(&store, address, uploader, &named_by(address));
    // The grant of whoever uploaded ends: what is kept is what the invocations hold.
    let let_go = || {
        let end = GrantChange::EndAll { holder: uploader };
        assert!(store.change_grants(&[end]).expect("the end of an upload"));
    };
    let holds = |of: &Identity<'_>| -> Vec<Address> {
        let holder = Holder {
            kind: HolderKind::Invocation,
            id: &invocation(of),
        };
        let held = store.blob_grants_of(holder).expect("the grants");
        let mut held: Vec<Address> = held.iter().map(|row| row.address).collect();
        held.sort_unstable();
        held
    };
    let lost = store.acquire("k", "p1", 10, 0).expect("a lease").fence;
    let held = store
        .acquire("k", "p2", LATEST_MOMENT, 10)
        .expect("the lease taken over")
        .fence;
    let under = |fence| Some(HeldLease { key: "k", fence });
    let (first, second) = (put("s", 1), put("s", 2));

    upload(&SENT);
    upload(&MADE);
    let asked = request(b"POST", 1);
    for (answer, fence) in [(Keeping::Superseded, lost), (Keeping::Kept, held)] {
        let keeping = store.keep_request_holding(&first, under(fence), &asked, &[SENT]);
        assert_eq!(keeping.expect("the keep of a request"), answer);
        let given = if fence == held {
            vec![SENT]
        } else {
            Vec::new()
        };
        assert_eq!(holds(&first), given);
    }
    let again = store.keep_request_holding(&first, under(held), &request(b"other", 2), &[MADE]);
    assert_eq!(again.expect("a repeat"), Keeping::Held(asked));
    assert_eq!(holds(&first), [SENT], "what a repeat names is nobody's");

    for (answer, fence) in [
        (KeepingResult::Superseded, lost),
        (KeepingResult::Kept, held),
    ] {
        let keeping = store.keep_result(&first, under(fence), b"made", &[MADE]);
        assert_eq!(keeping.expect("the keep of a result"), answer);
    }
    let again = store.keep_result(&first, under(held), b"other", &[NEVER]);
    assert_eq!(
        again.expect("a repeat"),
        KeepingResult::Held(b"made".to_vec())
    );
    assert_eq!(holds(&first), [SENT, MADE]);
    let gone = store.keep_result(&second, under(held), b"gone", &[NEVER]);
    assert!(gone.is_err(), "a blob the store does not keep");
    assert_eq!(result_of(&store, &second), None, "refused whole");
    let gone = store.keep_request_holding(&second, under(held), &request(b"POST", 1), &[NEVER]);
    assert!(gone.is_err(), "a blob the store does not keep");
    assert_eq!(kept(&store, &second.into()), None, "refused whole");

    let keeping = store.keep_result(&second, under(held), b"second", &[MADE]);
    assert_eq!(keeping.expect("the second's"), KeepingResult::Kept);
    let_go();
    let version = store
        .write(
            "k",
            &Write {
                over: &[KeptIdentity::of(&first.into())],
                ..Write::put(b"past the first", None, 0, held)
            },
        )
        .expect("the write past the first")
        .version;
    assert_eq!(result_of(&store, &first), None);
    assert_eq!(kept(&store, &first.into()), None);
    assert_eq!(holds(&first), [] as [Address; 0]);
    assert_eq!(holds(&second), [MADE], "the second goes on");
    while store.sweep_blobs(10, 9).expect("a sweep") {}
    let left = store.blobs_after(None, 9).expect("the blobs");
    assert_eq!(
        left.iter().map(|row| row.address).collect::<Vec<_>>(),
        [MADE],
        "what nobody holds is collected"
    );

    let elsewhere = put("another", 1);
    let keeping = store.keep_result(&elsewhere, None, b"another's", &[MADE]);
    assert_eq!(keeping.expect("another session's"), KeepingResult::Kept);
    store
        .write(
            "k",
            &Write {
                sessions: &["s"],
                ..Write::delete(version, held)
            },
        )
        .expect("the removal");
    assert_eq!(result_of(&store, &second), None);
    assert_eq!(holds(&second), [] as [Address; 0]);
    assert_eq!(holds(&elsewhere), [MADE], "another session's");
}

/// What one handle kept, another reads.
pub fn handles_share_the_requests(harness: &impl ExchangeHarness) {
    let writer = harness.handle();
    let reader = harness.handle();
    let first = identity("s-1", "post", 1);
    writer
        .keep_request(&first, None, &request(b"POST", 1))
        .expect("a keep");
    assert_eq!(
        reader
            .keep_request(&first, None, &request(b"POST again", 2))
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
            .keep_request(&start, None, &request(b"POST", 1))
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

/// The write that leaves an entry of the journal deletes the requests the calls its machine made
/// for that entry kept, in its transaction, whether it keeps the session or removes it; the calls
/// for another entry, of another machine and for another store's entry at the position keep theirs.
pub fn a_write_that_leaves_an_entry_deletes_its_requests<H>(harness: &H)
where
    H: ExchangeHarness,
    H::Store: SessionStore + QueueStore,
{
    let store = harness.handle();
    let own = QueueStore::identity(&store).expect("the store's identity");
    let machine = SessionStore::machine(&store).to_string();
    let left = carried(&own, 7, &machine);
    let posted = FactIdentity {
        operation: "post",
        ..left
    };
    let next = carried(&own, 8, &machine);
    let of_another = carried(&own, 7, "another-follower");
    let elsewhere = carried("another-store", 7, &machine);
    for call in [left, posted, next, of_another, elsewhere] {
        store
            .keep_request(&call.into(), None, &request(b"POST", 1))
            .expect("a keep for an entry");
    }
    let lease = store
        .acquire("key-1", "owner", LATEST_MOMENT, 0)
        .expect("a lease");
    let version = SessionStore::put(&store, "key-1", b"state", None, 0, lease.fence)
        .expect("the session kept");
    assert!(
        kept(&store, &left.into()).is_some(),
        "a write that leaves no entry deletes no request"
    );
    store
        .write(
            "key-1",
            &Write {
                left: &[7],
                ..Write::put(b"state again", None, version, lease.fence)
            },
        )
        .expect("the write that takes the next entry");
    assert_eq!(kept(&store, &left.into()), None, "the entry left");
    assert_eq!(kept(&store, &posted.into()), None, "its other call");
    for other in [next, of_another, elsewhere] {
        assert_eq!(
            kept(&store, &other.into()),
            Some(request(b"POST", 1)),
            "{other:?} was not left"
        );
    }
    let version = SessionStore::get(&store, "key-1")
        .expect("the session")
        .expect("held")
        .version;
    store
        .write(
            "key-1",
            &Write {
                left: &[8],
                ..Write::delete(version, lease.fence)
            },
        )
        .expect("the removal");
    assert_eq!(kept(&store, &next.into()), None, "the last entry it took");
    assert!(kept(&store, &of_another.into()).is_some());
}

/// A write deletes the request of each operation it names, in its transaction, whether it keeps the
/// session or removes it, and no other's.
pub fn a_write_deletes_the_requests_of_the_operations_it_names<H>(harness: &H)
where
    H: ExchangeHarness,
    H::Store: SessionStore,
{
    let store = harness.handle();
    let ended = identity("root-1", "post", 1);
    let of_a_child = made_again("root-1.on.1.child", "post", 1);
    let carried_out = carried("store-1", 7, "order_out").into();
    let running = identity("root-1", "post", 2);
    let another_call = carried("store-1", 8, "order_out").into();
    let last = [running, another_call];
    for operation in [ended, of_a_child, carried_out, running, another_call] {
        store
            .keep_request(&operation, None, &request(b"POST", 1))
            .expect("a keep under an identity");
    }
    let lease = store
        .acquire("key-1", "owner", LATEST_MOMENT, 0)
        .expect("a lease");
    let version = store
        .write(
            "key-1",
            &Write {
                over: &[ended, of_a_child, carried_out].map(|of| KeptIdentity::of(&of)),
                ..Write::put(b"state", None, 0, lease.fence)
            },
        )
        .expect("the write that keeps what the operations came to")
        .version;
    for operation in [ended, of_a_child, carried_out] {
        assert_eq!(kept(&store, &operation), None, "{operation:?} is over");
    }
    for operation in last {
        assert_eq!(
            kept(&store, &operation),
            Some(request(b"POST", 1)),
            "{operation:?} was not named"
        );
    }
    let stale = store.write(
        "key-1",
        &Write {
            over: &last.map(|of| KeptIdentity::of(&of)),
            ..Write::put(b"state", None, version + 1, lease.fence)
        },
    );
    assert!(stale.is_err(), "a write from another version");
    for operation in last {
        assert!(
            kept(&store, &operation).is_some(),
            "a write that was refused deletes nothing"
        );
    }
    store
        .write(
            "key-1",
            &Write {
                over: &last.map(|of| KeptIdentity::of(&of)),
                ..Write::delete(version, lease.fence)
            },
        )
        .expect("the removal");
    for operation in last {
        assert_eq!(kept(&store, &operation), None, "{operation:?} is over");
    }
}

/// A keep made under a lease is refused, keeping nothing and saying nothing of what is kept, once
/// the lease is not the one held on its key: superseded by another, or given up. A process that
/// lost its session does not keep a request again that the session's holder deleted.
pub fn a_request_is_kept_only_under_the_lease_held<H>(harness: &H)
where
    H: ExchangeHarness,
    H::Store: SessionStore,
{
    let store = harness.handle();
    let first = identity("root-1", "post", 1);
    let next = identity("root-1", "post", 2);
    let under = |fence| {
        Some(HeldLease {
            key: "key-1",
            fence,
        })
    };
    assert_eq!(
        store
            .keep_request(&first, under(1), &request(b"POST", 1))
            .expect("a keep under a lease never granted"),
        Keeping::Superseded
    );
    let lost = store.acquire("key-1", "p1", 10, 0).expect("a lease").fence;
    let held = store
        .acquire("key-1", "p2", LATEST_MOMENT, 10)
        .expect("the lease that ran out, taken over")
        .fence;
    let elsewhere = store
        .acquire("key-2", "p1", LATEST_MOMENT, 10)
        .expect("a lease on another key")
        .fence;
    for fence in [lost, elsewhere] {
        assert_eq!(
            store
                .keep_request(&first, under(fence), &request(b"POST", 1))
                .expect("a keep under a lease that is not the key's"),
            Keeping::Superseded
        );
    }
    assert_eq!(kept(&store, &first), None, "nothing was kept");
    assert_eq!(
        store
            .keep_request(&first, under(held), &request(b"POST", 1))
            .expect("a keep under the lease held"),
        Keeping::Kept
    );
    assert_eq!(
        store
            .keep_request(&first, under(held), &request(b"POST again", 2))
            .expect("a repeat under the lease held"),
        Keeping::Held(request(b"POST", 1))
    );
    assert_eq!(
        store
            .keep_request(&first, under(lost), &request(b"POST again", 2))
            .expect("a repeat under the lease lost"),
        Keeping::Superseded,
        "a holder that is gone is told to send nothing"
    );
    store.release("key-1", held).expect("the lease given up");
    assert_eq!(
        store
            .keep_request(&next, under(held), &request(b"POST", 1))
            .expect("a keep under a lease given up"),
        Keeping::Superseded
    );
    assert_eq!(kept(&store, &next), None);
}
