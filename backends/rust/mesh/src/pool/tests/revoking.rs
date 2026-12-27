// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A person a session says stands no more (docs/adr/0238, step 8; docs/adr/0116, D6): every
//! incarnation that acts for them ends in the write that keeps what the session made of the run
//! that said so, and in no other.

use super::unwritten::{ask, boards, kept, shows, ISSUER};
use super::*;
use sce_rust_session_store::{Admission, Delegation, Exchange, Person, Terms};

/// The terms the members stand under: longer than any test takes.
const TERMS: Terms = Terms {
    lease_ms: 600_000,
    provisional_ms: 600_000,
    max_members: 8,
    proof_required: false,
};

/// `member` made a member of `store` that acts for the person `subject` of [`ISSUER`]: its
/// incarnation.
fn standing(store: &MemoryStore, clock: &Clock, member: &str, subject: &str) -> u64 {
    let now = clock.at();
    let offered = store
        .offer(member, "n1", TERMS.provisional_ms, now)
        .expect("a join is answered");
    let delegation = Delegation {
        person: Person {
            issuer: ISSUER.to_string(),
            subject: subject.to_string(),
            proved_ms: now,
            method: "pwd".to_string(),
        },
        until_ms: now + TERMS.lease_ms,
        sealed: Vec::new(),
        tag: None,
    };
    let confirming = Exchange {
        incarnation: offered.incarnation,
        mark: 1,
        credential: None,
        delegation: Some(&delegation),
    };
    let admitted = store
        .admit_as(member, &confirming, TERMS, now)
        .expect("an offer is judged");
    assert!(
        matches!(admitted, Admission::Confirmed { .. }),
        "{admitted:?}"
    );
    offered.incarnation
}

/// Whether `member` stands in `store` under `incarnation`.
fn stands(store: &MemoryStore, clock: &Clock, member: &str, incarnation: u64) -> bool {
    match store
        .admit(member, incarnation, 1, TERMS, clock.at())
        .expect("an exchange is judged")
    {
        Admission::Current { .. } => true,
        Admission::Fenced { current: None } => false,
        other => panic!("{member} under {incarnation}: {other:?}"),
    }
}

/// The person a run names is out with the write of that run, which is made though the state is as
/// it was; another person is not, and the next run that changes nothing is answered without a
/// write. Red if the pool leaves the persons out of what it writes, takes a run that only revokes
/// for one that changed nothing, or names them in every write after the one that ended them.
#[test]
fn a_person_a_run_revokes_is_out_with_its_write() {
    let (store, clock) = (MemoryStore::new(), Clock::new());
    let counted = Counting::over(Arc::new(store.clone()));
    let (pool, wire) = boards("p1", counted.clone(), &clock);
    let alice = standing(&store, &clock, "phone/a1", "alice");
    let bob = standing(&store, &clock, "phone/b2", "bob");
    assert_eq!(ask(&pool, &wire, r#","show":1"#, 1), shows(1));
    assert!(stands(&store, &clock, "phone/a1", alice));

    assert_eq!(ask(&pool, &wire, r#","revoke":"alice""#, 2), shows(1));
    assert_eq!(kept(&counted), (2, 1));
    assert!(!stands(&store, &clock, "phone/a1", alice));
    assert!(stands(&store, &clock, "phone/b2", bob));

    let anew = standing(&store, &clock, "phone/a1", "alice");
    assert_eq!(ask(&pool, &wire, "", 3), shows(1));
    assert_eq!(kept(&counted), (2, 1), "nothing was to be kept");
    assert_eq!(ask(&pool, &wire, r#","show":2"#, 4), shows(2));
    assert_eq!(kept(&counted), (3, 2));
    assert!(
        stands(&store, &clock, "phone/a1", anew),
        "a join after the revocation is one of its own"
    );
    assert!(pool.take_errors().is_empty());
}

/// While the store does not take the write, the person stands and the client is not answered; the
/// next write the store takes ends them, though its own run said nothing. Red if a failed save
/// forgets whom it was to end: the client would be answered that a person is out who is not.
#[test]
fn a_revocation_whose_write_failed_is_in_the_next() {
    let (store, clock) = (Arc::new(Flaky::default()), Clock::new());
    let counted = Counting::over(store.clone());
    let (pool, wire) = boards("p1", counted.clone(), &clock);
    let alice = standing(&store.inner, &clock, "phone/a1", "alice");
    assert_eq!(ask(&pool, &wire, r#","show":1"#, 1), shows(1));

    store.failing.store(true, Ordering::SeqCst);
    assert_eq!(
        ask(&pool, &wire, r#","revoke":"alice""#, 2),
        Vec::<String>::new()
    );
    assert!(stands(&store.inner, &clock, "phone/a1", alice));

    store.failing.store(false, Ordering::SeqCst);
    assert_eq!(ask(&pool, &wire, "", 3), [shows(1), shows(1)].concat());
    assert_eq!(kept(&counted), (2, 1));
    assert!(!stands(&store.inner, &clock, "phone/a1", alice));
}

/// A session whose last run revokes a person ends them with its removal, whether the store held
/// the session or never heard of it. Red if a removal carries no revocation, or if a session that
/// ends in its first run is let go without the write.
#[test]
fn a_session_that_ends_revokes_with_its_removal() {
    for held in [true, false] {
        let (store, clock) = (MemoryStore::new(), Clock::new());
        let counted = Counting::over(Arc::new(store.clone()));
        let (pool, wire) = boards("p1", counted.clone(), &clock);
        let alice = standing(&store, &clock, "phone/a1", "alice");
        if held {
            assert_eq!(ask(&pool, &wire, "", 1), shows(0));
            assert_eq!(kept(&counted), (1, 0));
        }
        assert_eq!(
            ask(&pool, &wire, r#","revoke":"alice","end":true"#, 2),
            shows(0),
            "held: {held}"
        );
        assert_eq!(
            SessionStore::get(&store, "r1").expect("read"),
            None,
            "held: {held}"
        );
        assert!(!stands(&store, &clock, "phone/a1", alice), "held: {held}");
        assert!(pool.take_errors().is_empty(), "held: {held}");
    }
}
