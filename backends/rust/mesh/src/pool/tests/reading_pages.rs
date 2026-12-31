// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A request deploy.yaml's `readable:` lists is answered with a page of what its session's machine
//! holds, from a state the store keeps, and leaves nothing behind (docs/adr/0194, D7); one that
//! waits for a position holds back what its own sender sent after it alone (docs/adr/0194, A7). One
//! of a key nobody began a session of begins none (docs/adr/0194, item 46).
//! The machine is the decider of module `reading`, whose page is how many facts it took in; the
//! page a generated machine reads is held by `a_request_is_answered_with_a_page_of_a_view` of the
//! Rust tests' package.

use super::failing::HalfDown;
use super::reading::{ask, decided, deciders, deciders_machine, follow_all, say, Deciders, COUNT};
use super::*;
use crate::peers::Readable;

/// The deciders, bound to the instances of `phone`, two reads of one of which may wait at once.
/// One instance of it is all a session binds, and one session is all the pool holds in memory.
fn read_deciders() -> Machine {
    let deciders = deciders_machine(Some("after"), 16);
    Machine {
        open_peers: TRANSPORT_ROOMS.open_peers,
        sessions: deciders.sessions.map(|sessions| Sessions {
            readable: &[Readable {
                event: COUNT,
                audience: &["phone"],
                waiting_reads: Some(2),
            }],
            max_live: 1,
            ..sessions
        }),
        ..deciders
    }
}

/// A pool of the deciders and who asks it.
struct Reads {
    /// The store the deciders share with the machine they follow.
    shared: MemoryStore,
    store: Arc<HalfDown>,
    pool: Pool<Deciders, Wire, Clock>,
    wire: Wire,
    recording: Arc<Recording>,
    clock: Clock,
}

impl Reads {
    /// The deciders following a journal that holds two facts of the room r1, at 1 and 2, none of
    /// which they read yet.
    fn new() -> Self {
        let (shared, clock) = (MemoryStore::new(), Clock::new());
        say(&shared, &clock, 1, &[("r1", "a"), ("r1", "b")]);
        let store = Arc::new(HalfDown {
            inner: shared.of_machine("deciders"),
            ..HalfDown::default()
        });
        let (wire, recording) = (Wire::default(), Arc::new(Recording::new()));
        let pool = Pool::new(
            read_deciders(),
            PoolConfig {
                owner: "p1".to_string(),
                lease_ttl_ms: LEASE_TTL_MS,
                renew_every_ms: 3_000,
            },
            Deciders,
            PoolStores::of(Arc::clone(&store)).journal().members(),
            wire.clone(),
            clock.clone(),
            recording.clone(),
        )
        .unwrap_or_else(|error| panic!("a pooled machine: {error:?}"));
        Self {
            shared,
            store,
            pool,
            wire,
            recording,
            clock,
        }
    }

    /// Have the client begin the decider of the room r1, which has taken in no fact then.
    fn begin(&self) {
        let key = self.pool.receive("client", ask(r#"{"room":"r1"}"#, 90));
        self.pool.run(&key.expect("placed in a session"));
        assert_eq!(decided(&self.shared, "r1"), [0]);
    }

    /// Hand the pool `bytes`, which the instance `instance` sent under the incarnation
    /// `made_under` while the store held its member under `current`: the session to run, when it was
    /// placed in one.
    fn post(
        &self,
        instance: &str,
        made_under: u64,
        current: u64,
        bytes: Vec<u8>,
    ) -> (Option<String>, Receipt) {
        let standing = Standing {
            incarnation: current,
            mark: 1,
            behind: None,
        };
        let peer = alloc::format!("phone/{instance}");
        self.pool.receive_member(&peer, made_under, standing, bytes)
    }

    /// [`Self::post`], and run the session named.
    fn hand(&self, instance: &str, made_under: u64, current: u64, bytes: Vec<u8>) -> Receipt {
        let (key, receipt) = self.post(instance, made_under, current, bytes);
        if let Some(key) = key {
            self.pool.run(&key);
        }
        receipt
    }

    /// The `n`th envelope of the instance `instance`: a request for the page with `data`.
    fn read(&self, instance: &str, data: &str, n: u32) -> Receipt {
        self.hand(instance, 1, 1, sent_by(instance, COUNT, data, n, true))
    }

    /// What the instances are told once the exchange that carried `receipts` is acknowledged, each
    /// the sender told, the number of its request, the status, and the page or the reason.
    fn told(&self, receipts: &[Receipt]) -> Vec<(String, u32, RpcStatus, String)> {
        assert_eq!(self.pool.acknowledge(receipts), Acknowledgement::Given);
        self.sent()
    }

    fn sent(&self) -> Vec<(String, u32, RpcStatus, String)> {
        self.wire
            .take()
            .into_iter()
            .map(|sent| {
                assert_eq!(sent.pattern, PatternKind::RpcReply);
                assert_eq!(sent.event, "service.response.count");
                let number = sent.wire_id.and_then(|id| id.last_chunk::<4>().copied());
                (
                    sent.peer,
                    u32::from_be_bytes(number.expect("an answer names its request")),
                    sent.status.expect("an answer has a status"),
                    sent.reason.unwrap_or(sent.data),
                )
            })
            .collect()
    }

    /// The number the store gives next, of the one counter it numbers versions and leases by.
    fn numbered(&self) -> u64 {
        let store = self.shared.of_machine("deciders");
        let lease = store.acquire("probe", "a test", 1, 0).expect("nobody's");
        store.release("probe", lease.fence).expect("held");
        lease.fence
    }

    /// The events of what the pool dropped, each with its key, since it was last asked.
    fn dropped(&self) -> Vec<(String, String)> {
        let errors = self.pool.take_errors().into_iter();
        errors
            .filter_map(|error| match error {
                PoolError::Dropped { key, event, .. } => Some((key, event)),
                _ => None,
            })
            .collect()
    }

    /// The version of the room r1 the store keeps.
    fn version(&self) -> u64 {
        let kept = self.shared.of_machine("deciders").get("r1");
        kept.expect("read").expect("a decider saved").version
    }
}

/// What the instance `instance` is told for its request `n` of a key nobody began a session of.
fn no_session(instance: &str, n: u32) -> (String, u32, RpcStatus, String) {
    let peer = alloc::format!("phone/{instance}");
    (peer, n, RpcStatus::NotFound, "no-session".to_string())
}

/// The page `taken` facts make, told the instance `instance` for its request `n`.
fn page(instance: &str, n: u32, taken: u32) -> (String, u32, RpcStatus, String) {
    let peer = alloc::format!("phone/{instance}");
    let page = alloc::format!(r#"{{"taken":{taken}}}"#);
    (peer, n, RpcStatus::Ok, page)
}

/// D7 and item 40: each request is answered with the page of the state it finds, and leaves nothing
/// of itself: the store writes nothing, no instance is bound, so that more ask than a session binds,
/// and one carried twice is answered twice. Red if a read is handed the session's endpoint, whose
/// checkpoint then holds it, and which binds one instance and answers a repeat out of its cache; or
/// if it is handed the machine as an event.
#[test]
fn a_read_is_answered_with_the_page_and_leaves_nothing() {
    let reads = Reads::new();
    follow_all(&reads.pool);
    let version = reads.version();
    for (instance, n) in [("a1", 1), ("a2", 2), ("a1", 1)] {
        let receipt = reads.read(instance, r#"{"room":"r1","limit":3}"#, n);
        assert_eq!(receipt.fate(), Fate::Answered);
        assert!(reads.wire.take().is_empty(), "told with its exchange");
        assert_eq!(reads.told(&[receipt]), [page(instance, n, 2)]);
    }
    assert_eq!(reads.version(), version, "a read is no reason for a write");
    assert!(decided(&reads.shared, "r1").is_empty());
    assert!(reads.pool.take_errors().is_empty());
}

/// Item 41: a read of a session whose last run the store did not keep is lost to its sender, who
/// carries it again, and is answered once the store holds what its page shows. Red if the page of a
/// state no store holds is told, or if the read stays with a session that did not answer it; or if
/// what carried it is acknowledged for the rest, as one no session took in is left out of it
/// (docs/adr/0248, D5), since the store that kept nothing of the run may keep nothing of theirs.
#[test]
fn a_read_is_answered_from_a_state_the_store_holds() {
    let reads = Reads::new();
    follow_all(&reads.pool);
    say(&reads.shared, &reads.clock, 3, &[("r1", "c")]);
    reads.store.unsaved.store(true, Ordering::SeqCst);
    for key in reads.pool.follow() {
        reads.pool.run(&key);
    }
    reads.dropped();
    let lost = reads.read("a1", r#"{"room":"r1"}"#, 1);
    assert_eq!(lost.fate(), Fate::Lost);
    assert_eq!(
        reads.pool.acknowledge_in_part(&[lost]),
        (Acknowledgement::Withheld, Vec::new())
    );
    assert_eq!(reads.dropped(), [("r1".to_string(), COUNT.to_string())]);

    reads.store.unsaved.store(false, Ordering::SeqCst);
    let read = reads.read("a1", r#"{"room":"r1"}"#, 1);
    assert_eq!(reads.told(&[read]), [page("a1", 1, 3)]);
}

/// Item 46: a read of a key nobody began a session of is answered that there is none, and a
/// thousand of them, each of a key of its own, leave the pool and the store as they were: no session
/// is made, none is put out of memory for one, and the store has given no lease and no version. Red
/// if a read begins a session, or is put in the table, where it takes the one place there is.
#[test]
fn a_read_of_a_key_nobody_began_is_told_so_and_leaves_nothing() {
    let reads = Reads::new();
    follow_all(&reads.pool);
    let numbered = reads.numbered();
    let kept = reads.shared.of_machine("deciders");
    let sessions = kept.indexed_after(None, 8).expect("listed");
    for n in 0..1_000 {
        let data = alloc::format!(r#"{{"room":"none{n}"}}"#);
        let read = reads.read("a1", &data, n);
        assert_eq!(read.fate(), Fate::Answered);
        assert_eq!(reads.told(&[read]), [no_session("a1", n)]);
    }
    // Where nobody reads the receipt it is told at once.
    let bytes = sent_by("a1", COUNT, r#"{"room":"none"}"#, 1_000, true);
    assert_eq!(reads.pool.receive("phone/a1", bytes), None);
    assert_eq!(reads.sent(), [no_session("a1", 1_000)]);
    assert!(reads.pool.is_live("r1"), "no session made room for one");
    assert_eq!(hold(&reads.pool.table).len(), 1);
    assert_eq!(kept.indexed_after(None, 8).expect("listed"), sessions);
    assert_eq!(reads.numbered(), numbered + 1, "the store wrote nothing");
    assert!(reads.pool.take_errors().is_empty());
}

/// Item 46: a read that comes while another request is still to begin its session waits behind that
/// one, and is answered from what the store then holds. Red if it is told that there is no session,
/// or is answered before the first write is kept.
#[test]
fn a_read_behind_the_request_that_begins_its_session_is_answered_from_what_is_kept() {
    let reads = Reads::new();
    let first = sent_by("a1", "ask", r#"{"room":"r1"}"#, 1, false);
    let (key, first) = reads.post("a1", 1, 1, first);
    let read = sent_by("a1", COUNT, r#"{"room":"r1"}"#, 2, true);
    let (_, read) = reads.post("a1", 1, 1, read);
    assert_eq!([&first, &read].map(Receipt::fate), [Fate::Pending; 2]);
    let kept = reads.shared.of_machine("deciders");
    assert!(kept.get("r1").expect("read").is_none());
    reads.pool.run(&key.expect("placed in a session"));
    assert_eq!(decided(&reads.shared, "r1"), [0]);
    assert_eq!(reads.told(&[first, read]), [page("a1", 2, 0)]);
}

/// Item 46: a read at a position the pool's reader has not passed, of a key the store holds no
/// session of, is lost to its sender, who carries it again, since an entry through that position may
/// begin the session; once the reader has passed it the page shows the entry, or there is no
/// session. Red if it is told that there is none before that, or takes a place in the table, which
/// the entry it waits for may need.
#[test]
fn a_read_of_what_an_entry_may_yet_begin_is_carried_again() {
    let reads = Reads::new();
    let asked = [("r1", 1), ("r2", 2)];
    let read = |(room, n): (&str, u32)| {
        reads.read("a1", &alloc::format!(r#"{{"room":"{room}","after":2}}"#), n)
    };
    assert_eq!(asked.map(read).map(|read| read.fate()), [Fate::Lost; 2]);
    assert_eq!(
        reads.dropped(),
        asked.map(|(room, _)| (room.to_string(), COUNT.to_string()))
    );
    assert!(hold(&reads.pool.table).is_empty());
    assert!(reads.sent().is_empty());

    follow_all(&reads.pool);
    assert_eq!(
        reads.told(&asked.map(read)),
        [page("a1", 1, 2), no_session("a1", 2)]
    );
}

/// Item 46: a session that ends in another process after a read was placed in it and before it runs
/// is begun again by nothing the read is: the read is told that there is none, one at a position
/// not passed is carried again, and the key leaves the table. Red if the run begins a session for
/// what waits in its inbox.
#[test]
fn a_read_whose_session_ended_before_its_run_begins_none() {
    let reads = Reads::new();
    let (other, _) = deciders(
        deciders_machine(Some("after"), 16),
        &reads.shared,
        &reads.clock,
    );
    follow_all(&other);
    let report = other.stop_while(&no_deadline);
    assert!(report.not_saved.is_empty());

    let read = |instance: &str, data: &str, n| {
        let (key, receipt) = reads.post(instance, 1, 1, sent_by(instance, COUNT, data, n, true));
        assert_eq!(key.as_deref(), Some("r1"), "the store holds it");
        receipt
    };
    let now = read("a1", r#"{"room":"r1"}"#, 1);
    let later = read("a2", r#"{"room":"r1","after":2}"#, 2);
    let kept = reads.shared.of_machine("deciders");
    let lease = kept.acquire("r1", "p2", 1, 0).expect("given back");
    kept.write("r1", &Write::delete(reads.version(), lease.fence))
        .expect("its last write");
    kept.release("r1", lease.fence).expect("held");

    reads.pool.run("r1");
    assert_eq!(reads.told(&[now]), [no_session("a1", 1)]);
    assert_eq!(later.fate(), Fate::Lost);
    assert_eq!(reads.dropped(), [("r1".to_string(), COUNT.to_string())]);
    assert!(kept.get("r1").expect("read").is_none());
    assert!(hold(&reads.pool.table).is_empty());
}

/// A7: a read waits until the pool's reader has passed the position it carries, and is answered on
/// what the session took in through it. What the same instance sent after it waits behind it, a read
/// and an envelope alike; what any other sender sent passes both. Red if a read that waits holds back
/// the others' input as an envelope that waits does, or lets its own sender's pass.
#[test]
fn a_read_that_waits_holds_back_its_own_sender_alone() {
    let reads = Reads::new();
    reads.begin();
    let waits = reads.read("a1", r#"{"room":"r1","after":2}"#, 1);
    let behind = reads.read("a1", r#"{"room":"r1"}"#, 2);
    let event = sent_by("a1", "ask", r#"{"room":"r1"}"#, 3, false);
    let asked = reads.hand("a1", 1, 1, event);
    let other = reads.read("a2", r#"{"room":"r1"}"#, 4);
    assert_eq!(
        [&waits, &behind, &asked].map(Receipt::fate),
        [Fate::Pending; 3]
    );
    assert_eq!(reads.told(&[other]), [page("a2", 4, 0)]);
    let key = reads.pool.receive("client", ask(r#"{"room":"r1"}"#, 5));
    reads.pool.run(&key.expect("placed in a session"));
    assert_eq!(
        decided(&reads.shared, "r1"),
        [0, 0],
        "the client's passes them"
    );

    follow_all(&reads.pool);
    assert_eq!(
        reads.told(&[waits, behind, asked]),
        [page("a1", 1, 2), page("a1", 2, 2)]
    );
    assert_eq!(decided(&reads.shared, "r1"), [0, 0, 2]);
    assert!(reads.pool.take_errors().is_empty());
}

/// A7: an envelope that waits holds back a read behind it, as it holds back every later envelope.
/// Red if the read passes it: its sender then reads a state its own envelope is not in.
#[test]
fn a_read_waits_behind_an_envelope_that_waits() {
    let reads = Reads::new();
    let event = sent_by("a1", "ask", r#"{"room":"r1","after":2}"#, 1, false);
    let asked = reads.hand("a1", 1, 1, event);
    let read = reads.read("a1", r#"{"room":"r1"}"#, 2);
    assert_eq!([&asked, &read].map(Receipt::fate), [Fate::Pending; 2]);
    follow_all(&reads.pool);
    assert_eq!(reads.told(&[asked, read]), [page("a1", 2, 2)]);
}

/// A7: `waiting_reads` reads of one instance wait at once, the next is shed as `reads-waiting`, lost
/// where its host reads the receipt and answered `Unavailable` where none does, and another
/// instance's still wait; once they are answered the instance may ask again. Red if the bound counts
/// every sender's reads together, if it counts a read that does not wait, or if it is not held.
#[test]
fn a_read_past_the_waiting_reads_of_its_instance_is_shed() {
    let reads = Reads::new();
    reads.begin();
    let data = r#"{"room":"r1","after":2}"#;
    let mut waiting: Vec<Receipt> = (1..=2).map(|n| reads.read("a1", data, n)).collect();
    assert_eq!(reads.read("a1", data, 3).fate(), Fate::Lost);
    let bytes = sent_by("a1", COUNT, data, 4, true);
    assert_eq!(reads.pool.receive("phone/a1", bytes), None);
    let [(peer, 4, RpcStatus::Unavailable, reason)] = &reads.sent()[..] else {
        panic!("the one that nobody carries again is answered");
    };
    assert_eq!(
        (peer.as_str(), reason.as_str()),
        ("phone/a1", "reads-waiting")
    );
    let shed = Counter::PoolSheds {
        reason: PoolShed::WaitingReads,
    };
    assert_eq!(reads.recording.counted(shed), 2);
    let errors = reads.pool.take_errors();
    assert!(
        matches!(
            errors.as_slice(),
            [PoolError::Shed { key, event, reason }]
                if key == "r1" && event == COUNT && reason == "reads-waiting"
        ),
        "{errors:?}"
    );
    waiting.push(reads.read("a2", data, 5));
    assert!(waiting.iter().all(|read| read.fate() == Fate::Pending));

    follow_all(&reads.pool);
    assert_eq!(
        reads.told(&waiting),
        [page("a1", 1, 2), page("a1", 2, 2), page("a2", 5, 2)]
    );
    for n in 6..=9 {
        let read = reads.read("a1", data, n);
        assert_eq!(read.fate(), Fate::Answered, "its position is passed");
    }
    assert_eq!(reads.recording.counted(shed), 2);
}

/// Who may not read, and what is no request for a page, is told so and reads nothing: a peer the
/// audience does not list, data the machine refuses, with the place in it, an envelope that names
/// another instance than its link does, and one made under an incarnation that ended. Red if the
/// pool answers a page to any of them.
#[test]
fn a_read_that_is_not_to_be_answered_is_refused() {
    let reads = Reads::new();
    follow_all(&reads.pool);
    let asked = from_client(COUNT, r#"{"room":"r1"}"#, 1, true);
    let (key, receipt) = reads.pool.receive_with_receipt("client", asked);
    assert_eq!(key, None);
    let unlisted = &reads.told(&[receipt])[..];
    assert!(
        matches!(unlisted, [(peer, 1, RpcStatus::Unimplemented, _)] if peer == "client"),
        "{unlisted:?}"
    );

    let malformed = reads.read("a1", r#"{"room":"r1","limit":"3"}"#, 2);
    assert_eq!(
        reads.told(&[malformed]),
        [(
            "phone/a1".to_string(),
            2,
            RpcStatus::InvalidArgument,
            "/limit is no number".to_string()
        )]
    );
    assert!(reads.pool.take_errors().is_empty());

    let forged = sent_by("a2", COUNT, r#"{"room":"r1"}"#, 3, true);
    let forged = reads.hand("a1", 1, 1, forged);
    assert_eq!(forged.fate(), Fate::Settled);
    let errors = reads.pool.take_errors();
    assert!(
        matches!(
            errors.as_slice(),
            [PoolError::Endpoint { error: RouterError::SourceNotLink { peer, .. }, .. }]
                if peer == "phone/a1"
        ),
        "{errors:?}"
    );

    let late = sent_by("a1", COUNT, r#"{"room":"r1"}"#, 4, true);
    let late = reads.hand("a1", 1, 2, late);
    assert_eq!(late.fate(), Fate::Fenced { current: 2 });
    assert!(reads.sent().is_empty(), "neither is told anything");
}
