// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A machine that needs several parts of its store at once (docs/adr/0107, D3): each write of a
//! session keeps what every part of it holds or nothing of any.

use super::asking::FROM_CLIENT;
use super::failing::HalfDown;
use super::queuing::{over_store_to, queue};
use super::*;
use crate::queues::Queues;
use sce_rust_runtime::saved_state::BlobPlace;
use sce_rust_session_store::blob::{BlobHandles, Holder};
use sce_rust_session_store::QueueStore;

/// The lobby, bound over the store to the rooms, at most two envelopes in its queue to them, and
/// to the instances of `phone`.
const LOBBY: Machine = Machine {
    name: "lobby",
    peers: &[FROM_CLIENT, over_store_to("rooms", 2)],
    open_peers: &[PHONE],
    ..ROOMS
};

/// The rooms, bound to the lobby over the store.
const FAR_ROOMS: Machine = Machine {
    peers: &[FROM_CLIENT, over_store_to("lobby", 1_024)],
    ..ROOMS
};

/// A pool of `machine` over `store`, joined to the store bindings of the process by `queues`.
fn both(
    machine: Machine,
    store: &Arc<HalfDown>,
    queues: &Arc<Queues>,
    clock: &Clock,
    probe: &Arc<Probe>,
) -> Pool<Rooms, Wire, Clock> {
    let pool = Pool::new(
        machine,
        PoolConfig {
            owner: "p1".to_string(),
            lease_ttl_ms: LEASE_TTL_MS,
            renew_every_ms: 3_000,
        },
        Rooms {
            probe: Arc::clone(probe),
        },
        PoolStores::of(Arc::clone(store))
            .members()
            .queues(Arc::clone(queues)),
        Wire::default(),
        clock.clone(),
        sce_rust_metrics::none(),
    )
    .unwrap_or_else(|error| panic!("a pool of {}: {error:?}", machine.name));
    pool.peer_ready("client");
    pool
}

/// docs/adr/0113, D5, with docs/adr/0182, D2, D3 and D6: a session that took in an envelope of a
/// queue and one of an instance keeps nothing of either once the instance's incarnation ended
/// before the write. The write is refused whole: the answer it queued for the sender is not
/// appended and its place in the window is given back, and the envelope of the queue is handed
/// again and taken in once. Red if the refused session's places are kept, which narrows the queue
/// by one for good, or if its row is passed as taken in, which loses it.
#[test]
fn a_write_refused_for_an_ended_incarnation_gives_the_queues_row_and_places_back() {
    let (store, queues) = (MemoryStore::new(), Queues::new());
    let (clock, probe) = (Clock::new(), Arc::new(Probe::default()));
    let handle = |machine: &str| {
        Arc::new(HalfDown {
            inner: store.of_machine(machine),
            ..HalfDown::default()
        })
    };
    let (in_lobby, in_rooms) = (handle("lobby"), handle("rooms"));
    let lobby = both(LOBBY, &in_lobby, &queues, &clock, &probe);
    let rooms = both(FAR_ROOMS, &in_rooms, &queues, &clock, &probe);
    let first = joined(&in_lobby.inner, "phone/a1", "n1", &clock);
    lobby.peer_ready("phone/a1");
    let depth = |sender: &str, receiver: &str| {
        store
            .queue_depth(queue(sender, receiver))
            .expect("the queue's depth")
    };

    deliver(
        &rooms,
        from_client(
            "forward",
            r#"{"room":"r9","to":"lobby","join":"r1"}"#,
            1,
            false,
        ),
    );
    assert_eq!(depth("rooms", "lobby"), 1, "r9 asks to join r1");
    assert_eq!(lobby.read_queues(), ["r1"]);
    let standing = Standing {
        incarnation: first,
        mark: 1,
        behind: None,
    };
    let (key, asked) =
        lobby.receive_member("phone/a1", first, standing, from_instance("a1", "r1", 1));
    assert_eq!(key.as_deref(), Some("r1"));
    in_lobby.unsaved.store(true, Ordering::SeqCst);
    assert_eq!(lobby.run("r1"), Ran::StoreAway);
    assert_eq!(lobby.run("r1"), Ran::StoreAway);
    assert_eq!(
        asked.fate(),
        Fate::Pending,
        "both ran, and no save held them"
    );
    let errors = lobby.take_errors();
    assert!(
        errors
            .iter()
            .all(|error| matches!(error, PoolError::Store { .. })),
        "{errors:?}"
    );

    joined(&in_lobby.inner, "phone/a1", "n2", &clock);
    in_lobby.unsaved.store(false, Ordering::SeqCst);
    lobby.run("r1");
    assert_eq!(asked.fate(), Fate::Lost, "its incarnation ended");
    let errors = lobby.take_errors();
    assert!(
        matches!(errors.as_slice(), [PoolError::Fenced { key, .. }] if key == "r1"),
        "{errors:?}"
    );
    assert!(
        SessionStore::get(&in_lobby.inner, "r1")
            .expect("read")
            .is_none(),
        "nothing of the run is kept"
    );
    assert_eq!(depth("lobby", "rooms"), 0, "no answer was appended");
    assert_eq!(depth("rooms", "lobby"), 1, "the row was not taken in");
    let to_rooms = queue("lobby", "rooms");
    // A notice is given a place while the queue counts fewer than twice its window.
    let free = (0..8)
        .take_while(|_| {
            queues
                .reserve_notice(&*in_lobby, to_rooms, 1)
                .expect("the depth read")
        })
        .count();
    assert_eq!(free, 2, "both places of the queue are free");
    queues.unreserve(to_rooms, free);

    assert_eq!(lobby.read_queues(), ["r1"], "it is handed again");
    lobby.run("r1");
    assert_eq!(stored_members(&in_lobby.inner, "r1"), 1, "r9 alone joined");
    assert_eq!(depth("lobby", "rooms"), 1, "r9 is answered");
    assert!(lobby.read_queues().is_empty());
    assert_eq!(depth("rooms", "lobby"), 0, "the row was taken in");
    assert_eq!(rooms.read_queues(), ["r9"]);
    rooms.run("r9");
    assert_eq!(*lock(&probe.unhandled), ["service.response.join"], "once");
    assert!(lobby.take_errors().is_empty() && rooms.take_errors().is_empty());
}

/// A machine whose one variable is a reference to a blob.
static PICTURES: BlobPlaces = BlobPlaces {
    variables: &[BlobPlace {
        of: "picture",
        path: &[],
    }],
    events: &[],
    requests: &[],
    children: &[],
};

/// The rooms, whose states hold references to blobs at `places`.
struct Pictured {
    rooms: Rooms,
    places: &'static BlobPlaces,
}

impl SessionFactory<Wire, Clock> for Pictured {
    type Machine = <Rooms as SessionFactory<Wire, Clock>>::Machine;

    fn blobs(&self) -> &'static BlobPlaces {
        self.places
    }

    fn start(
        &self,
        tenure: &Arc<Tenure>,
        endpoint: &SessionEndpoint<Wire, Clock>,
        wall_now_ms: u64,
    ) -> Result<Self::Machine, String> {
        self.rooms.start(tenure, endpoint, wall_now_ms)
    }

    fn restore(
        &self,
        tenure: &Arc<Tenure>,
        state: &SavedState,
        endpoint: &SessionEndpoint<Wire, Clock>,
        wall_now_ms: u64,
    ) -> Result<Self::Machine, String> {
        self.rooms.restore(tenure, state, endpoint, wall_now_ms)
    }
}

/// Handles that spell out their holder and their blob, in place of a key's.
struct Spelled;

impl BlobHandles for Spelled {
    fn handle(&self, holder: Holder<'_>, address: &Address) -> String {
        alloc::format!("{holder:?} {address:?}")
    }
}

/// docs/adr/0107, D3: a machine is pooled exactly when its store was given with every part it
/// needs, and the refusal names all that is missing, for each of the needs a machine may have and
/// each of the ways a store may be given. Red if a part is forgotten, so that
/// what the machine makes of it is lost, or if only the first missing one is named.
#[test]
fn a_pool_is_refused_by_every_part_of_its_store_that_is_missing() {
    const WITH_LINK: &[Peer] = &[FROM_CLIENT];
    const WITH_STORE: &[Peer] = &[FROM_CLIENT, over_store_to("lobby", 1_024)];
    let made_of = |parts: u8| {
        move |part: StorePart| {
            let at = StorePart::EVERY.iter().position(|every| *every == part);
            parts & (1 << at.expect("a part of every")) != 0
        }
    };
    let made =
        |machine: Machine, places: &'static BlobPlaces, given: &dyn Fn(StorePart) -> bool| {
            let store = Arc::new(MemoryStore::new().of_machine(machine.name));
            let mut stores = PoolStores::of(store);
            if given(StorePart::Members) {
                stores = stores.members();
            }
            if given(StorePart::Values) {
                stores = stores.values();
            }
            if given(StorePart::Queues) {
                stores = stores.queues(Queues::new());
            }
            if given(StorePart::Journal) {
                stores = stores.journal();
            }
            if given(StorePart::Blobs) {
                stores = stores.blobs(Arc::new(Spelled));
            }
            Pool::new(
                machine,
                PoolConfig {
                    owner: "p1".to_string(),
                    lease_ttl_ms: LEASE_TTL_MS,
                    renew_every_ms: 3_000,
                },
                Pictured {
                    rooms: Rooms {
                        probe: Arc::new(Probe::default()),
                    },
                    places,
                },
                stores,
                Wire::default(),
                Clock::new(),
                sce_rust_metrics::none(),
            )
            .map(|_| ())
        };
    let missing =
        |machine: Machine, places: &'static BlobPlaces, given: &dyn Fn(StorePart) -> bool| {
            match made(machine, places, given) {
                Ok(()) => Vec::new(),
                Err(PoolConfigError::Missing { machine, parts }) => {
                    assert_eq!(machine, "rooms");
                    assert!(!parts.is_empty(), "a refusal names what is missing");
                    parts
                }
                Err(other) => panic!("another refusal: {other:?}"),
            }
        };
    let every = 1 << StorePart::EVERY.len();
    for needs in 0..every {
        let needed = made_of(needs);
        let places: &BlobPlaces = if needed(StorePart::Blobs) {
            &PICTURES
        } else {
            &BlobPlaces::NONE
        };
        let machine = Machine {
            peers: if needed(StorePart::Queues) {
                WITH_STORE
            } else {
                WITH_LINK
            },
            open_peers: if needed(StorePart::Members) {
                &[PHONE]
            } else {
                &[]
            },
            sessions: Some(Sessions {
                follows: if needed(StorePart::Journal) {
                    crate::peers::Follows {
                        journals: &["tellers"],
                        entries: &[],
                    }
                } else {
                    crate::peers::Follows::NONE
                },
                subscribable: if needed(StorePart::Values) {
                    PUBLISHED
                } else {
                    &[]
                },
                ..ROOMS_SESSIONS
            }),
            ..ROOMS
        };
        for gives in 0..every {
            let given = made_of(gives);
            let expected: Vec<StorePart> = StorePart::EVERY
                .into_iter()
                .filter(|part| needed(*part) && !given(*part))
                .collect();
            assert_eq!(
                missing(machine, places, &given),
                expected,
                "needs {needs:05b}, given {gives:05b}"
            );
        }
    }
    // A machine asked at a position reads the journal the position is of, though it follows none.
    let asked = Machine {
        sessions: Some(Sessions {
            position_from: Some("after"),
            ..ROOMS_SESSIONS
        }),
        ..ROOMS
    };
    let none = &BlobPlaces::NONE;
    assert_eq!(missing(asked, none, &|_| false), [StorePart::Journal]);
    assert!(missing(asked, none, &|part| part == StorePart::Journal).is_empty());
}
