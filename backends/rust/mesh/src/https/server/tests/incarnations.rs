// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What an instance of an open machine is sent ends with the incarnation it was sent to
//! (docs/adr/0116, D1): the next one, which may act for another person, is given nothing of it, and
//! an exchange of the last one that is answered late is given nothing of the next one's.

use super::*;
use crate::https::{HttpsRequest, HttpsTransport};
use sce_rust_metrics::recording::Recording;
use sce_rust_session_store::MemoryStore;

const PHONE: &str = "phone/a1";

/// A server of the instances of `phone`, their members kept in `store` and their mailboxes in the
/// process, as a `transport` receipt keeps them, holding an exchange at most 20 s.
fn serving_instances(store: &MemoryStore) -> (Serving, Arc<Recording>) {
    let host = OfInstances {
        judged: Arc::new(Mutex::new(Vec::new())),
        answer: Arc::new(Mutex::new(Durability::Now)),
    };
    let recording = Arc::new(Recording::new());
    let server = HttpsServer::observed(
        ServerSettings {
            max_hold: Duration::from_secs(20),
            ..ServerSettings::default()
        },
        Authenticator::Bearer(Arc::new(|_: &str, token: &str| token == "t")),
        |name: &str| instance_of(name).is_some_and(|(machine, _)| machine == "phone"),
        host,
        Arc::clone(&recording) as Arc<dyn Metrics>,
    )
    .expect("a server");
    server.keep_members(Arc::new(store.clone()), &OPEN);
    (listening(server), recording)
}

/// The incarnation the phone is offered by a join with `nonce`, which no exchange confirmed yet.
fn offered(serving: &Serving, nonce: &str) -> u64 {
    let join = instance_request(PHONE, serving.address, Vec::new(), nonce, None);
    serving
        .port
        .exchange(join)
        .expect("a response")
        .header(ETAG_HEADER)
        .and_then(incarnation_of)
        .expect("an offer")
}

/// A poll of the phone under `incarnation` with `nonce`, asking to be held for `hold_ms`.
fn poll(serving: &Serving, incarnation: u64, nonce: &str, hold_ms: u64) -> HttpsRequest {
    let mut poll = instance_request(PHONE, serving.address, Vec::new(), nonce, Some(incarnation));
    for (name, value) in &mut poll.headers {
        if name == HOLD_HEADER {
            *value = hold_ms.to_string();
        }
    }
    poll.timeout = Duration::from_secs(10).saturating_add(Duration::from_millis(hold_ms));
    poll
}

/// The incarnation the mailbox numbers in, its first number and its envelopes, as a poll of the
/// phone under `incarnation` with `nonce` is answered them.
fn polled(serving: &Serving, incarnation: u64, nonce: &str) -> (String, Option<String>, Vec<u8>) {
    let answer = serving
        .port
        .exchange(poll(serving, incarnation, nonce, 0))
        .expect("a response");
    assert_eq!(answer.status, 200);
    let field = |name| answer.header(name).map(str::to_string);
    (
        field(EPOCH_HEADER).expect("the mailbox numbers in an incarnation"),
        field(FIRST_HEADER),
        answer.body.clone(),
    )
}

fn sent(serving: &Serving, envelope: u8) {
    serving
        .server
        .transport()
        .transmit(PHONE, &[envelope])
        .expect("the mailbox takes it");
}

/// A mailbox the process keeps ends with the incarnation it was filled for: the exchange that
/// confirms the next one is answered none of it, by a mailbox that numbers anew, whether an
/// exchange of the last one reached this process or none did. What a session put in it for an
/// incarnation that goes on is carried though no exchange of it reached this process before. Red if
/// `Mailboxes::stand_under` is not called, or lets go of what the incarnation that stands is owed.
#[test]
fn a_mailbox_filled_for_one_incarnation_is_not_the_next_ones() {
    let store = MemoryStore::new();
    let (serving, _) = serving_instances(&store);
    let first = offered(&serving, "n1");
    polled(&serving, first, "n2");
    sent(&serving, 0x01);
    let (last, number, body) = polled(&serving, first, "n3");
    assert_eq!((number.as_deref(), body), (Some("1"), alloc::vec![0x01]));

    let second = offered(&serving, "n4");
    let (next, number, body) = polled(&serving, second, "n5");
    assert_eq!((number, body), (None, Vec::new()));
    assert_ne!(next, last, "the mailbox numbers anew");
    sent(&serving, 0x02);
    let (still, number, body) = polled(&serving, second, "n6");
    assert_eq!((number.as_deref(), body), (Some("1"), alloc::vec![0x02]));
    assert_eq!(still, next);

    let (restarted, _) = serving_instances(&store);
    sent(&restarted, 0x03);
    let (_, _, body) = polled(&restarted, second, "n7");
    assert_eq!(
        body,
        alloc::vec![0x03],
        "the incarnation stands, and is owed it"
    );

    let (again, _) = serving_instances(&store);
    sent(&again, 0x04);
    let third = offered(&again, "n8");
    let (_, number, body) = polled(&again, third, "n9");
    assert_eq!((number, body), (None, Vec::new()));
}

/// A membership is kept by the instance's name, whichever machine of the store's server binds it: an
/// instance that joins two of them, at the address of each, ends by the second join the incarnation
/// the first confirmed, and its next exchange there is fenced `412`, whereupon it joins anew and
/// fences the other. So a deployment has one server bind an open machine to one machine alone
/// (`mesh/deploy-invalid-server`). Red if a store keeps an instance a member for each, which would
/// make that refusal one of a deployment that works.
#[test]
fn a_join_at_another_server_of_the_store_ends_the_incarnation_of_the_first() {
    let store = MemoryStore::new();
    let (desk, _) = serving_instances(&store);
    let (lobby, _) = serving_instances(&store);
    let at_desk = offered(&desk, "n1");
    polled(&desk, at_desk, "n2");

    let at_lobby = offered(&lobby, "n3");
    polled(&lobby, at_lobby, "n4");
    let fenced = desk
        .port
        .exchange(poll(&desk, at_desk, "n5", 0))
        .expect("a response");
    assert_eq!(fenced.status, 412);

    let again = offered(&desk, "n6");
    polled(&desk, again, "n7");
    let fenced = lobby
        .port
        .exchange(poll(&lobby, at_lobby, "n8", 0))
        .expect("a response");
    assert_eq!(fenced.status, 412);
}

/// An exchange held under an incarnation that ends meanwhile is woken by what the next one is
/// sent, and is fenced: `412`, and nothing of it. The next one is given it. Red if the exchange is
/// not judged again once what it carries was read: the person who left the device reads the mail of
/// the one who came.
#[test]
fn a_held_exchange_of_an_incarnation_that_ended_is_fenced() {
    let store = MemoryStore::new();
    let (serving, recording) = serving_instances(&store);
    let first = offered(&serving, "n1");
    polled(&serving, first, "n2");
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn({
        let port = Arc::clone(&serving.port);
        let held = poll(&serving, first, "n3", 20_000);
        move || {
            let _ = tx.send(port.exchange(held));
        }
    });
    assert!(
        within_five_seconds(|| recording.level(Gauge::HeldExchanges) == 1),
        "the poll is held"
    );

    let second = offered(&serving, "n4");
    polled(&serving, second, "n5");
    sent(&serving, 0x05);
    let answered = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("what was sent woke the held exchange")
        .expect("a response");
    assert_eq!((answered.status, answered.body), (412, Vec::new()));
    let (_, _, body) = polled(&serving, second, "n6");
    assert_eq!(body, alloc::vec![0x05]);
}

/// Whoever left is given nothing more from the answer to their leave on, though no sweep found them
/// yet and a session goes on writing to them: their held exchange is woken by what it wrote and is
/// fenced without it, and so is every request they make next. Red if the end of a member is read
/// from the sweep and not from the leave: whoever signed out reads on until it.
#[test]
fn whoever_left_is_given_nothing_before_the_sweep_that_tells_of_them() {
    let store = MemoryStore::new();
    let (serving, recording) = serving_instances(&store);
    let first = offered(&serving, "n1");
    polled(&serving, first, "n2");
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn({
        let port = Arc::clone(&serving.port);
        let held = poll(&serving, first, "n3", 20_000);
        move || {
            let _ = tx.send(port.exchange(held));
        }
    });
    assert!(
        within_five_seconds(|| recording.level(Gauge::HeldExchanges) == 1),
        "the poll is held"
    );

    let left = serving.port.exchange(HttpsRequest {
        method: RequestMethod::Delete,
        ..poll(&serving, first, "n4", 0)
    });
    assert_eq!(left.expect("a response").status, 200);
    sent(&serving, 0x05);
    let answered = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("what was sent woke the held exchange")
        .expect("a response");
    assert_eq!((answered.status, answered.body), (412, Vec::new()));
    let carrying = HttpsRequest {
        body: alloc::vec![0x06],
        ..poll(&serving, first, "n5", 0)
    };
    for request in [poll(&serving, first, "n6", 0), carrying] {
        let answered = serving.port.exchange(request).expect("a response");
        assert_eq!((answered.status, answered.body), (412, Vec::new()));
    }
    let swept = store.end_expired(0, 8).expect("a sweep");
    assert_eq!(
        swept
            .iter()
            .map(|ended| ended.incarnation)
            .collect::<Vec<u64>>(),
        [first],
        "none of it waited for the sweep, which finds them now"
    );
}
