// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! An exchange taken in part (docs/adr/0248, the amendment of 2026-12-28 to D5): what a `200` names
//! as not taken in, and to whom.

use super::*;
use crate::https::partly::PARTIAL_MOST;
use crate::https::HttpsTransport;

/// A host that takes in what an exchange carries but the envelopes at `left_out`, and nothing of
/// an exchange whose client does not go on without them.
struct LeavesOut {
    left_out: Vec<usize>,
}

impl ServerHost for LeavesOut {
    fn deliver(&self, _: Vec<LinkEvent>) -> Durability {
        Durability::NotDurable
    }

    fn deliver_in_part(&self, _: Vec<LinkEvent>, _: Option<(&str, Judgement)>) -> InPart {
        InPart {
            durability: Durability::Now,
            untaken: self.left_out.clone(),
        }
    }
}

/// An exchange that carries `body` and says it may be taken in part, as `partial` spells it.
fn partly(
    address: std::net::SocketAddr,
    body: Vec<u8>,
    partial: &str,
) -> crate::https::HttpsRequest {
    let mut request = request_to(address, body);
    request
        .headers
        .push((PARTIAL_HEADER.to_string(), partial.to_string()));
    request
}

/// A client that says it goes on without some of what it carried is answered `200` with the places
/// of what was not taken in, once each and in order, and the wait before it carries them again; one
/// that does not is shed whole and is named nothing. Red if the server names them to every client,
/// or a place the request did not have.
#[test]
fn what_was_not_taken_in_is_named_to_the_client_that_asked() {
    let host = LeavesOut {
        left_out: alloc::vec![7, 1, 1],
    };
    let Serving {
        _runtime,
        address,
        port,
        ..
    } = serving(host, Duration::from_secs(5));
    let body = alloc::vec![0x01, 0x02, 0x03];

    let answer = port
        .exchange(partly(address, body.clone(), PARTIAL))
        .expect("a response");
    assert_eq!(answer.status, 200);
    assert_eq!(answer.header(UNTAKEN_HEADER), Some("1;after=1000"));

    let whole = port
        .exchange(request_to(address, body))
        .expect("a response");
    assert_eq!(whole.status, 503);
    assert_eq!(whole.header(UNTAKEN_HEADER), None);

    let poll = port
        .exchange(partly(address, Vec::new(), PARTIAL))
        .expect("a response");
    assert_eq!(
        (poll.status, poll.header(UNTAKEN_HEADER)),
        (200, None),
        "it carried nothing"
    );
}

/// Under `sign:` what the `200` names is under its signature: without the field, or with another, it
/// does not verify. Red if the server adds the field after it signed.
#[test]
fn what_was_not_taken_in_is_signed() {
    let key = KeyPair::from_seed(&[3u8; 32]);
    let trusted = alloc::vec![TrustedKey {
        id: "server-2026".to_string(),
        public_key: key.public_key(),
    }];
    let Serving {
        _runtime,
        address,
        port,
        ..
    } = serving_with(
        ServerSettings {
            signer: Some(ResponseSigner::new("server-2026", key)),
            ..ServerSettings::default()
        },
        |name: &str| name == "phone",
        LeavesOut {
            left_out: alloc::vec![0],
        },
    );
    let mut request = partly(address, alloc::vec![0x01], PARTIAL);
    request
        .headers
        .push((NONCE_HEADER.to_string(), NONCE.to_string()));
    let answer = port.exchange(request.clone()).expect("a response");
    assert_eq!(answer.status, 200);
    let verifies = |headers: &[(String, String)]| {
        let field = |name: &str| field_value(headers, name);
        let answered = answered_by(&request);
        verify_response(&trusted, answer.status, &field, &answer.body, &answered).is_ok()
    };
    assert!(verifies(&answer.headers));
    let mut without = answer.headers.clone();
    without.retain(|(name, _)| !name.eq_ignore_ascii_case(UNTAKEN_HEADER));
    assert_eq!(without.len() + 1, answer.headers.len());
    assert!(!verifies(&without));
    without.push((UNTAKEN_HEADER.to_string(), "0;after=1".to_string()));
    assert!(!verifies(&without));
}

/// A host that says nothing of single envelopes is asked as it always was, and its word is the whole
/// exchange's. Red if `deliver_in_part` has another default.
#[test]
fn a_host_that_names_nothing_answers_for_the_whole_exchange() {
    let received = Arc::new(AtomicUsize::new(0));
    let Serving {
        _runtime,
        address,
        port,
        ..
    } = serving(
        Unwritten {
            received: Arc::clone(&received),
        },
        Duration::from_secs(5),
    );
    let answer = port
        .exchange(partly(address, alloc::vec![0x01], PARTIAL))
        .expect("a response");
    assert_eq!(answer.status, 503);
    assert_eq!(received.load(Ordering::SeqCst), 1);
}

/// The header has one value, and an exchange that carries it no more envelopes than an answer may
/// name; one that does not carry it is held to the body's bound alone. Red if the server takes
/// either.
#[test]
fn an_exchange_that_may_be_taken_in_part_is_bounded() {
    let host = LeavesOut {
        left_out: Vec::new(),
    };
    let Serving {
        _runtime,
        address,
        port,
        ..
    } = serving(host, Duration::from_secs(5));
    let status = |request| port.exchange(request).expect("a response").status;
    let full = alloc::vec![0x01; PARTIAL_MOST];
    let over = alloc::vec![0x01; PARTIAL_MOST + 1];

    assert_eq!(status(partly(address, alloc::vec![0x01], "0")), 400);
    assert_eq!(status(partly(address, full, PARTIAL)), 200);
    assert_eq!(status(partly(address, over.clone(), PARTIAL)), 400);
    assert_eq!(status(request_to(address, over)), 503, "its host is asked");
}
