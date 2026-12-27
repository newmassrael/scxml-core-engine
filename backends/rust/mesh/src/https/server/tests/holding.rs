// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What holds the name of an instance under trust on first use (docs/adr/0113, D4, amended
//! 2026-12-27): its membership, which ends, and no pin, which nothing would end.

use super::*;
use crate::https::HttpsTransport;
use sce_rust_session_store::{MemoryStore, Revocation};

const PHONE: &str = "phone/a1";

/// What two devices bring to prove one instance's name.
#[derive(Clone, Copy)]
enum Brings {
    /// An installation secret, under `install`.
    Secret,
    /// A signature of the device's key, under `key`.
    Key,
}

/// The devices of these tests, by the byte their secrets and the seeds of their keys are made of.
const FIRST: u8 = 1;
const OTHER: u8 = 2;

/// A server of the instances of `phone` over the stores a test looks into.
struct Served {
    serving: Serving,
    members: MemoryStore,
    pins: MemoryCredentials,
    brings: Brings,
}

impl Served {
    fn new(brings: Brings, members: &MemoryStore, pins: &MemoryCredentials) -> Self {
        Self::under(
            brings,
            match brings {
                Brings::Secret => Authenticator::Install(Arc::new(pins.clone())),
                Brings::Key => Authenticator::Key(KeyPins::first_use(Arc::new(pins.clone()))),
            },
            ServerSettings::default(),
            members,
            pins,
        )
    }

    fn under(
        brings: Brings,
        authenticator: Authenticator,
        settings: ServerSettings,
        members: &MemoryStore,
        pins: &MemoryCredentials,
    ) -> Self {
        let host = OfInstances {
            judged: Arc::new(Mutex::new(Vec::new())),
            answer: Arc::new(Mutex::new(Durability::Now)),
        };
        let server = HttpsServer::new(
            settings,
            authenticator,
            |name: &str| instance_of(name).is_some_and(|(machine, _)| machine == "phone"),
            host,
        )
        .expect("a server");
        server.keep_members(Arc::new(members.clone()), &OPEN);
        Served {
            serving: listening(server),
            members: members.clone(),
            pins: pins.clone(),
            brings,
        }
    }

    /// The status `device` is answered as the instance `name` under the incarnation `under`, and
    /// the incarnation it is offered or taken in under. Without `under` it joins with `nonce`.
    fn answered(
        &self,
        name: &str,
        device: u8,
        nonce: &str,
        under: Option<u64>,
    ) -> (u16, Option<u64>) {
        let url = alloc::format!("http://{}/sce-mesh/1/{name}", self.serving.address);
        let mut headers = alloc::vec![
            ("Content-Type".to_string(), CONTENT_TYPE.to_string()),
            (ACK_HEADER.to_string(), "0".to_string()),
            (HOLD_HEADER.to_string(), "0".to_string()),
            (NONCE_HEADER.to_string(), nonce.to_string()),
            (CONTENT_DIGEST_HEADER.to_string(), content_digest(&[])),
        ];
        if let Some(incarnation) = under {
            headers.push((IF_MATCH_HEADER.to_string(), entity_tag(incarnation)));
            headers.push((crate::https::MARK_HEADER.to_string(), "1".to_string()));
        }
        match self.brings {
            Brings::Secret => headers.push(("Authorization".to_string(), install(device))),
            Brings::Key => headers.extend(
                RequestSigner::new(KeyPair::from_seed(&[device; 32]))
                    .sign(
                        RequestMethod::Post,
                        &normalize_target_uri(&url).expect("a URL"),
                        &headers,
                        unix_seconds(),
                    )
                    .expect("every covered field"),
            ),
        }
        let answer = self
            .serving
            .port
            .exchange(crate::https::HttpsRequest {
                method: RequestMethod::Post,
                url,
                headers,
                body: Vec::new(),
                timeout: Duration::from_secs(10),
            })
            .expect("a response");
        (
            answer.status,
            answer.header(ETAG_HEADER).and_then(incarnation_of),
        )
    }

    /// The incarnation `device` is offered as the phone by a join with `nonce`.
    fn joins(&self, device: u8, nonce: &str) -> u64 {
        match self.answered(PHONE, device, nonce, None) {
            (200, Some(incarnation)) => incarnation,
            other => panic!("the join of device {device} was answered {other:?}"),
        }
    }

    /// That neither a join nor an exchange of `device` is taken for the phone's.
    fn refuses(&self, device: u8, incarnation: u64) {
        assert_eq!(self.answered(PHONE, device, "a-join", None).0, 401);
        assert_eq!(
            self.answered(PHONE, device, "an-exchange", Some(incarnation))
                .0,
            401
        );
    }

    /// That nothing of the phone is left once its membership ended.
    fn keeps_nothing(&self) {
        assert_eq!(
            self.members.membership(PHONE).expect("reading"),
            sce_rust_session_store::Membership::default()
        );
        assert_eq!(self.pins.pins().expect("the pins"), Vec::new());
    }
}

/// While the offer of a join stands, and the member it became, no other device is the instance; and
/// what the server keeps to say so ends with them, whether the join was confirmed or not. Red where
/// a first exchange pins the name: a join nothing confirms is then kept for ever, and the name of a
/// member that ended is no one's again.
#[test]
fn what_holds_an_instances_name_ends_with_its_offer_and_with_its_membership() {
    for brings in [Brings::Secret, Brings::Key] {
        let server = Served::new(brings, &MemoryStore::new(), &MemoryCredentials::new());

        let unconfirmed = server.joins(FIRST, "n1");
        server.refuses(OTHER, unconfirmed);
        server.members.end_expired(u64::MAX, 10).expect("a sweep");
        server.keeps_nothing();

        let taken = server.joins(OTHER, "n2");
        server.refuses(FIRST, taken);
        assert_eq!(server.answered(PHONE, OTHER, "n3", Some(taken)).0, 200);
        server.refuses(FIRST, taken);
        assert_eq!(server.answered(PHONE, OTHER, "n4", Some(taken)).0, 200);

        // A server started again over the store of the members, and over no pin, refuses it still.
        let again = Served::new(brings, &server.members, &MemoryCredentials::new());
        again.refuses(FIRST, taken);
        assert_eq!(again.answered(PHONE, OTHER, "n5", Some(taken)).0, 200);

        again
            .members
            .end_revoked(Revocation::Instance(PHONE))
            .expect("a revocation");
        again.members.end_expired(0, 10).expect("a sweep");
        again.keeps_nothing();
        again.joins(FIRST, "n6");
    }
}

/// A member of a store that was written before the membership held its name is held by the pin its
/// first exchange wrote, until an exchange of it is taken in and the membership holds it; and the
/// pin, which nothing removes, holds the name no longer than the member stands. Red if such a
/// member is taken for whoever comes first, or its pin is read once it ended.
#[test]
fn a_member_kept_before_its_credential_was_is_held_by_its_pin() {
    for brings in [Brings::Secret, Brings::Key] {
        let members = MemoryStore::new();
        let pins = MemoryCredentials::new();
        let offered = members
            .offer(PHONE, "n1", 60_000, unix_millis())
            .expect("a join");
        members
            .admit(
                PHONE,
                offered.incarnation,
                1,
                OPEN.open_peers[0].members.terms(),
                unix_millis(),
            )
            .expect("the exchange that confirms it");
        let pin = match brings {
            Brings::Secret => install_digest(&[FIRST; 32]).to_vec(),
            Brings::Key => KeyPins::pin_of(&KeyPair::from_seed(&[FIRST; 32]).public_key()),
        };
        pins.pin(PHONE, &pin)
            .expect("the pin of its first exchange");

        let server = Served::new(brings, &members, &pins);
        server.refuses(OTHER, offered.incarnation);
        assert_eq!(
            server
                .answered(PHONE, FIRST, "n2", Some(offered.incarnation))
                .0,
            200
        );
        assert!(matches!(
            members
                .membership(PHONE)
                .expect("reading")
                .holder(unix_millis()),
            Holder::Credential(_)
        ));

        members
            .end_revoked(Revocation::Instance(PHONE))
            .expect("a revocation");
        server.joins(OTHER, "n3");
    }
}

/// A key an operator registered for an instance is the operator's: the membership does not hold the
/// name by it, so the instance goes on under the key registered for it next, and neither key's pin
/// ends with the membership. Red if a registered key is kept with the membership.
#[test]
fn a_registered_key_is_the_operators_and_not_the_memberships() {
    let members = MemoryStore::new();
    let pins = MemoryCredentials::new();
    let pin_of = |device: u8| KeyPins::pin_of(&KeyPair::from_seed(&[device; 32]).public_key());
    pins.pin(PHONE, &pin_of(FIRST)).expect("registering a key");
    let server = Served::under(
        Brings::Key,
        Authenticator::Key(KeyPins::registered(Arc::new(pins.clone()))),
        ServerSettings::default(),
        &members,
        &pins,
    );
    let incarnation = server.joins(FIRST, "n1");
    assert_eq!(
        server.answered(PHONE, FIRST, "n2", Some(incarnation)).0,
        200
    );
    server.refuses(OTHER, incarnation);

    pins.unpin(PHONE).expect("the operator removes the key");
    pins.pin(PHONE, &pin_of(OTHER))
        .expect("registering another");
    server.refuses(FIRST, incarnation);
    assert_eq!(
        server.answered(PHONE, OTHER, "n3", Some(incarnation)).0,
        200
    );

    members.end_expired(u64::MAX, 10).expect("a sweep");
    assert_eq!(
        pins.pinned(PHONE).expect("the pin"),
        Some(pin_of(OTHER)),
        "a registered key outlives the membership"
    );
}

/// An address takes new names at its rate, and an exchange under an incarnation nobody stands under
/// takes none: it is fenced, and the join that follows is the one counted. Red if it is counted, so
/// that an instance whose membership ran out is held off as it comes back.
#[test]
fn a_fenced_exchange_takes_no_new_name() {
    let members = MemoryStore::new();
    let pins = MemoryCredentials::new();
    let server = Served::under(
        Brings::Key,
        Authenticator::Key(KeyPins::first_use(Arc::new(pins.clone()))),
        ServerSettings {
            rates: EdgeRates {
                new_names: Some(EdgeRate {
                    interval_ms: 3_600_000,
                    burst: 1,
                }),
                ..EdgeRates::NONE
            },
            ..ServerSettings::default()
        },
        &members,
        &pins,
    );
    assert_eq!(server.answered(PHONE, FIRST, "n1", Some(99)).0, 412);
    let incarnation = server.joins(FIRST, "n2");
    assert_eq!(
        server.answered("phone/b2", OTHER, "n3", None).0,
        429,
        "the address took its one name"
    );
    assert_eq!(
        server.answered(PHONE, FIRST, "n4", Some(incarnation)).0,
        200,
        "a name taken is new no more"
    );
}
