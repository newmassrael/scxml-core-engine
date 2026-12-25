// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! An exchange that waits for the store holds up nothing else of the runtime it is served on, a
//! program's liveness route among it (docs/adr/0248, D1).

use super::*;
use crate::https::HttpsTransport;
use sce_rust_session_store::{
    AcquireError, Due, Failure, Lease, LeaseError, MemoryStore, Outbox, PinRow, SessionStore,
    Stored, Write, WriteError, Written,
};

/// How long a test waits for what should come at once before it says that it did not come.
const PROMPTLY: Duration = Duration::from_secs(5);

/// How long an exchange of the phone asks to be held, long enough that the tablet's outbox is being
/// opened when the hold ends.
const HOLD: Duration = Duration::from_secs(1);

/// A call of a store that waits, as one does while another process writes the store's file, until
/// the test lets it go.
#[derive(Default)]
struct Waits {
    call: Mutex<Call>,
    changed: std::sync::Condvar,
}

#[derive(Default)]
struct Call {
    begun: bool,
    let_go: bool,
}

impl Waits {
    /// The store's side: wait, and at most for longer than any test here does.
    fn wait(&self) {
        let mut call = self.call.lock().expect(HELD);
        call.begun = true;
        self.changed.notify_all();
        let _ended = self
            .changed
            .wait_timeout_while(call, PROMPTLY * 6, |call| !call.let_go)
            .expect(HELD);
    }

    /// Whether a call began to wait, waited for.
    fn begun(&self) -> bool {
        let call = self.call.lock().expect(HELD);
        let (call, _) = self
            .changed
            .wait_timeout_while(call, PROMPTLY, |call| !call.begun)
            .expect(HELD);
        call.begun
    }

    fn let_go(&self) {
        self.call.lock().expect(HELD).let_go = true;
        self.changed.notify_all();
    }
}

/// Whether `runtime` runs a task it is handed now, as it must to answer a liveness route.
fn runs_a_task(runtime: &tokio::runtime::Runtime) -> bool {
    let (ran, told) = std::sync::mpsc::channel();
    runtime.spawn(async move {
        let _ = ran.send(());
    });
    told.recv_timeout(PROMPTLY).is_ok()
}

/// The pins of a store one of whose calls waits: the read of a pin when `reads_wait`, and else the
/// keeping of a new one.
struct WaitingPins {
    kept: MemoryCredentials,
    reads_wait: bool,
    waits: Arc<Waits>,
}

impl PinStore for WaitingPins {
    fn pinned(&self, name: &str) -> Result<Option<Vec<u8>>, Failure> {
        if self.reads_wait {
            self.waits.wait();
        }
        self.kept.pinned(name)
    }

    fn pin(&self, name: &str, pin: &[u8]) -> Result<Vec<u8>, Failure> {
        if !self.reads_wait {
            self.waits.wait();
        }
        self.kept.pin(name, pin)
    }

    fn unpin(&self, name: &str) -> Result<bool, Failure> {
        self.kept.unpin(name)
    }

    fn pins(&self) -> Result<Vec<PinRow>, Failure> {
        self.kept.pins()
    }

    fn repin(&self, name: &str, held: &[u8], pin: &[u8]) -> Result<bool, Failure> {
        self.kept.repin(name, held, pin)
    }
}

/// On a runtime of one thread, an exchange whose name's pin is being read, or whose first pin is
/// being kept, waits for the store, and the runtime goes on running what else it is handed. Red
/// while the proof of a name asks the store on the runtime's own thread.
#[test]
fn an_exchange_that_waits_for_its_pin_leaves_the_runtime_to_others() {
    for reads_wait in [true, false] {
        let waits = Arc::new(Waits::default());
        let server = HttpsServer::new(
            ServerSettings::default(),
            Authenticator::Install(Arc::new(WaitingPins {
                kept: MemoryCredentials::new(),
                reads_wait,
                waits: Arc::clone(&waits),
            })),
            |name| name == "phone",
            |_: Vec<LinkEvent>| {},
        )
        .expect("a server");
        let Serving {
            _runtime: runtime,
            server: _,
            address,
            port,
        } = listening_on(server, 1);
        let exchange = std::thread::spawn(move || {
            port.exchange(request_authorized(
                "phone",
                address,
                Vec::new(),
                install(1).as_str(),
            ))
        });
        let begun = waits.begun();
        let others_ran = runs_a_task(&runtime);
        waits.let_go();

        assert!(begun, "the exchange asked the store (reads: {reads_wait})");
        assert!(
            others_ran,
            "the runtime ran nothing while an exchange waited for the store (reads: {reads_wait})"
        );
        let answered = exchange.join().expect("no exchange panicked");
        assert_eq!(answered.expect("a response").status, 200);
    }
}

/// More guesses of one name than are judged at once arrive while the program's check of the first
/// waits: once those are judged and failed, the rest are refused before the check, as ones that
/// come after them are. Red if a guess is let through to the check by the failures counted when it
/// arrived: every one that arrived meanwhile would be judged, whatever the rate.
#[test]
fn guesses_made_at_once_are_judged_no_further_past_their_rate() {
    const PAST: usize = 8;
    let waits = Arc::new(Waits::default());
    let judged = Arc::new(AtomicUsize::new(0));
    let server = HttpsServer::new(
        ServerSettings {
            rates: EdgeRates {
                failed_auth: Some(EdgeRate {
                    interval_ms: 60_000,
                    burst: 1,
                }),
                ..EdgeRates::NONE
            },
            ..ServerSettings::default()
        },
        Authenticator::Bearer(Arc::new({
            let waits = Arc::clone(&waits);
            let judged = Arc::clone(&judged);
            move |_: &str, _: &str| {
                judged.fetch_add(1, Ordering::SeqCst);
                waits.wait();
                false
            }
        })),
        |name| name == "phone",
        |_: Vec<LinkEvent>| {},
    )
    .expect("a server");
    let Serving {
        _runtime,
        server,
        address,
        port,
    } = listening_on(server, 2);
    let guesses: Vec<_> = (0..PROOFS_AT_ONCE + PAST)
        .map(|_| {
            let port = Arc::clone(&port);
            std::thread::spawn(move || port.exchange(request_as("phone", address, Vec::new())))
        })
        .collect();
    let arrived = within_five_seconds(|| {
        server.shared.exchanges.load(Ordering::Acquire) == PROOFS_AT_ONCE + PAST
            && judged.load(Ordering::SeqCst) >= PROOFS_AT_ONCE
    });
    waits.let_go();
    let answered: Vec<u16> = guesses
        .into_iter()
        .map(|guess| guess.join().expect("no exchange panicked"))
        .map(|answered| answered.expect("a response").status)
        .collect();

    assert!(arrived, "every guess was made before the first was judged");
    assert_eq!(judged.load(Ordering::SeqCst), PROOFS_AT_ONCE);
    let of = |status: u16| answered.iter().filter(|given| **given == status).count();
    assert_eq!((of(401), of(429)), (PROOFS_AT_ONCE, PAST), "{answered:?}");
}

/// A store whose opening of the tablet's outbox waits.
struct WaitingOutboxes {
    kept: MemoryStore,
    /// Whether the phone's outbox was asked for.
    phone_opened: AtomicBool,
    waits: Arc<Waits>,
}

impl SessionStore for WaitingOutboxes {
    fn get(&self, key: &str) -> Result<Option<Stored>, Failure> {
        SessionStore::get(&self.kept, key)
    }

    fn write(&self, key: &str, write: &Write<'_>) -> Result<Written, WriteError> {
        self.kept.write(key, write)
    }

    fn due_before(&self, ms: u64, limit: usize) -> Result<Vec<Due>, Failure> {
        self.kept.due_before(ms, limit)
    }

    fn indexed_after(&self, after: Option<&str>, limit: usize) -> Result<Vec<String>, Failure> {
        self.kept.indexed_after(after, limit)
    }

    fn acquire(
        &self,
        key: &str,
        owner: &str,
        ttl_ms: u64,
        now_ms: u64,
    ) -> Result<Lease, AcquireError> {
        self.kept.acquire(key, owner, ttl_ms, now_ms)
    }

    fn renew(&self, key: &str, fence: u64, ttl_ms: u64, now_ms: u64) -> Result<Lease, LeaseError> {
        self.kept.renew(key, fence, ttl_ms, now_ms)
    }

    fn release(&self, key: &str, fence: u64) -> Result<(), LeaseError> {
        self.kept.release(key, fence)
    }

    fn outbox(&self, client: &str) -> Result<Option<Outbox>, Failure> {
        self.kept.outbox(client)
    }

    fn open_outbox(&self, client: &str, incarnation: &str, now_ms: u64) -> Result<Outbox, Failure> {
        if client == "phone" {
            self.phone_opened.store(true, Ordering::SeqCst);
        } else {
            self.waits.wait();
        }
        self.kept.open_outbox(client, incarnation, now_ms)
    }
}

/// On a runtime of one thread, an exchange of the phone is held while the store opens the tablet's
/// outbox: the phone is answered as its hold ends, and the runtime goes on. Red while the table of
/// outboxes is locked for as long as the store works: the phone's exchange looks into it on the
/// runtime's own thread.
#[test]
fn an_outbox_being_opened_holds_up_no_other_clients_exchange() {
    let waits = Arc::new(Waits::default());
    let store = Arc::new(WaitingOutboxes {
        kept: MemoryStore::new(),
        phone_opened: AtomicBool::new(false),
        waits: Arc::clone(&waits),
    });
    let binding = crate::outbox::OutboxBinding {
        window: 8,
        retain_ms: 2_592_000_000,
    };
    let server = HttpsServer::new(
        ServerSettings::default(),
        Authenticator::Bearer(Arc::new(|_: &str, token: &str| token == "t")),
        |name| name == "phone" || name == "tablet",
        |_: Vec<LinkEvent>| {},
    )
    .expect("a server");
    server.keep_outboxes(Arc::new(Outboxes::new(
        Arc::new(crate::commit::Committer::new(
            Arc::clone(&store) as Arc<dyn SessionStore>,
            Duration::ZERO,
        )),
        ["phone", "tablet"]
            .into_iter()
            .map(|client| (client.to_string(), binding))
            .collect(),
    )));
    let Serving {
        _runtime: runtime,
        server: _,
        address,
        port,
    } = listening_on(server, 1);

    let (answer, answered) = std::sync::mpsc::channel();
    let phone = std::thread::spawn({
        let port = Arc::clone(&port);
        let hold_ms = u64::try_from(HOLD.as_millis()).expect("a second");
        move || {
            let _ = answer.send(port.exchange(request_acknowledging(address, 0, None, hold_ms)));
        }
    });
    let phone_opened = within_five_seconds(|| store.phone_opened.load(Ordering::SeqCst));
    let tablet =
        std::thread::spawn(move || port.exchange(request_as("tablet", address, Vec::new())));
    let begun = waits.begun();
    let phone_answered = answered.recv_timeout(HOLD + PROMPTLY);
    let others_ran = runs_a_task(&runtime);
    waits.let_go();
    phone.join().expect("no exchange panicked");
    let tablet_answered = tablet.join().expect("no exchange panicked");

    assert!(phone_opened && begun, "both exchanges asked the store");
    let phone_answered = phone_answered
        .expect("the phone waited past its hold for the tablet's outbox")
        .expect("a response");
    assert_eq!(phone_answered.status, 200);
    assert!(
        others_ran,
        "the runtime ran nothing while an outbox was being opened"
    );
    assert_eq!(tablet_answered.expect("a response").status, 200);
}
