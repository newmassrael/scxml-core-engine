// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A fact that holds decimals (docs/adr/0162, D10): the entry keeps each as the
//! decimal fraction of its type, and the machine that follows the journal, the
//! one that reads a page of it and the session restored from what it saved are
//! each given the same number, 2.50 and never 2.5 or a binary neighbour of it.
//!
//! Two generated machines in a pool each, over one store and by the peer tables
//! of `sce-build/tests/fixtures/followed_decimals/prices_deploy.yaml` (the module
//! `followed_decimals` of the tree `rust-integration`): `price_teller` says the
//! price of an item into its journal, and `price_book` keeps the last one it
//! followed and the last one of the page it read through the reference host. A
//! pool times its store's writes by the host's clock, which
//! `wasm32-unknown-unknown` lacks, so no wasm32 module runs one.

use std::mem::MaybeUninit;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use sce_forge_runtime::codec::Bounded;
use sce_rust_host_features::{
    serve, HttpRequest, HttpResponse, ReferenceHost, ScriptedClock, Shared,
};
use sce_rust_mesh::checkpoint;
use sce_rust_mesh::endpoint::{Environment, Transport, TransportFailure};
use sce_rust_mesh::generated::envelope::Envelope;
use sce_rust_mesh::generated::pattern_kind::PatternKind;
use sce_rust_mesh::generated::payload_codec::PayloadCodec;
use sce_rust_mesh::peers::Machine;
use sce_rust_mesh::pool::{Pool, PoolConfig, PoolStores};
use sce_rust_mesh::served::{Served, SessionHost};
use sce_rust_runtime::json::Value;
use sce_rust_runtime::saved_state::PersistentPolicy;
use sce_rust_runtime::Engine;
use sce_rust_session_store::{JournalStore, MemoryStore, Tenure};
use sce_rust_tests::integration::followed_decimals::price_book_sm::PriceBookPolicy;
use sce_rust_tests::integration::followed_decimals::price_teller_sm::PriceTellerPolicy;

// The modules `price_book_mesh_peers` and `price_teller_mesh_peers`, from the files the tree placed
// in OUT_DIR.
include!(concat!(env!("OUT_DIR"), "/followed_decimals.rs"));

use price_book_mesh_peers::MACHINE as BOOK;
use price_teller_mesh_peers::MACHINE as TELLER;

const CLIENT: &str = "price_client";

/// The item each test prices, which is the key of its session of [`BOOK`]; the one of [`TELLER`]
/// that says its prices is the client's.
const ITEM: &str = "tea";

/// The wall clock a test starts at.
const START_MS: u64 = 1_700_000_000_000;

/// How long a process holds a session's lease at a time.
const LEASE_MS: u64 = 10_000;

/// A clock the test moves and ids that never repeat, which every pool of a test shares.
#[derive(Clone)]
struct Clock {
    now: Arc<AtomicU64>,
    ids: Arc<AtomicU64>,
}

impl Environment for Clock {
    fn now_ms(&mut self) -> i64 {
        i64::try_from(self.now.load(Ordering::SeqCst)).expect("a moment an i64 counts")
    }

    fn now_unix_ms(&mut self) -> u64 {
        self.now.load(Ordering::SeqCst)
    }

    fn envelope_id(&mut self) -> [u8; 16] {
        let mut id = [0xA5; 16];
        id[8..].copy_from_slice(&self.ids.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        id
    }

    fn jitter_draw(&mut self) -> i64 {
        0
    }
}

/// The link of a pool whose machine answers nobody.
struct Silent;

impl Transport for Silent {
    fn transmit(&mut self, peer: &str, _bytes: &[u8]) -> Result<(), TransportFailure> {
        unreachable!("neither machine sends: nothing goes to {peer}")
    }

    fn transmit_to(
        &mut self,
        peer: &str,
        member: &str,
        _bytes: &[u8],
    ) -> Result<(), TransportFailure> {
        unreachable!("neither machine binds a causal group: {member} of {peer}")
    }
}

/// The network of the reference host, which no operation of these machines reaches.
struct NoNetwork;

impl sce_rust_host_features::Transport for NoNetwork {
    fn exchange(
        &mut self,
        _: &HttpRequest,
    ) -> Result<Option<HttpResponse>, sce_rust_host_features::TransportFailure> {
        unreachable!("no machine of this test makes an exchange")
    }
}

/// What the deployment gives each session: its machine, served by the reference host, whose journal
/// is the store the pools keep theirs in.
struct Serving {
    host: Shared<NoNetwork>,
}

macro_rules! served_by_the_reference_host {
    ($($policy:ty),*) => {$(
        impl SessionHost<$policy> for Serving {
            fn build_policy<'s>(
                &self,
                _tenure: &Arc<Tenure>,
                slot: &'s mut MaybeUninit<$policy>,
            ) -> Result<&'s mut $policy, String> {
                Ok(<$policy>::new_in_place(slot))
            }

            fn register(&self, _tenure: &Arc<Tenure>, engine: &mut Engine<$policy>) {
                serve(engine, &self.host);
            }
        }
    )*};
}

served_by_the_reference_host!(PriceTellerPolicy, PriceBookPolicy);

/// One process that serves a machine. Dropped where it stands, it is killed: nothing is saved, and
/// its lease runs out.
type Process<P> = Pool<Served<P, Serving>, Silent, Clock>;

/// What outlives a process: the store that keeps the sessions and the journal, and the clock; and
/// how many envelopes the client sent.
struct World {
    store: MemoryStore,
    clock: Clock,
    sent: u8,
}

impl World {
    fn new() -> Self {
        Self {
            store: MemoryStore::new(),
            clock: Clock {
                now: Arc::new(AtomicU64::new(START_MS)),
                ids: Arc::new(AtomicU64::new(0)),
            },
            sent: 0,
        }
    }

    /// The process `owner`, which serves `machine`, whose policy is `P`, over the world's store.
    fn process<P>(&self, machine: Machine, owner: &str) -> Process<P>
    where
        P: PersistentPolicy,
        Serving: SessionHost<P>,
        Engine<P>: Send,
    {
        let store = Arc::new(self.store.of_machine(machine.name));
        let mut host = ReferenceHost::new(Box::new(ScriptedClock::new()), NoNetwork);
        host.set_journal_store(Arc::clone(&store) as Arc<dyn JournalStore>);
        Pool::new(
            machine,
            PoolConfig {
                owner: owner.to_string(),
                lease_ttl_ms: LEASE_MS,
                renew_every_ms: LEASE_MS / 2,
            },
            Served::new(Serving {
                host: Arc::new(Mutex::new(host)),
            }),
            PoolStores::of(store).journal(),
            Silent,
            self.clock.clone(),
            sce_rust_metrics::none(),
        )
        .unwrap_or_else(|error| panic!("a pooled machine: {error:?}"))
    }

    /// The client hands `teller` the event `event` of [`ITEM`] with `fields` beside the item, and
    /// its session is run.
    fn tell(&mut self, teller: &Process<PriceTellerPolicy>, event: &str, fields: &str) {
        self.sent += 1;
        let id = [self.sent; 16];
        let data = format!(r#"{{"item":"{ITEM}"{fields}}}"#);
        let envelope = Envelope {
            id: (&id).into(),
            source: Bounded::try_from(CLIENT).expect("a peer's name fits an envelope"),
            event_type: Bounded::try_from(event).expect("an event's name fits an envelope"),
            pattern: PatternKind::FireForget,
            datacontenttype: PayloadCodec::Json,
            data: Bounded::try_from(data.as_bytes()).expect("the event's data fits an envelope"),
            ..Envelope::new()
        };
        let key = teller.receive(CLIENT, envelope.encode_to_vec());
        assert_eq!(
            key.as_deref(),
            Some(CLIENT),
            "{event}: the client's session"
        );
        teller.run(CLIENT);
        let errors = teller.take_errors();
        assert!(errors.is_empty(), "{event}: {errors:?}");
    }

    /// The value the saved session of [`BOOK`] keeps in its variable `id`.
    fn kept(&self, id: &str) -> Value {
        checkpoint::load(&self.store.of_machine(BOOK.name), ITEM)
            .expect("the store is read")
            .expect("the session was saved")
            .checkpoint
            .state
            .variable(id)
            .unwrap_or_else(|refusal| panic!("{refusal:?}"))
            .clone()
    }
}

/// Hand `book` every entry of the journal it has not taken in.
fn follow(book: &Process<PriceBookPolicy>) {
    loop {
        let keys = book.follow();
        if keys.is_empty() {
            break;
        }
        for key in keys {
            book.run(&key);
        }
    }
    let errors = book.take_errors();
    assert!(errors.is_empty(), "{errors:?}");
}

/// A decimal as the saved state holds it: its canonical text.
fn decimal(text: &str) -> Value {
    Value::Text(text.to_string())
}

/// The bytes of an entry are the record's one CBOR form, each decimal in it the fraction
/// `4([-s, c])`: the amount 250 hundredths and the rate 25 thousandths. Red if an entry keeps the
/// text, a float, or the fraction reduced to fewer digits than the type's scale.
#[test]
fn an_entry_keeps_each_decimal_as_the_fraction_of_its_type() {
    let mut world = World::new();
    let teller = world.process::<PriceTellerPolicy>(TELLER, "t1");
    world.tell(&teller, "price.put", r#","amount":"2.50","rate":"0.025""#);
    let page = world.store.after(0, 8).expect("the journal is read");
    let entry = page.entries.first().expect("the fact stands");
    assert_eq!(entry.schema, "price.set");
    let mut record = vec![0xa3];
    record.extend(b"\x64item\x63tea");
    record.extend(b"\x64rate\xc4\x82\x22\x18\x19");
    record.extend(b"\x66amount\xc4\x82\x21\x18\xfa");
    assert_eq!(entry.data, record);
}

/// The follower holds the numbers the fact was said with, a page it reads holds them again, and a
/// session restored in another process goes on with them. Red if the followed entry, the page or the
/// restored state gives a number of another value or of fewer digits, and if a fact of no decimal
/// beside them is not read.
#[test]
fn a_follower_a_page_and_a_restore_give_the_same_number() {
    let mut world = World::new();
    let teller = world.process::<PriceTellerPolicy>(TELLER, "t1");
    let book = world.process::<PriceBookPolicy>(BOOK, "b1");
    for fields in [
        r#","amount":"-9999999.99","rate":"-99.999""#,
        r#","amount":"2.50","rate":"0.025""#,
    ] {
        world.tell(&teller, "price.put", fields);
    }
    follow(&book);
    assert_eq!(world.kept("amount"), decimal("2.50"));
    assert_eq!(world.kept("rate"), decimal("0.025"));
    assert_eq!(world.kept("listed"), Value::Bool(true));
    assert_eq!(world.kept("facts"), Value::Number("2".to_string()));
    assert_eq!(world.kept("read_amount"), decimal("2.50"));
    assert_eq!(world.kept("read_rate"), decimal("0.025"));

    // The process is killed, and another takes the session over once its lease ran out. The fact it
    // follows says no price, so the one the session keeps is the one it was restored with.
    drop(book);
    world.tell(&teller, "price.drop", "");
    world.clock.now.fetch_add(LEASE_MS, Ordering::SeqCst);
    let next = world.process::<PriceBookPolicy>(BOOK, "b2");
    follow(&next);
    assert_eq!(world.kept("listed"), Value::Bool(false));
    assert_eq!(world.kept("amount"), decimal("2.50"), "restored");
    assert_eq!(world.kept("rate"), decimal("0.025"), "restored");
    assert_eq!(world.kept("facts"), Value::Number("3".to_string()));
    assert_eq!(world.kept("read_amount"), decimal("2.50"));
}
