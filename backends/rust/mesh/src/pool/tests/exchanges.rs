// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What an exchange carried is acknowledged as one or carried again as one, and the pool tells its
//! client of no request that comes again (docs/adr/0248, D5).

use super::away::Fickle;
use super::*;

/// Hand `pool` what one exchange of the client carries, run the sessions it names, and answer
/// whether the exchange is acknowledged.
fn exchange(pool: &Pool<Rooms, Wire, Clock>, carried: &[Vec<u8>]) -> Acknowledgement {
    pool.acknowledge(&taken_in(pool, carried))
}

/// The receipts of what one exchange of the client carries, handed `pool` with each session it
/// names run.
fn taken_in(pool: &Pool<Rooms, Wire, Clock>, carried: &[Vec<u8>]) -> Vec<Receipt> {
    let mut receipts = Vec::new();
    for bytes in carried {
        let (key, receipt) = pool.receive_with_receipt("client", bytes.clone());
        receipts.push(receipt);
        if let Some(key) = key {
            pool.run(&key);
        }
    }
    receipts
}

/// The requests of the client `wire` was handed an answer to since the last call, each by its
/// number and the status it was answered with.
fn answered(wire: &Wire) -> Vec<(u32, RpcStatus)> {
    wire.take()
        .into_iter()
        .map(|sent| {
            let number = sent.wire_id.and_then(|id| id.last_chunk::<4>().copied());
            (
                u32::from_be_bytes(number.expect("an answer names its request")),
                sent.status.expect("an answer has a status"),
            )
        })
        .collect()
}

/// The `n`th request of the client, which names no session.
fn unkeyed(n: u32) -> Vec<u8> {
    from_client("service.request.join", r#"{"who":"x"}"#, n, true)
}

/// A request whose key another process holds is answered by nothing while its exchange is carried
/// again, and once, by the session that serves it, when the key is given up. What the exchange
/// carried beside it is served at once, and each copy of that is known and answered as the first
/// was. Red if the request is answered `Unavailable` as it is refused: its client is told that it
/// failed, and it is then served.
#[test]
fn a_request_for_a_key_another_process_holds_is_answered_once_it_is_served() {
    let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
    let (first, _) = pool("p1", &store, &clock, &probe);
    let (second, wire) = pool("p2", &store, &clock, &probe);
    deliver(&first, join("r1", 1));

    let carried = [join("r1", 2), join("r2", 3)];
    for _ in 0..2 {
        assert_eq!(exchange(&second, &carried), Acknowledgement::Withheld);
        assert_eq!(answered(&wire), [(3, RpcStatus::Ok)]);
        let errors = second.take_errors();
        assert!(
            matches!(
                errors.as_slice(),
                [PoolError::LeaseHeld { key, .. }, PoolError::Dropped { key: of, .. }]
                    if key == "r1" && of == "r1"
            ),
            "{errors:?}"
        );
    }

    let stopped = first.stop(Instant::now() + Duration::from_secs(5));
    assert_eq!(stopped.saved, ["r1"], "{:?}", stopped.not_saved);
    assert_eq!(exchange(&second, &carried), Acknowledgement::Given);
    assert_eq!(answered(&wire), [(2, RpcStatus::Ok), (3, RpcStatus::Ok)]);
    assert_eq!(
        (stored_members(&store, "r1"), stored_members(&store, "r2")),
        (2, 1),
        "each request was taken in once"
    );
}

/// To a client that goes on without some of what it carried, the pool names the request whose key
/// another process holds, and acknowledges the rest: what a session took in, and what it refused
/// for good, answered once with it (docs/adr/0248, D5, the amendment of 2026-12-28). Red if one
/// key held elsewhere withholds the acknowledgement of all, or if the request is told refused.
#[test]
fn what_no_session_took_in_is_named_and_the_rest_is_acknowledged() {
    let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
    let (first, _) = pool("p1", &store, &clock, &probe);
    let (second, wire) = pool("p2", &store, &clock, &probe);
    deliver(&first, join("r1", 1));

    let carried = [join("r2", 2), join("r1", 3), unkeyed(4)];
    let receipts = taken_in(&second, &carried);
    assert_eq!(
        second.acknowledge_in_part(&receipts),
        (Acknowledgement::Given, vec![1])
    );
    assert_eq!(
        answered(&wire),
        [(2, RpcStatus::Ok), (4, RpcStatus::InvalidArgument)]
    );
    assert_eq!(receipts[1].fate(), Fate::Lost);

    first.stop(Instant::now() + Duration::from_secs(5));
    let again = taken_in(&second, &carried[1..2]);
    assert_eq!(
        second.acknowledge_in_part(&again),
        (Acknowledgement::Given, Vec::new())
    );
    assert_eq!(answered(&wire), [(3, RpcStatus::Ok)]);
}

/// Where the store was away for one envelope, or the host did not hand the pool one, nothing of the
/// exchange is acknowledged and nothing is named: what else it carried may not be kept either. Red
/// if `acknowledge_in_part` names each envelope that is lost.
#[test]
fn an_exchange_the_store_was_away_for_is_named_nothing_of() {
    let (inner, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
    let store = Fickle::over(inner, &clock);
    let (pool, wire) = pool_of(
        rooms_durable(16, 600_000),
        "p1",
        Arc::clone(&store),
        &clock,
        &probe,
    );
    store.go(true);
    let receipts = taken_in(&pool, &[join("r1", 1)]);
    let withheld = (Acknowledgement::Withheld, Vec::new());
    assert_eq!(pool.acknowledge_in_part(&receipts), withheld);
    store.go(false);
    pool.take_errors();

    let mut receipts = taken_in(&pool, &[join("r1", 1), unkeyed(2)]);
    receipts.push(Receipt::untaken());
    assert_eq!(pool.acknowledge_in_part(&receipts), withheld);
    assert_eq!(receipts[1].fate(), Fate::Lost, "its answer waits");
    assert!(wire.take().is_empty());
}

/// A request the pool refuses for good is answered by the exchange that acknowledges it: one whose
/// key cannot be read, which no session is asked for, and one whose session cannot be built, which
/// its run finds. An exchange carried again for another envelope tells of neither, and each is
/// answered once after it. Red if a refusal is sent as it is made: the first exchange then tells of
/// two requests that come again.
#[test]
fn a_request_refused_for_good_is_answered_with_the_exchange_that_acknowledges_it() {
    let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
    let (first, _) = pool("p1", &store, &clock, &probe);
    let (second, wire) = pool("p2", &store, &clock, &probe);
    deliver(&first, join("r1", 1));
    let lease = store
        .acquire("r2", "p0", LEASE_TTL_MS, clock.at())
        .expect("a key no process holds");
    store
        .write("r2", &Write::put(b"no checkpoint", None, 0, lease.fence))
        .expect("kept as it is given");
    store.release("r2", lease.fence).expect("given up");

    let carried = [unkeyed(2), join("r2", 3), join("r1", 4)];
    assert_eq!(exchange(&second, &carried), Acknowledgement::Withheld);
    let told = answered(&wire);
    assert!(
        told.is_empty(),
        "told of requests that come again: {told:?}"
    );

    first.stop(Instant::now() + Duration::from_secs(5));
    assert_eq!(exchange(&second, &carried), Acknowledgement::Given);
    assert_eq!(
        answered(&wire),
        [
            (4, RpcStatus::Ok),
            (2, RpcStatus::InvalidArgument),
            (3, RpcStatus::InternalError)
        ]
    );
}

/// An exchange one envelope of which the host did not hand the pool is not acknowledged, and one
/// acknowledged is answered once however often it is asked. Red if the pool answers a refused
/// request by the receipts it was given alone, or sends an answer again.
#[test]
fn an_exchange_is_acknowledged_whole_and_answered_once() {
    let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
    let (pool, wire) = pool("p1", &store, &clock, &probe);
    let refused = |n| pool.receive_with_receipt("client", unkeyed(n)).1;

    let left = [refused(1), Receipt::untaken()];
    assert_eq!(pool.acknowledge(&left), Acknowledgement::Withheld);
    assert_eq!(left[0].fate(), Fate::Lost);
    assert!(wire.take().is_empty());

    let whole = [refused(1)];
    for _ in 0..2 {
        assert_eq!(pool.acknowledge(&whole), Acknowledgement::Given);
        assert_eq!(whole[0].fate(), Fate::Settled);
    }
    assert_eq!(answered(&wire), [(1, RpcStatus::InvalidArgument)]);
    assert_eq!(pool.acknowledge(&[]), Acknowledgement::Given);
}

/// The answers of an exchange to a client with an outbox are appended to it together, and none is
/// while the store is away: the exchange is not acknowledged, and its copy is answered whole. Red if
/// it is acknowledged with an answer no store keeps, or if one of the two is kept twice.
#[test]
fn answers_the_store_does_not_keep_withhold_the_acknowledgement() {
    let (inner, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
    let store = Fickle::over(inner.clone(), &clock);
    let (pool, wire) = pool_of(
        rooms_durable(16, 600_000),
        "p1",
        Arc::clone(&store),
        &clock,
        &probe,
    );
    let carried = [unkeyed(1), unkeyed(2)];
    store.go(true);
    assert_eq!(exchange(&pool, &carried), Acknowledgement::Withheld);
    let errors = pool.take_errors();
    assert!(
        matches!(errors.as_slice(), [PoolError::NotAnswered { peer, .. }] if peer == "client"),
        "{errors:?}"
    );
    store.go(false);
    assert!(outboxed(&inner).is_empty());

    assert_eq!(exchange(&pool, &carried), Acknowledgement::Given);
    let answer = "service.response.join".to_string();
    assert_eq!(outboxed(&inner), [(1, answer.clone()), (2, answer)]);
    assert!(wire.take().is_empty(), "an outbox carries what it holds");
}

/// An exchange one envelope of which was made under an ended incarnation is fenced, whatever became
/// of the others, and tells of none of them: its instance ends each request it waits on itself
/// (docs/adr/0113, D5). Red if a request refused beside it is answered.
#[test]
fn a_fenced_exchange_tells_of_no_request_it_carried() {
    let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
    let (pool, _wire) = open_pool(&store, &clock, &probe);
    let first = joined(&store, "phone/a1", "n1", &clock);
    let second = joined(&store, "phone/a1", "n2", &clock);
    let standing = Standing {
        incarnation: second,
        mark: 1,
        behind: None,
    };
    let long = "r".repeat(17);
    let receipts: Vec<Receipt> = [(long.as_str(), 1), ("r1", 2)]
        .into_iter()
        .map(|(room, n)| {
            let bytes = from_instance("a1", room, n);
            let (key, receipt) = pool.receive_member("phone/a1", first, standing, bytes);
            if let Some(key) = key {
                pool.run(&key);
            }
            receipt
        })
        .collect();
    assert_eq!(
        [receipts[0].fate(), receipts[1].fate()],
        [Fate::Answered, Fate::Fenced { current: second }]
    );
    assert_eq!(
        pool.acknowledge(&receipts),
        Acknowledgement::Fenced { current: second }
    );
    assert_eq!(receipts[0].fate(), Fate::Lost);
    assert!(outboxed_of(&store, "phone/a1").is_empty());
}
