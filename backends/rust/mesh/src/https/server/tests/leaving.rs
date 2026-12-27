// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! An instance leaves (docs/adr/0117, point 9 of the amendment of 2026-12-27): it gives up the
//! incarnation it names, and nobody stands who signed out, whichever of the leave and the proof
//! arrives first.

use super::*;

fn proving() -> Proving {
    Proving::new(Arc::new(TestProof::new(
        PROOF_KEY, ISSUER, OPEN.name, 60_000,
    )))
}

/// The status of the leave of `phone/a1` under `incarnation`.
fn leaves(proving: &Proving, incarnation: u64) -> u16 {
    proving
        .ask(RequestMethod::Delete, Vec::new(), &under_offer(incarnation))
        .status
}

/// Whoever stands under the incarnation named ends, and the next sweep finds them once, which is what
/// tells a pool; a leave repeated, or one of an incarnation that ended, ends nobody, the person who
/// stands next least of all. Red if a leave that arrives late signs the next person out, or no
/// sweep finds whoever left and a pool goes on writing to them.
#[test]
fn a_leave_ends_the_incarnation_it_names_and_no_other() {
    let proving = proving();
    let offer = proving.join();
    let proof = proving.proof("alice", offer);
    assert_eq!(proving.send(proof, &under_offer(offer)).status, 200);

    assert_eq!(leaves(&proving, offer), 200);
    assert_eq!(
        proving.send(Vec::new(), &under_offer(offer)).status,
        412,
        "an exchange under it is fenced"
    );
    assert_eq!(leaves(&proving, offer), 412, "a leave repeated");
    let swept = || -> Vec<u64> {
        let ended = proving.store.end_expired(0, 8).expect("a sweep");
        ended.iter().map(|ended| ended.incarnation).collect()
    };
    assert_eq!(swept(), [offer], "the sweep finds whoever left");
    assert_eq!(
        proving.store.membership("phone/a1").expect("reading"),
        sce_rust_session_store::Membership::default(),
        "the name is nobody's"
    );

    let next = proving.join();
    let proof = proving.proof("bob", next);
    assert_eq!(proving.send(proof, &under_offer(next)).status, 200);
    assert_eq!(leaves(&proving, offer), 412, "a leave that came late");
    assert_eq!(
        proving.send(Vec::new(), &under_offer(next)).status,
        200,
        "the next person stands"
    );
    assert_eq!(swept(), [0_u64; 0], "nobody else left");
}

/// A leave that overtakes the proof withdraws the offer the proof is for: the proof is fenced and
/// nobody is confirmed. Red if whoever signed out while their proof was under way stands once it
/// arrives.
#[test]
fn a_leave_before_the_proof_leaves_nobody_standing() {
    let proving = proving();
    let offer = proving.join();
    let proof = proving.proof("alice", offer);
    assert_eq!(leaves(&proving, offer), 200, "the offer was held");
    assert_eq!(proving.send(proof, &under_offer(offer)).status, 412);
    assert_eq!(
        proving
            .store
            .membership("phone/a1")
            .expect("reading")
            .member,
        None
    );
}

/// A leave names the incarnation it gives up and carries nothing; another key's is refused as its
/// exchange would be; and what is neither an exchange nor a leave is told what the resource takes.
/// Red if somebody signs another person out, or a leave without an incarnation ends whoever stands.
#[test]
fn a_leave_is_its_instances_own_and_says_which() {
    let mut proving = proving();
    let offer = proving.join();
    let proof = proving.proof("alice", offer);
    assert_eq!(proving.send(proof, &under_offer(offer)).status, 200);

    let unnamed = proving.ask(RequestMethod::Delete, Vec::new(), &[]);
    assert_eq!(unnamed.status, 400);
    let carrying = proving.ask(
        RequestMethod::Delete,
        alloc::vec![0x05],
        &under_offer(offer),
    );
    assert_eq!(carrying.status, 413);

    let own = core::mem::replace(&mut proving.key, KeyPair::from_seed(&[2u8; 32]));
    assert_eq!(leaves(&proving, offer), 401, "another key's");
    proving.key = own;
    assert_eq!(
        proving.send(Vec::new(), &under_offer(offer)).status,
        200,
        "the person stands"
    );
    assert_eq!(leaves(&proving, offer), 200);
}

/// The methods a resource takes are named to whoever asks by another. Red if a client is told to
/// leave where it has no incarnation, or an instance is not told it can.
#[test]
fn a_request_of_another_method_is_told_what_its_resource_takes() {
    use std::io::{Read, Write};

    let proving = proving();
    for (path, allowed) in [
        ("phone/a1", "allow: post, delete"),
        ("phone", "allow: post"),
    ] {
        let mut stream = std::net::TcpStream::connect(proving.serving.address)
            .expect("a connection to the server");
        write!(
            stream,
            "PUT /sce-mesh/1/{path} HTTP/1.1\r\nHost: page\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        )
        .expect("a request");
        let mut answer = String::new();
        stream.read_to_string(&mut answer).expect("an answer");
        let answer = answer.to_ascii_lowercase();
        assert!(answer.starts_with("http/1.1 405"), "{path}: {answer}");
        assert!(
            answer.lines().any(|line| line == allowed),
            "{path}: {answer}"
        );
    }
}
