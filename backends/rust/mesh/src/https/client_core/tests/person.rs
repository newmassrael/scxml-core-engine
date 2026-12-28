// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

use super::*;
use crate::https::client_core::trip::SUBSCRIBER_LEFT;
use crate::https::principal::{Challenge, Offering};
use crate::https::{INVALID_PROOF, NOT_FRESH, PROOF_REQUIRED};

/// What a shell gives as a proof: a JSON object, as the server reads one.
const PROOF: &[u8] = br#"{"code":"c1"}"#;
/// The moment the proofs of these tests are given, 0.9 s before [`drawn`]'s.
const GIVEN: Duration = Duration::from_millis(1_700_000_000_000);

/// An instance that acts for people as `proof` says.
fn people(proof: PersonProof) -> CoreSettings {
    CoreSettings {
        own_instance: Some("a1".to_string()),
        person: Some(PersonSettings {
            proof,
            key: "k1".to_string(),
        }),
        ..instance()
    }
}

/// One whose shell's store held the incarnation 7, confirmed by a proof of a person or not.
fn holding(person: bool) -> CoreSettings {
    CoreSettings {
        kept: Some(Kept {
            incarnation: Some(7),
            nonce: None,
            person,
        }),
        ..people(PersonProof::Accepted)
    }
}

fn of_person(event: PersonEvent) -> Effect {
    told(LinkEvent::Person("cloud".to_string(), event))
}

fn let_go(envelopes: &[&[u8]]) -> Effect {
    told(LinkEvent::Fenced(
        "cloud".to_string(),
        envelopes.iter().map(|envelope| envelope.to_vec()).collect(),
    ))
}

fn sign_in(nonce: &str, fresh: bool) -> Input {
    Input::SignIn {
        nonce: Some(nonce.to_string()),
        fresh,
    }
}

fn prove(incarnation: u64) -> Input {
    Input::Prove {
        incarnation,
        proof: PROOF.to_vec(),
        moment: GIVEN,
    }
}

/// A join of `nonce` that announces a proof as `joining` spells it.
fn announced(nonce: &str, joining: &str) -> HttpsRequest {
    let mut asked = join(nonce, 0, None);
    let before_the_credential = asked.headers.len() - 2;
    asked.headers.insert(
        before_the_credential,
        (JOINING_HEADER.to_string(), joining.to_string()),
    );
    asked
}

/// The exchange that carries the proof of the offer of `incarnation`.
fn proof_of(incarnation: u64) -> Effect {
    let mut proof = under(incarnation, 1, None, 0, PROOF);
    proof.headers.retain(|(name, _)| name != PARTIAL_HEADER);
    carry(Lane::Send, proof)
}

/// What the host is told of an offer of `incarnation` to the join of `nonce`.
fn offered(nonce: &str, incarnation: u64) -> Effect {
    of_person(PersonEvent::Offered {
        nonce: nonce.to_string(),
        incarnation,
        challenge: Challenge::of(&Offering {
            server: "cloud",
            machine: "phone",
            instance: "a1",
            key: "k1",
            incarnation,
        })
        .text(),
    })
}

fn within(lane: Lane, bound: Duration) -> Effect {
    Effect::Ask(lane, Task::Within(bound))
}

/// A `401` of the `key` authenticator that names `error`.
fn unauthorized(error: &str) -> HttpsResponse {
    let named = alloc::format!("SCE-Signature error=\"{error}\"");
    status(401, &[("WWW-Authenticate", named.as_str())])
}

/// An instance the server holds a person of under the incarnation 7, its poll in flight.
fn signed_in() -> ClientCore {
    let mut core = ClientCore::new(people(PersonProof::Required));
    core.step(Input::Started);
    core.step(prove(7));
    core.step(Input::Woken(Lane::Send));
    core.step(answered(Lane::Send, ok(None, &[])));
    assert_eq!(
        core.step(Input::Woken(Lane::Poll)),
        [carry(Lane::Poll, under(7, 1, None, 500, &[]))]
    );
    core
}

/// docs/adr/0117, points 1 and 5 of the amendment of 2026-12-27: where every instance acts for a
/// person, one that holds no incarnation makes no exchange until its host asks, and says so; the
/// join it then makes announces a proof under the host's nonce, and its offer is told with the
/// challenge the server computes too; nothing is made under the offer before the proof, which is the
/// whole body of the exchange that names it; and only then does the instance poll. What waited since
/// before the first person is carried for nobody, and told as let go of. Red if `start` polls,
/// `begin` confirms an offer without its proof, `take_announced` takes the incarnation, or
/// `hold_kept` leaves the outbox of nobody to the person who signed in.
#[test]
pub(super) fn an_instance_that_needs_a_person_joins_when_its_host_asks() {
    let mut core = ClientCore::new(people(PersonProof::Required));
    assert_eq!(
        core.step(Input::Started),
        [of_person(PersonEvent::Needed)],
        "no exchange is made for nobody"
    );
    core.step(transmitted(alloc::vec![9]));
    assert_eq!(core.step(Input::Woken(Lane::Send)), NOTHING);
    assert_eq!(core.step(sign_in("s1", false)), [wait_ms(Lane::Send, 0)]);
    assert_eq!(
        core.step(Input::Woken(Lane::Send)),
        [Effect::Ask(Lane::Send, Task::Draw)]
    );
    assert_eq!(
        core.step(drawn(Lane::Send, "other")),
        [carry(Lane::Send, announced("s1", JOINING_PROOF))]
    );
    assert_eq!(
        core.step(sign_in("s1", false)),
        NOTHING,
        "the join under way is the one asked"
    );
    assert_eq!(
        core.step(answered(Lane::Send, offer(7))),
        [counted(ExchangeOutcome::Ok), offered("s1", 7)],
        "and nothing is made under the offer"
    );
    assert_eq!(core.step(prove(7)), [wait_ms(Lane::Send, 0)]);
    assert_eq!(core.step(Input::Woken(Lane::Send)), [proof_of(7)]);
    assert_eq!(
        core.step(answered(Lane::Send, ok(Some(1), &[0x05]))),
        [
            counted(ExchangeOutcome::Ok),
            let_go(&[&[9]]),
            of_person(PersonEvent::SignedIn { incarnation: 7 }),
            wait_ms(Lane::Poll, 0),
        ],
        "what the answer brought waits for a poll, and what was sent for nobody is not theirs"
    );
    assert_eq!(
        core.step(Input::Woken(Lane::Poll)),
        [carry(Lane::Poll, under(7, 1, None, 500, &[]))]
    );
}

/// Point 6: a proof the server refused, one of too old an authentication and one whose offer is
/// over are each told by name, once, and it is not sent again; a server that cannot have it judged
/// is asked again after the wait it names, and is told once; an exchange that failed is made again
/// as it was; a credential refused is tried once more; and any other final answer refuses the proof.
/// Red if a proof is dropped before the server said what became of it, or sent after.
#[test]
pub(super) fn each_answer_to_a_proof_is_told_and_only_the_server_says_what_became_of_it() {
    let sent = || {
        let mut core = ClientCore::new(people(PersonProof::Required));
        core.step(Input::Started);
        core.step(prove(7));
        assert_eq!(core.step(Input::Woken(Lane::Send)), [proof_of(7)]);
        core
    };
    let incarnation = 7;
    for (response, event) in [
        (
            unauthorized(INVALID_PROOF),
            PersonEvent::ProofRefused { incarnation },
        ),
        (
            unauthorized(NOT_FRESH),
            PersonEvent::NotFresh { incarnation },
        ),
        (status(412, &[]), PersonEvent::OfferEnded { incarnation }),
        (status(413, &[]), PersonEvent::ProofRefused { incarnation }),
        (status(400, &[]), PersonEvent::ProofRefused { incarnation }),
    ] {
        let mut core = sent();
        let count = counted(ExchangeOutcome::of_status(response.status));
        assert_eq!(
            core.step(answered(Lane::Send, response)),
            [count, of_person(event)]
        );
        assert_eq!(
            core.step(sign_in("s2", false)),
            [wait_ms(Lane::Send, 0)],
            "the next trip begins with a join"
        );
        assert_eq!(
            core.step(Input::Woken(Lane::Send)),
            [Effect::Ask(Lane::Send, Task::Draw)]
        );
    }

    let mut core = sent();
    let away = || status(503, &[("Retry-After", "2")]);
    let shed = || counted(ExchangeOutcome::of_status(503));
    assert_eq!(
        core.step(answered(Lane::Send, away())),
        [
            shed(),
            of_person(PersonEvent::ProviderAway),
            wait_ms(Lane::Send, 2_000),
        ]
    );
    assert_eq!(
        core.step(sign_in("s2", false)),
        NOTHING,
        "what becomes of the code comes first"
    );
    assert_eq!(core.step(Input::Woken(Lane::Send)), [proof_of(7)]);
    assert_eq!(
        core.step(answered(Lane::Send, away())),
        [shed(), wait_ms(Lane::Send, 2_000)],
        "told once"
    );
    core.step(Input::Woken(Lane::Send));
    core.step(failed(Lane::Send));
    assert_eq!(core.step(Input::Woken(Lane::Send)), [proof_of(7)]);
    let refused = || counted(ExchangeOutcome::Unauthorized);
    let again = core.step(answered(Lane::Send, status(401, &[])));
    assert_eq!(again.first(), Some(&refused()));
    assert!(matches!(
        again.last(),
        Some(Effect::Ask(Lane::Send, Task::Wake(_)))
    ));
    assert_eq!(core.step(Input::Woken(Lane::Send)), [proof_of(7)]);
    assert_eq!(
        core.step(answered(Lane::Send, status(401, &[]))),
        [
            refused(),
            of_person(PersonEvent::ProofRefused { incarnation }),
        ]
    );
}

/// Point 8: a person who stands goes on while the next one's proof is made; what waits is carried
/// before the proof is sent, an exchange under way being held to that time; and the confirmation
/// ends them: what was sent since is told as of unknown outcome, then that they are over, then who
/// stands. An answer to an exchange of theirs that comes later is taken nothing of. Red if the
/// proof overtakes what waits, or `take_outcome` hands the next person what the mailbox of the one
/// before held.
#[test]
pub(super) fn a_confirmation_over_a_person_ends_them_after_what_waited_was_carried() {
    let mut core = signed_in();
    let (five, six) = (numbered(5), numbered(6));
    core.step(transmitted(five.clone()));
    assert_eq!(core.step(sign_in("s2", true)), [wait_ms(Lane::Send, 0)]);
    core.step(Input::Woken(Lane::Send));
    assert_eq!(
        core.step(drawn(Lane::Send, "other")),
        [carry(Lane::Send, announced("s2", JOINING_FRESH_PROOF))]
    );
    assert_eq!(
        core.step(answered(Lane::Send, offer(9))),
        [
            counted(ExchangeOutcome::Ok),
            offered("s2", 9),
            carry(Lane::Send, under(7, 5, None, 0, &five)),
        ]
    );
    assert_eq!(
        core.step(prove(9)),
        [within(Lane::Send, Duration::from_secs(5))]
    );
    assert_eq!(
        core.step(answered(Lane::Send, ok(None, &[]))),
        [
            counted(ExchangeOutcome::Ok),
            told(LinkEvent::Ready("cloud".to_string())),
            proof_of(9),
        ]
    );
    assert_eq!(core.step(transmitted(six.clone())), NOTHING);
    assert_eq!(
        core.step(answered(Lane::Send, ok(None, &[]))),
        [
            counted(ExchangeOutcome::Ok),
            let_go(&[&six]),
            of_person(PersonEvent::Ended {
                by: EndedBy::Confirmation
            }),
            of_person(PersonEvent::SignedIn { incarnation: 9 }),
        ]
    );
    assert_eq!(
        core.step(answered(Lane::Poll, ok(Some(1), &[0x05]))),
        [
            counted(ExchangeOutcome::Ok),
            carry(Lane::Poll, under(9, 1, None, 500, &[])),
        ],
        "what the poll of the person before brought is not the next one's"
    );
}

/// Point 8, and docs/adr/0248, D5: what its server left out is carried, and holds the proof up no
/// longer, though it waits to be carried again; the confirmation tells it with the rest of whoever
/// was here before. Red if `next_of_person` waits for what was left out.
#[test]
pub(super) fn what_a_server_left_out_holds_no_proof_up() {
    let mut core = signed_in();
    let five = numbered(5);
    core.step(transmitted(five.clone()));
    core.step(prove(9));
    assert_eq!(
        core.step(Input::Woken(Lane::Send)),
        [carry(Lane::Send, under(7, 5, None, 0, &five))]
    );
    assert_eq!(
        core.step(answered(Lane::Send, ok_but("0;after=1000"))),
        [
            counted(ExchangeOutcome::Ok),
            told(LinkEvent::Ready("cloud".to_string())),
            Effect::Ask(Lane::Send, Task::Draw),
        ]
    );
    assert_eq!(core.step(drawn(Lane::Send, "n1")), [proof_of(9)]);
    assert_eq!(
        core.step(answered(Lane::Send, ok(None, &[]))),
        [
            counted(ExchangeOutcome::Ok),
            let_go(&[&five]),
            of_person(PersonEvent::Ended {
                by: EndedBy::Confirmation
            }),
            of_person(PersonEvent::SignedIn { incarnation: 9 }),
        ]
    );
}

/// Point 8: what waits holds a proof up no longer than it takes to know that the server does not
/// take it: the proof goes at once after an exchange that failed or was shed, and what waits is
/// tried again before the proof is sent again. Red if the lane waits its backoff first.
#[test]
pub(super) fn a_lane_that_is_broken_holds_no_proof_up() {
    let mut core = signed_in();
    let five = numbered(5);
    core.step(transmitted(five.clone()));
    core.step(prove(9));
    let carries = || carry(Lane::Send, under(7, 5, None, 0, &five));
    assert_eq!(core.step(Input::Woken(Lane::Send)), [carries()]);
    assert_eq!(
        core.step(failed(Lane::Send)),
        [
            counted(ExchangeOutcome::NoResponse),
            unsent(&five),
            proof_of(9),
        ]
    );
    core.step(transmitted(five.clone()));
    let away = || status(503, &[("Retry-After", "2")]);
    let shed = || counted(ExchangeOutcome::of_status(503));
    assert_eq!(
        core.step(answered(Lane::Send, away())),
        [
            shed(),
            of_person(PersonEvent::ProviderAway),
            wait_ms(Lane::Send, 2_000),
        ]
    );
    assert_eq!(core.step(Input::Woken(Lane::Send)), [carries()]);
    assert_eq!(
        core.step(answered(Lane::Send, away())),
        [shed(), proof_of(9)]
    );
}

/// Point 8: the time what waits is carried in before a proof is 5 s from when the proof was given,
/// which an exchange is held to by its bound and after which none is begun. Red if a slow server
/// holds a proof longer.
#[test]
fn what_waits_is_carried_before_a_proof_for_five_seconds_at_most() {
    let mut core = ClientCore::new(CoreSettings {
        signs: true,
        authorization: None,
        ..holding(true)
    });
    core.step(transmitted(numbered(5)));
    core.step(prove(9));
    core.step(Input::Woken(Lane::Send));
    let first = signed_with(&mut core, Lane::Send, "n1");
    assert_eq!(first.body, numbered(5));
    assert_eq!(first.timeout, Duration::from_millis(4_100));
    core.step(transmitted(numbered(6)));
    assert_eq!(
        core.step(answered(Lane::Send, ok(None, &[]))).last(),
        Some(&Effect::Ask(Lane::Send, Task::Draw)),
        "the next of what waits"
    );
    let late = Drawn {
        nonce: "n2".to_string(),
        moment: GIVEN + Duration::from_secs(5),
    };
    assert_eq!(
        core.step(Input::Drawn(Lane::Send, Some(late))),
        [Effect::Ask(Lane::Send, Task::Draw)],
        "its time is over"
    );
    let proof = signed_with(&mut core, Lane::Send, "n3");
    assert_eq!(proof.body, PROOF);
    assert_eq!(proof.timeout, Duration::from_secs(30));
}

/// Point 1 and docs/adr/0113, D4: where an instance may act for nobody, a join for nobody still under
/// way comes before the join that announces a proof, since the server keeps one offer of an
/// instance; and none is made while a proof waits for its answer. A server that says that a proof is
/// required is not asked for nobody again. Red if either join takes the place of the other's offer.
#[test]
fn a_join_for_nobody_and_one_for_a_person_do_not_take_each_others_offer() {
    let mut core = ClientCore::new(people(PersonProof::Accepted));
    core.step(Input::Started);
    core.step(sign_in("s1", false));
    assert_eq!(
        core.step(Input::Woken(Lane::Send)),
        NOTHING,
        "nobody stands yet"
    );
    core.step(Input::Woken(Lane::Poll));
    assert_eq!(
        core.step(drawn(Lane::Poll, "j1")),
        [carry(Lane::Poll, join("j1", 0, None))]
    );
    core.step(answered(Lane::Poll, offer(7)));
    assert_eq!(
        core.step(answered(Lane::Poll, ok(None, &[]))),
        [
            counted(ExchangeOutcome::Ok),
            wait_ms(Lane::Send, 0),
            told(LinkEvent::Ready("cloud".to_string())),
            carry(Lane::Poll, under(7, 1, Some(EPOCH), 500, &[])),
        ]
    );
    core.step(Input::Woken(Lane::Send));
    assert_eq!(
        core.step(drawn(Lane::Send, "other")),
        [carry(Lane::Send, announced("s1", JOINING_PROOF))]
    );
    core.step(answered(Lane::Send, offer(9)));
    core.step(prove(9));
    assert_eq!(core.step(Input::Woken(Lane::Send)), [proof_of(9)]);
    assert_eq!(
        core.step(answered(Lane::Poll, status(412, &[]))),
        [fenced(), let_go(&[])],
        "no join takes the place of the offer the proof is for"
    );
    assert_eq!(
        core.step(answered(Lane::Send, unauthorized(INVALID_PROOF))),
        [
            counted(ExchangeOutcome::Unauthorized),
            of_person(PersonEvent::ProofRefused { incarnation: 9 }),
            wait_ms(Lane::Poll, 0),
        ]
    );
    assert_eq!(
        core.step(Input::Woken(Lane::Poll)),
        [Effect::Ask(Lane::Poll, Task::Draw)],
        "the instance goes on for nobody"
    );
    core.step(drawn(Lane::Poll, "j2"));
    assert_eq!(
        core.step(answered(Lane::Poll, unauthorized(PROOF_REQUIRED))),
        [
            counted(ExchangeOutcome::Unauthorized),
            of_person(PersonEvent::Needed),
        ],
        "and not where the server takes nobody"
    );
}

/// Point 8: the server's fence of a person's incarnation is told with what it left undone and with
/// who said so, and the instance does not go on for nobody in their place; the other lane's answer
/// changes nothing more; and the next person's join is made when it is asked. Red if a page that
/// still shows a name acts for nobody.
#[test]
pub(super) fn an_instance_whose_person_is_over_joins_for_nobody_by_itself() {
    let mut core = signed_in();
    let five = numbered(5);
    core.step(transmitted(five.clone()));
    core.step(Input::Woken(Lane::Send));
    assert_eq!(
        core.step(answered(Lane::Send, status(412, &[]))),
        [
            fenced(),
            let_go(&[&five]),
            of_person(PersonEvent::Ended {
                by: EndedBy::Server
            }),
        ]
    );
    assert_eq!(
        core.step(answered(Lane::Poll, status(412, &[]))),
        [fenced()]
    );
    assert_eq!(core.step(sign_in("s2", false)), [wait_ms(Lane::Send, 0)]);
}

/// docs/formal/BrowserPerson.tla, `PConfirmed`: where the shell's store keeps the membership, the
/// store takes the incarnation of a proof the server took, and the instance goes on under what the
/// store then holds: the person's, or none where somebody signed out meanwhile. Red if the core goes
/// on for a person its store let go of.
#[test]
fn a_confirmation_is_the_stores_to_keep() {
    let confirmed = || {
        let mut core = ClientCore::new(CoreSettings {
            kept: Some(Kept::default()),
            ..people(PersonProof::Required)
        });
        core.step(Input::Started);
        core.step(prove(9));
        core.step(Input::Woken(Lane::Send));
        assert_eq!(
            core.step(answered(Lane::Send, ok(None, &[]))),
            [
                counted(ExchangeOutcome::Ok),
                Effect::Ask(Lane::Send, Task::Keep(Keep::Confirmed(9))),
            ]
        );
        core
    };
    let theirs = Kept {
        incarnation: Some(9),
        nonce: None,
        person: true,
    };
    assert_eq!(
        confirmed().step(Input::Kept(Lane::Send, theirs)),
        [
            of_person(PersonEvent::SignedIn { incarnation: 9 }),
            wait_ms(Lane::Poll, 0),
        ]
    );
    assert_eq!(
        confirmed().step(Input::Kept(Lane::Send, Kept::default())),
        NOTHING
    );
}

/// Point 7: an instance that starts under a person's incarnation says that they stand at the first
/// `200` under it, and once; again at the next one after its host said that their time is over by
/// its clock; and says nothing of an incarnation of nobody. Red if a page shows what a store kept
/// before the server answered, or never again after its clock was wrong.
#[test]
fn a_person_stands_once_the_server_answered_since_the_start() {
    let polled = |person| {
        let mut core = ClientCore::new(holding(person));
        core.step(Input::Started);
        assert_eq!(
            core.step(Input::Woken(Lane::Poll)),
            [carry(Lane::Poll, under(7, 1, None, 500, &[]))]
        );
        core
    };
    let stands = of_person(PersonEvent::SignedIn { incarnation: 7 });
    let took = |core: &mut ClientCore| core.step(answered(Lane::Poll, ok(None, &[])));
    let mut core = polled(true);
    assert_eq!(took(&mut core)[1], stands, "before readiness");
    assert!(!took(&mut core).contains(&stands), "told once");
    assert_eq!(core.step(Input::Lapsed), NOTHING);
    assert!(took(&mut core).contains(&stands));
    assert!(!took(&mut polled(false)).contains(&stands));
}

/// Point 9: a leave lets go here first, of what was not acknowledged too, ends the exchanges under
/// way, and then gives up each incarnation by one signed `DELETE` that carries nothing. One refused
/// for its freshness is signed once more; no other answer has it repeated; and nothing is sent for
/// whoever left. A client stopped after it still leaves. Red if whoever signed out stands on
/// because their leave was not sent, or a leave is repeated without end.
#[test]
pub(super) fn a_leave_gives_up_each_incarnation_once_and_outlives_a_stop() {
    let mut core = ClientCore::new(CoreSettings {
        signs: true,
        authorization: None,
        ..people(PersonProof::Required)
    });
    core.step(Input::Started);
    core.step(prove(7));
    core.step(Input::Woken(Lane::Send));
    signed_with(&mut core, Lane::Send, "n0");
    core.step(answered(Lane::Send, ok(None, &[])));
    core.step(Input::Woken(Lane::Poll));
    signed_with(&mut core, Lane::Poll, "n1");
    let five = numbered(5);
    core.step(transmitted(five.clone()));
    core.step(Input::Woken(Lane::Send));
    signed_with(&mut core, Lane::Send, "n2");

    assert_eq!(
        core.step(Input::Leave(alloc::vec![7, 9])),
        [
            let_go(&[&five]),
            of_person(PersonEvent::Ended { by: EndedBy::Leave }),
            within(Lane::Poll, Duration::ZERO),
            within(Lane::Send, Duration::ZERO),
        ]
    );
    let draws = || Effect::Ask(Lane::Send, Task::Draw);
    assert_eq!(
        core.step(failed(Lane::Send)),
        [counted(ExchangeOutcome::NoResponse), draws()]
    );
    let names = |request: &HttpsRequest| {
        assert_eq!(request.method, RequestMethod::Delete);
        assert!(request.body.is_empty());
        field_value(&request.headers, IF_MATCH_HEADER)
    };
    let leave = signed_with(&mut core, Lane::Send, "n3");
    assert_eq!(names(&leave), Some(entity_tag(7)));
    let refused = || counted(ExchangeOutcome::Unauthorized);
    assert_eq!(
        core.step(answered(Lane::Send, stale(&fresh(5)))),
        [refused(), draws()]
    );
    let again = signed_with(&mut core, Lane::Send, "n4");
    assert_eq!(names(&again), Some(entity_tag(7)));
    assert_eq!(signs(&again), Some(fresh(5)));
    assert_eq!(
        core.step(answered(Lane::Send, stale(&fresh(6)))),
        [refused(), draws()],
        "not a third time: the next one's"
    );
    let next = signed_with(&mut core, Lane::Send, "n5");
    assert_eq!(names(&next), Some(entity_tag(9)));
    assert_eq!(
        core.step(answered(Lane::Send, status(412, &[]))),
        [fenced()]
    );
    assert_eq!(
        core.step(failed(Lane::Poll)),
        [counted(ExchangeOutcome::NoResponse)],
        "nobody is polled for"
    );

    let mut core = signed_in();
    assert_eq!(
        core.step(Input::Leave(alloc::vec![7])),
        [
            let_go(&[]),
            of_person(PersonEvent::Ended { by: EndedBy::Leave }),
            within(Lane::Poll, Duration::ZERO),
            wait_ms(Lane::Send, 0),
        ]
    );
    assert_eq!(core.step(Input::Stop), [lost()]);
    assert_eq!(
        carried(&core.step(Input::Woken(Lane::Send))).method,
        RequestMethod::Delete
    );
    assert_eq!(
        core.step(answered(Lane::Send, ok(None, &[]))),
        [
            counted(ExchangeOutcome::Ok),
            Effect::Ask(Lane::Send, Task::Stop),
        ]
    );
}

/// The invariant of the amendment of 2026-12-27: what waits belongs to whoever it was sent for, and is
/// carried for nobody else. A client takes an envelope only from a machine that knows who acts by
/// now: not one sent for the person before, for nobody while a person stands, or for whoever comes
/// next; and none while nobody may act. Where an instance may act for nobody, what it sends as nobody
/// waits for its join. Red if `takes_from` takes one the endpoint sent before it was told of a
/// change, which the next person would then be the sender of.
#[test]
fn a_client_takes_only_what_was_sent_for_whoever_acts() {
    let takes = |core: &ClientCore| [None, Some(7), Some(9)].map(|acts| core.takes_from(acts));
    let mut core = ClientCore::new(people(PersonProof::Required));
    assert_eq!(takes(&core), [false, false, false], "nobody may act");
    core.step(Input::Started);
    core.step(prove(7));
    core.step(Input::Woken(Lane::Send));
    core.step(answered(Lane::Send, ok(None, &[])));
    assert_eq!(takes(&core), [false, true, false]);
    core.step(prove(9));
    core.step(Input::Woken(Lane::Send));
    assert_eq!(
        takes(&core),
        [false, true, false],
        "the next is not confirmed"
    );
    core.step(answered(Lane::Send, ok(None, &[])));
    assert_eq!(takes(&core), [false, false, true]);
    core.step(Input::Leave(alloc::vec![9]));
    assert_eq!(takes(&core), [false, false, false], "whoever stood left");

    let accepted = ClientCore::new(people(PersonProof::Accepted));
    assert_eq!(takes(&accepted), [true, false, false]);
    assert_eq!(takes(&ClientCore::new(settings())), [true, true, true]);
}

/// A client that stops holds the incarnation of its person no more, so their time is over here with
/// it, and what waited is told as let go of and not handed back, since whoever comes next would send
/// it again as theirs. Where the shell's store keeps the membership the next client goes on for them.
/// Red if `stop` hands a person's envelopes back, or ends one a store still holds.
#[test]
fn a_client_that_stops_ends_the_person_it_holds() {
    let five = numbered(5);
    let mut core = signed_in();
    core.step(transmitted(five.clone()));
    assert_eq!(
        core.step(Input::Stop),
        [
            let_go(&[&five]),
            of_person(PersonEvent::Ended { by: EndedBy::Leave }),
            lost(),
            Effect::Ask(Lane::Send, Task::Stop),
        ]
    );
    let mut kept = ClientCore::new(holding(true));
    kept.step(transmitted(five.clone()));
    assert_eq!(
        kept.step(Input::Stop)[..2],
        [unsent(&five), lost()],
        "the store holds it for the person"
    );
}

fn subscribe(value: &str, ends: bool) -> Input {
    Input::Subscribe {
        value: value.to_string(),
        session_key: None,
        ends,
    }
}

/// docs/adr/0152, D6: a machine that goes on past the person it acted for is told that each value it
/// subscribed to for them comes no more, however their time ended, after it was told that it did, and
/// then holds none; one it had asked to end is not told. Where the shell's store keeps the membership
/// the machine ends with its person, and nothing is told of the next one's. Red if `part` lets the
/// subscriptions go in silence: the machine shows the last value for as long as it runs.
#[test]
fn what_was_subscribed_to_for_a_person_is_told_as_ended_with_them() {
    let ended = [
        told(LinkEvent::Unsubscribed(
            "cloud".to_string(),
            "board".to_string(),
            SUBSCRIBER_LEFT.to_string(),
        )),
        told(LinkEvent::ValuesHeld("cloud".to_string(), Holding::new())),
    ];
    let of_values = |effects: Vec<Effect>| -> Vec<Effect> {
        let over = effects
            .iter()
            .position(|effect| {
                matches!(
                    effect,
                    Effect::Tell(LinkEvent::Person(_, PersonEvent::Ended { .. }))
                )
            })
            .expect("their time is over");
        let is_of_values = |effect: &Effect| {
            matches!(
                effect,
                Effect::Tell(LinkEvent::Unsubscribed(..) | LinkEvent::ValuesHeld(..))
            )
        };
        assert!(!effects[..over].iter().any(is_of_values), "{effects:?}");
        effects.into_iter().filter(is_of_values).collect()
    };
    let subscribed = |mut core: ClientCore| {
        core.step(subscribe("board", false));
        core.step(subscribe("tasks", false));
        core.step(subscribe("tasks", true));
        core.step(Input::Woken(Lane::Send));
        core.step(answered(Lane::Send, ok(None, &[])));
        core
    };
    let mut left = subscribed(signed_in());
    assert_eq!(of_values(left.step(Input::Leave(alloc::vec![7]))), ended);
    let mut stopped = subscribed(signed_in());
    assert_eq!(of_values(stopped.step(Input::Stop)), ended);
    let mut fenced = subscribed(signed_in());
    assert_eq!(
        of_values(fenced.step(answered(Lane::Poll, status(412, &[])))),
        ended
    );
    let mut followed = subscribed(signed_in());
    followed.step(prove(9));
    followed.step(Input::Woken(Lane::Send));
    assert_eq!(
        of_values(followed.step(answered(Lane::Send, ok(None, &[])))),
        ended
    );

    let mut kept = ClientCore::new(holding(true));
    kept.step(Input::Started);
    kept.step(Input::Woken(Lane::Poll));
    let mut kept = subscribed(kept);
    assert_eq!(
        of_values(kept.step(answered(Lane::Poll, status(412, &[])))),
        ended[1..]
    );
}

/// docs/adr/0152, D6: a subscription asked for while nobody is signed in waits, as a machine that is
/// shown before anyone signs in asks for what it shows, and is the first person's who signs in: the
/// exchange of their proof carries nothing of it, and the first one under their incarnation names it.
/// Red if a first person ends it, or it is named under no incarnation.
#[test]
fn a_subscription_asked_while_nobody_is_signed_in_is_the_first_persons() {
    let mut core = ClientCore::new(people(PersonProof::Required));
    core.step(Input::Started);
    core.step(subscribe("board", false));
    core.step(prove(7));
    assert_eq!(core.step(Input::Woken(Lane::Send)), [proof_of(7)]);
    let effects = core.step(answered(Lane::Send, ok(None, &[])));
    assert!(
        effects.contains(&of_person(PersonEvent::SignedIn { incarnation: 7 })),
        "{effects:?}"
    );
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::Tell(LinkEvent::Unsubscribed(..)))),
        "{effects:?}"
    );
    assert_eq!(values_in(&carried(&effects).body), [named(Cursor::Nothing)]);
}
