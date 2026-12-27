// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! An address a session kept is good for whom it was given for, and for nobody else
//! (docs/adr/0116, "Amendment of 2026-12-28"): a send to it once another person stands at the
//! instance is kept for nobody, whatever the session was told, and the session hears of it.

use super::*;
use crate::addressed::NOT_KEPT;
use crate::peers::{Members, PersonProof};
use sce_rust_runtime::helpers::send::{address_of_instance, GivenFor};
use sce_rust_session_store::{Admission, Behind, Delegation, Exchange, Person, PersonTag, Terms};

/// The terms the members stand under: longer than any test takes.
const TERMS: Terms = Terms {
    lease_ms: 600_000,
    provisional_ms: 600_000,
    max_members: 8,
    proof_required: false,
};

/// The open machine `phone` where its instances act for persons.
const PERSONS: Members = Members {
    person: Some(PersonProof::Accepted),
    ..PHONE.members
};

/// The rooms, bound to the instances of `phone`, who act for persons.
const ROOMS_OF_PERSONS: Machine = Machine {
    open_peers: &[OpenPeer {
        members: PERSONS,
        ..PHONE
    }],
    ..ROOMS
};

/// [`ROOMS_OF_PERSONS`] under a `transport` receipt.
const TRANSPORT_ROOMS_OF_PERSONS: Machine = Machine {
    open_peers: &[OpenPeer {
        members: PERSONS,
        ..TRANSPORT_ROOMS.open_peers[0]
    }],
    ..ROOMS
};

/// The tag the edge of these tests gives the person `subject` of `phone/a1`.
fn tag_of(subject: &str) -> PersonTag {
    let mut tag = [0; PersonTag::BYTES];
    for (byte, of) in tag.iter_mut().zip(subject.bytes()) {
        *byte = of;
    }
    PersonTag(tag)
}

/// What an edge reads of who stands under `incarnation`: the person `subject`, or nobody.
fn stands(incarnation: u64, subject: Option<&str>) -> Standing {
    Standing {
        behind: Some(subject.map_or(Behind::Nobody, |subject| Behind::Person(tag_of(subject)))),
        ..standing(incarnation)
    }
}

/// How long after it was asked for a room sends a reminder.
const LATER_MS: u64 = 5_000;

/// The incarnation `phone/a1` stands under in `store` once it joined by `nonce` for the person
/// `subject`, or for nobody.
fn signed_in(store: &MemoryStore, clock: &Clock, nonce: &str, subject: Option<&str>) -> u64 {
    let now = clock.at();
    let offered = store
        .offer("phone/a1", nonce, TERMS.provisional_ms, now)
        .expect("a join is answered");
    let delegation = subject.map(|subject| Delegation {
        person: Person {
            issuer: "https://login.example".to_string(),
            subject: subject.to_string(),
            proved_ms: now,
            method: "pwd".to_string(),
        },
        until_ms: now + TERMS.lease_ms,
        sealed: Vec::new(),
        tag: Some(tag_of(subject)),
    });
    let confirming = Exchange {
        incarnation: offered.incarnation,
        mark: 1,
        credential: None,
        delegation: delegation.as_ref(),
    };
    let admitted = store
        .admit_as("phone/a1", &confirming, TERMS, now)
        .expect("an offer is judged");
    assert!(
        matches!(admitted, Admission::Confirmed { .. }),
        "{admitted:?}"
    );
    offered.incarnation
}

/// The envelope by which `phone/a1` has r1 keep the address it came from, and send to it
/// [`LATER_MS`] later.
fn remind(number: u32) -> Vec<u8> {
    let data = alloc::format!(r#"{{"room":"r1","after_ms":{LATER_MS}}}"#);
    sent_by("a1", "remind", &data, number, false)
}

/// r1 takes in [`remind`] from whoever is `standing` at `phone/a1`.
fn asked_by(pool: &Pool<Rooms, Wire, Clock>, standing: Standing) {
    let (key, taken) = pool.receive_member("phone/a1", standing.incarnation, standing, remind(1));
    pool.run(key.as_deref().expect("placed"));
    assert_eq!(taken.fate(), Fate::Settled, "{:?}", pool.take_errors());
}

/// The reminder r1 kept comes due, and is sent.
fn comes_due(pool: &Pool<Rooms, Wire, Clock>, clock: &Clock) {
    clock.advance(LATER_MS);
    for key in pool.due() {
        pool.run(&key);
    }
}

/// How often r1 was told that what it sent did not arrive.
fn told(probe: &Probe) -> usize {
    let unhandled = lock(&probe.unhandled);
    assert!(
        unhandled.iter().all(|event| event == "error.communication"),
        "{unhandled:?}"
    );
    unhandled.len()
}

/// Alice asks r1 for a reminder and signs out; bob signs in at the same device, and r1 is told that
/// the device was confirmed again. The reminder, sent to the address alice's event gave r1, is kept
/// in no outbox of bob's. Red if an address says only which device it is of: the reminder is then
/// written for the incarnation that stands, and bob reads it.
#[test]
fn a_kept_address_reaches_nobody_who_signs_in_after() {
    let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
    let (pool, _wire) = open_pool_of(ROOMS_OF_PERSONS, &store, &clock, &probe);
    let alice = signed_in(&store, &clock, "n1", Some("alice"));
    asked_by(&pool, stands(alice, Some("alice")));

    let bob = signed_in(&store, &clock, "n2", Some("bob"));
    for key in pool.stand("phone/a1", stands(bob, Some("bob"))) {
        pool.run(&key);
    }
    comes_due(&pool, &clock);
    assert_eq!(outboxed_of(&store, "phone/a1"), []);
    assert_eq!(told(&probe), 1);
}

/// The same where r1 was told that alice's incarnation ended and not that bob's began: it holds the
/// device unbound, and writes the reminder for no incarnation. Red if the store takes what is written
/// for none whoever stands.
#[test]
fn a_kept_address_reaches_nobody_who_signs_in_unknown_to_the_session() {
    let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
    let (pool, _wire) = open_pool_of(ROOMS_OF_PERSONS, &store, &clock, &probe);
    let alice = signed_in(&store, &clock, "n1", Some("alice"));
    asked_by(&pool, stands(alice, Some("alice")));

    store
        .end_revoked(sce_rust_session_store::Revocation::Instance("phone/a1"))
        .expect("the store ends it");
    for key in pool.end_members() {
        pool.run(&key);
    }
    assert!(!binds(&store, "r1", "phone/a1"));
    signed_in(&store, &clock, "n2", Some("bob"));
    comes_due(&pool, &clock);
    assert_eq!(outboxed_of(&store, "phone/a1"), []);
    assert_eq!(told(&probe), 1);
}

/// What was asked for by whoever stood at the device for nobody is not the first person's who signs
/// in there, here where the binding takes a `transport` receipt and the reminder would wait in a
/// mailbox. Red if nobody is not one of those an address may be of.
#[test]
fn an_address_given_for_nobody_reaches_no_person() {
    let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
    let (pool, wire) = open_pool_of(TRANSPORT_ROOMS_OF_PERSONS, &store, &clock, &probe);
    let nobody = signed_in(&store, &clock, "n1", None);
    asked_by(&pool, stands(nobody, None));

    let alice = signed_in(&store, &clock, "n2", Some("alice"));
    for key in pool.stand("phone/a1", stands(alice, Some("alice"))) {
        pool.run(&key);
    }
    wire.take();
    comes_due(&pool, &clock);
    let sent = wire.take();
    assert!(sent.iter().all(|sent| sent.peer != "phone/a1"), "{sent:?}");
    assert_eq!(told(&probe), 1);
}

/// The one an address was given for is reached by it once they sign in again, in an incarnation of
/// their own, whether the session was told of it or not. Red if an address is good for one
/// incarnation: whoever signs in after a day hears nothing of what they asked for.
#[test]
fn a_kept_address_reaches_its_person_who_signed_in_again() {
    for told_of_it in [true, false] {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (pool, _wire) = open_pool_of(ROOMS_OF_PERSONS, &store, &clock, &probe);
        let first = signed_in(&store, &clock, "n1", Some("alice"));
        asked_by(&pool, stands(first, Some("alice")));

        store
            .end_revoked(sce_rust_session_store::Revocation::Instance("phone/a1"))
            .expect("the store ends it");
        for key in pool.end_members() {
            pool.run(&key);
        }
        let second = signed_in(&store, &clock, "n2", Some("alice"));
        if told_of_it {
            for key in pool.stand("phone/a1", stands(second, Some("alice"))) {
                pool.run(&key);
            }
        }
        comes_due(&pool, &clock);
        assert_eq!(outboxed_of(&store, "phone/a1").len(), 1, "{told_of_it}");
        assert_eq!(told(&probe), 0, "{told_of_it}");
    }
}

/// Where the instances of a machine act for nobody the rule holds nothing: an address names the
/// instance alone, and a send to it goes to whoever stands there when it is made. Red if the rule
/// asks for whom an address was given of a deployment that names no persons.
#[test]
fn an_address_of_a_machine_without_persons_reaches_whoever_stands() {
    let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
    let (pool, _wire) = open_pool(&store, &clock, &probe);
    let first = signed_in(&store, &clock, "n1", None);
    asked_by(&pool, stands(first, None));
    let second = signed_in(&store, &clock, "n2", None);
    for key in pool.stand("phone/a1", stands(second, None)) {
        pool.run(&key);
    }
    comes_due(&pool, &clock);
    assert_eq!(outboxed_of(&store, "phone/a1").len(), 1);
    assert_eq!(told(&probe), 0);
}

/// A request of an address whose person signed out ends its invocation, though the session was never
/// told who stands there now: the store keeps it for nobody, so no answer to it can come. One whose
/// person stands there is kept and waits for its answer. Red if the session hears only that a send
/// did not arrive: the document then waits for the answer for good.
#[test]
fn a_request_of_an_address_kept_for_nobody_ends() {
    for (stands_there, kept) in [("alice", 1), ("bob", 0)] {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (pool, _wire) = open_pool_of(ROOMS_OF_PERSONS, &store, &clock, &probe);
        signed_in(&store, &clock, "n1", Some(stands_there));
        let alices = address_of_instance("phone/a1", GivenFor::Person(tag_of("alice").0));
        let data = alloc::format!(r#"{{"room":"r1","at":"{alices}"}}"#);
        deliver(&pool, from_client("ask.at", &data, 1, false));

        assert_eq!(
            outboxed_of(&store, "phone/a1").len(),
            kept,
            "{stands_there}"
        );
        let ended = lock(&probe.answers);
        assert_eq!(ended.len(), 1 - kept, "{stands_there}: {ended:?}");
        assert!(
            ended.iter().all(|(_, data)| data.contains(NOT_KEPT)),
            "{ended:?}"
        );
        assert_eq!(told(&probe), 1 - kept, "{stands_there}");
    }
}
