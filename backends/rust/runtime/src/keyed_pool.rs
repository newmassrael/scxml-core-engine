// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A keyed pool of statechart instances kept in storage its host lends
//! (docs/adr/0113, D7, as amended on 2026-12-05): the bounded form of a machine
//! a deployment serves as a pool of sessions, one per key (`sessions:`,
//! SCE_MESH.md section 14.4), for a host with no allocator and no session store,
//! a `no_std` build among them.
//!
//! The host lends a run of [`PoolSlot`]s, which may be a `static`; their number
//! is the pool's limit, at most the `max_live` its deployment declares. Each
//! slot holds one instance and its key, and nothing is allocated after that. The
//! generated `<machine>_keyed_pool.rs` names the machine's [`PoolPlan`] and the
//! room a key takes, read from the same resolution of `sessions:` the host
//! core's peer table is written from.
//!
//! What a document sees is the host core's pool's rule (`sce_rust_mesh::pool`):
//!
//! - an input for a key no instance holds starts the machine from its initial
//!   configuration and is then delivered to it, as a session the store holds
//!   nothing for is started;
//! - the inputs of one key reach one instance, in the order delivered, each run
//!   to completion before the call returns;
//! - an instance whose run reaches a top-level final state is removed, and the
//!   next input for its key starts a new one; one that ends in the run that
//!   started it is never kept;
//! - when every slot holds a live instance, an input for a new key is shed and
//!   reaches no instance, and no live instance is put out for it;
//! - a key that is empty or longer than the plan's bound reaches no instance; a
//!   pool that keeps one instance (`key_from: none`) reads no key.
//!
//! What needs a store it does not have: an idle instance is kept in its slot,
//! where the host core would save it and drop it from memory, which a document
//! does not see; there is no checkpoint, no durable receipt and no journal, and
//! the build refuses a deployment that asks this form for them.
//!
//! The rule is written twice, here and in the C11 runtime's `sce/keyed_pool.h`,
//! and both are held to one table, `tests/mesh/keyed_pool_bounded.json`.

use core::mem::MaybeUninit;

use crate::{Engine, StatePolicy};

/// Where a pool reads the key of an input: deploy.yaml's `sessions.key_from`,
/// in the forms a pool in lent storage serves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PoolKey {
    /// `client`: the key the host names with each input, the name of the link,
    /// the row or the stream the input arrived on. Never empty, and at most
    /// `PoolPlan::max_key_bytes` bytes.
    Client,
    /// `none`: no key is read. The pool keeps one instance, whose key is the
    /// empty key, and every input is that instance's.
    One,
}

/// A machine's pool as its deployment declares it, which the generated
/// `<machine>_keyed_pool.rs` names `PLAN`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PoolPlan {
    /// Where the key of an input is read.
    pub key: PoolKey,
    /// The most bytes a key holds: 256 for a name the host gives, 0 for the
    /// empty key of a pool that keeps one instance.
    pub max_key_bytes: usize,
    /// deploy.yaml's `sessions.max_live`: the most instances live at once, and
    /// so the most slots a host may lend.
    pub max_live: usize,
}

/// Why a run of slots was not taken as a pool's storage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LendRefused {
    /// The run holds no slot, and a pool that can hold no instance serves none.
    NoSlot,
    /// The run holds more slots than the plan lets a pool keep live.
    PastBound {
        /// The slots lent.
        lent: usize,
        /// The plan's `max_live`.
        max_live: usize,
    },
    /// A slot has room for fewer bytes of key than the plan's widest key.
    KeyRoomShort {
        /// The bytes of key a slot holds.
        room: usize,
        /// The plan's `max_key_bytes`.
        max_key_bytes: usize,
    },
}

/// What one input came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer<E> {
    /// The input reached the instance of its key, which was started for it when
    /// `started` is true; `ended` says its run reached a top-level final state
    /// then, so it was removed and its slot is free.
    Delivered {
        /// The instance was started for this input.
        started: bool,
        /// The instance ended and was removed.
        ended: bool,
    },
    /// The key is empty or longer than the plan's bound: no instance took the
    /// input.
    KeyRefused,
    /// No instance holds the key and every slot holds a live one: the input is
    /// shed, and the host tells its sender as its transport does.
    Shed,
    /// The machine of a new instance refused to start, with what it said; its
    /// slot holds nothing.
    StartRefused(E),
}

/// What a pool asks of an instance it holds.
pub trait Instance {
    /// Whether the instance's run has ended at a top-level final state, which
    /// removes it from the pool.
    fn has_ended(&self) -> bool;
}

impl<P: StatePolicy> Instance for Engine<P> {
    fn has_ended(&self) -> bool {
        self.is_in_final_state()
    }
}

/// Start a generated machine in `slot`: its engine built there around the
/// policy `policy` writes into the engine's own field, then initialized. A start
/// the machine refuses drops what was built and hands the refusal back, so the
/// slot holds nothing: the `start` a host gives [`KeyedPool::deliver`] for a
/// machine it builds with no value of its own.
pub fn start_engine<P: StatePolicy>(
    slot: &mut MaybeUninit<Engine<P>>,
    policy: impl FnOnce(&mut MaybeUninit<P>) -> &mut P,
) -> Result<&mut Engine<P>, P::StartFailure> {
    crate::place::write_then(
        slot,
        |place| Engine::new_in_place_with(place, |field| Ok(policy(field))),
        |engine| engine.initialize(),
    )
}

/// One slot of the storage a host lends a pool: an instance and its key, or
/// nothing. `K` is the room a key takes, the `KEY_BYTES` the generated
/// `<machine>_keyed_pool.rs` names.
pub struct PoolSlot<I, const K: usize> {
    instance: MaybeUninit<I>,
    key: [u8; K],
    key_len: usize,
    live: bool,
}

impl<I, const K: usize> PoolSlot<I, K> {
    /// A slot that holds nothing, to build a run of slots from, in a `static`
    /// among other places: `[PoolSlot::EMPTY; N]`.
    pub const EMPTY: Self = Self::empty();

    /// A slot that holds nothing.
    pub const fn empty() -> Self {
        Self {
            instance: MaybeUninit::uninit(),
            key: [0; K],
            key_len: 0,
            live: false,
        }
    }

    /// Whether the slot holds a live instance.
    pub fn holds_instance(&self) -> bool {
        self.live
    }

    fn key(&self) -> &[u8] {
        &self.key[..self.key_len]
    }

    /// End what the slot holds: its instance dropped where it stands.
    fn vacate(&mut self) {
        if self.live {
            // Marked first, so an instance whose drop panics is never dropped
            // again.
            self.live = false;
            // SAFETY: a live slot's instance was written by the start that made
            // it live and has not been dropped since: every drop goes through
            // here, which marks the slot not live before it drops.
            unsafe { self.instance.assume_init_drop() };
        }
        self.key_len = 0;
    }
}

impl<I, const K: usize> Drop for PoolSlot<I, K> {
    fn drop(&mut self) {
        self.vacate();
    }
}

/// A pool of instances of one machine, each the instance of one key, kept in a
/// run of slots its host lends for `'a`.
pub struct KeyedPool<'a, I, const K: usize> {
    plan: PoolPlan,
    slots: &'a mut [PoolSlot<I, K>],
    live: usize,
}

impl<'a, I: Instance, const K: usize> KeyedPool<'a, I, K> {
    /// The pool of `plan` over `slots`, every one of them emptied: an instance a
    /// slot still held is dropped. Refused, with the slots as they were, when
    /// the run holds no slot, more than the plan's `max_live`, or a slot's room
    /// for a key `K` is narrower than the plan's widest key.
    pub fn over(plan: PoolPlan, slots: &'a mut [PoolSlot<I, K>]) -> Result<Self, LendRefused> {
        if slots.is_empty() {
            return Err(LendRefused::NoSlot);
        }
        if slots.len() > plan.max_live {
            return Err(LendRefused::PastBound {
                lent: slots.len(),
                max_live: plan.max_live,
            });
        }
        if K < plan.max_key_bytes {
            return Err(LendRefused::KeyRoomShort {
                room: K,
                max_key_bytes: plan.max_key_bytes,
            });
        }
        for slot in slots.iter_mut() {
            slot.vacate();
        }
        Ok(Self {
            plan,
            slots,
            live: 0,
        })
    }

    /// The plan the pool keeps to.
    pub fn plan(&self) -> PoolPlan {
        self.plan
    }

    /// The most instances the pool holds at once: the slots it was lent.
    pub fn limit(&self) -> usize {
        self.slots.len()
    }

    /// How many instances are live.
    pub fn live(&self) -> usize {
        self.live
    }

    /// The instance of `key`, when one is live; under `key_from: none` the one
    /// instance, whatever `key` is.
    pub fn get(&self, key: &[u8]) -> Option<&I> {
        let key = self.key_of(key)?;
        let index = self.find(key)?;
        // SAFETY: `find` names a live slot, whose instance was written and not
        // dropped since (`PoolSlot::vacate`).
        Some(unsafe { self.slots[index].instance.assume_init_ref() })
    }

    /// Deliver an input to the instance of `key`: `input` is handed the
    /// instance, raises the input on it and runs it until the input is taken.
    /// When no instance holds the key, a free slot is handed to `start` with
    /// the key, which writes the new instance into it, started, and returns it;
    /// a refusal of `start` must leave the slot holding nothing, as
    /// [`start_engine`] does. The lowest free slot is taken. An instance whose
    /// run has ended after the input is removed.
    ///
    /// # Panics
    ///
    /// When the reference `start` returns is not to the slot it was handed.
    pub fn deliver<E>(
        &mut self,
        key: &[u8],
        start: impl for<'s> FnOnce(&[u8], &'s mut MaybeUninit<I>) -> Result<&'s mut I, E>,
        input: impl FnOnce(&mut I),
    ) -> Answer<E> {
        let Some(key) = self.key_of(key) else {
            return Answer::KeyRefused;
        };
        let (index, started) = match self.find(key) {
            Some(index) => (index, false),
            None => {
                let Some(index) = self.slots.iter().position(|slot| !slot.live) else {
                    return Answer::Shed;
                };
                let slot = &mut self.slots[index];
                if let Err(refused) =
                    crate::place::try_init(&mut slot.instance, |place| start(key, place))
                {
                    return Answer::StartRefused(refused);
                }
                slot.key[..key.len()].copy_from_slice(key);
                slot.key_len = key.len();
                slot.live = true;
                self.live += 1;
                (index, true)
            }
        };
        let slot = &mut self.slots[index];
        let ended = {
            // SAFETY: the slot is live: its instance was written by `start` and
            // has not been dropped since (`PoolSlot::vacate`).
            let instance = unsafe { slot.instance.assume_init_mut() };
            input(instance);
            instance.has_ended()
        };
        if ended {
            slot.vacate();
            self.live -= 1;
        }
        Answer::Delivered { started, ended }
    }

    /// Hand every live instance, in the order of its slot, to `visit` with its
    /// key: what a host does to move each instance's clock or to tell each of
    /// something. An instance whose run has ended after the visit is removed.
    /// How many were removed.
    pub fn each(&mut self, mut visit: impl FnMut(&[u8], &mut I)) -> usize {
        let mut removed = 0;
        for slot in self.slots.iter_mut() {
            if !slot.live {
                continue;
            }
            let ended = {
                let PoolSlot {
                    instance,
                    key,
                    key_len,
                    ..
                } = &mut *slot;
                // SAFETY: the slot is live: its instance was written by the start
                // that made it live and has not been dropped since.
                let instance = unsafe { instance.assume_init_mut() };
                visit(&key[..*key_len], instance);
                instance.has_ended()
            };
            if ended {
                slot.vacate();
                removed += 1;
            }
        }
        self.live -= removed;
        removed
    }

    /// The key the pool reads of `key`: none for one past the plan's bound or
    /// an empty one, and the empty key under `key_from: none`.
    fn key_of<'k>(&self, key: &'k [u8]) -> Option<&'k [u8]> {
        match self.plan.key {
            PoolKey::One => Some(&key[..0]),
            PoolKey::Client => {
                (!key.is_empty() && key.len() <= self.plan.max_key_bytes).then_some(key)
            }
        }
    }

    fn find(&self, key: &[u8]) -> Option<usize> {
        self.slots
            .iter()
            .position(|slot| slot.live && slot.key() == key)
    }
}

impl<I, const K: usize> Drop for KeyedPool<'_, I, K> {
    /// Every live instance is dropped with the pool: the slots are lent for
    /// its life, and a run lent again holds nothing of it.
    fn drop(&mut self) {
        for slot in self.slots.iter_mut() {
            slot.vacate();
        }
    }
}

/// tests/mesh/keyed_pool_bounded.json: the rule both runtimes keep, read with
/// this crate's own JSON reader and run over an instance that counts.
#[cfg(all(test, feature = "std"))]
mod the_shared_table {
    use super::{Answer, Instance, KeyedPool, LendRefused, PoolKey, PoolPlan, PoolSlot};
    use crate::json::{parse, Value};

    /// The room each slot has for a key, which the table names `key_room`.
    const KEY_ROOM: usize = 8;

    /// An instance that counts the inputs it took since its start.
    struct Counter {
        count: usize,
        ended: bool,
    }

    impl Counter {
        fn take(&mut self, input: &str) {
            assert!(!self.ended, "an instance that ended is handed no input");
            self.count += 1;
            match input {
                "hit" => {}
                "end" => self.ended = true,
                other => panic!("an input is `hit` or `end`, got {other:?}"),
            }
        }
    }

    impl Instance for Counter {
        fn has_ended(&self) -> bool {
            self.ended
        }
    }

    fn member<'v>(fields: &'v [(String, Value)], name: &str) -> Option<&'v Value> {
        fields
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value)
    }

    fn text<'v>(fields: &'v [(String, Value)], name: &str, case: &str) -> &'v str {
        match member(fields, name) {
            Some(Value::Text(text)) => text,
            other => panic!("{case}: `{name}` is text, got {other:?}"),
        }
    }

    fn number(fields: &[(String, Value)], name: &str, case: &str) -> usize {
        match member(fields, name) {
            Some(Value::Number(n)) => n
                .parse()
                .unwrap_or_else(|_| panic!("{case}: `{name}` is a count, got {n}")),
            other => panic!("{case}: `{name}` is a count, got {other:?}"),
        }
    }

    fn flag(fields: &[(String, Value)], name: &str, case: &str) -> bool {
        match member(fields, name) {
            Some(Value::Bool(flag)) => *flag,
            other => panic!("{case}: `{name}` is true or false, got {other:?}"),
        }
    }

    fn lend_word(refused: LendRefused) -> &'static str {
        match refused {
            LendRefused::NoSlot => "no_slot",
            LendRefused::PastBound { .. } => "past_bound",
            LendRefused::KeyRoomShort { .. } => "key_room_short",
        }
    }

    fn run(case: &[(String, Value)]) {
        let name = text(case, "name", "a case");
        let plan = PoolPlan {
            key: match text(case, "key", name) {
                "client" => PoolKey::Client,
                "one" => PoolKey::One,
                other => panic!("{name}: `key` is `client` or `one`, got {other:?}"),
            },
            max_key_bytes: number(case, "max_key_bytes", name),
            max_live: number(case, "max_live", name),
        };
        let refuse: Vec<&str> = match member(case, "refuse_start") {
            None => Vec::new(),
            Some(Value::Array(keys)) => keys
                .iter()
                .map(|key| match key {
                    Value::Text(key) => key.as_str(),
                    other => panic!("{name}: a key refused its start is text, got {other:?}"),
                })
                .collect(),
            Some(other) => panic!("{name}: `refuse_start` is a list, got {other:?}"),
        };
        let mut slots: Vec<PoolSlot<Counter, KEY_ROOM>> = (0..number(case, "lent", name))
            .map(|_| PoolSlot::empty())
            .collect();
        let lend = text(case, "lend", name);
        let mut pool = match KeyedPool::over(plan, slots.as_mut_slice()) {
            Ok(pool) => {
                assert_eq!(lend, "lent", "{name}: the run was taken");
                pool
            }
            Err(refused) => {
                assert_eq!(lend, lend_word(refused), "{name}: {refused:?}");
                return;
            }
        };
        let Some(Value::Array(steps)) = member(case, "steps") else {
            panic!("{name}: a run that was lent has `steps`");
        };
        for (at, step) in steps.iter().enumerate() {
            let Value::Object(step) = step else {
                panic!("{name}: step {at} is an object");
            };
            if let Some(Value::Text(input)) = member(step, "each") {
                let mut visited = 0;
                let removed = pool.each(|_key, counter| {
                    visited += 1;
                    counter.take(input);
                });
                assert_eq!(visited, number(step, "visited", name), "{name}: step {at}");
                assert_eq!(removed, number(step, "removed", name), "{name}: step {at}");
            } else {
                let key = text(step, "key", name);
                let input = text(step, "input", name);
                let mut count = None;
                let answer = pool.deliver(
                    key.as_bytes(),
                    |key, slot| {
                        if refuse.iter().any(|refused| refused.as_bytes() == key) {
                            Err("refused")
                        } else {
                            Ok(slot.write(Counter {
                                count: 0,
                                ended: false,
                            }))
                        }
                    },
                    |counter| {
                        counter.take(input);
                        count = Some(counter.count);
                    },
                );
                let want = match text(step, "answer", name) {
                    "delivered" => {
                        assert_eq!(
                            count,
                            Some(number(step, "count", name)),
                            "{name}: step {at}: the count the instance holds"
                        );
                        Answer::Delivered {
                            started: flag(step, "started", name),
                            ended: flag(step, "ended", name),
                        }
                    }
                    "key_refused" => Answer::KeyRefused,
                    "shed" => Answer::Shed,
                    "start_refused" => Answer::StartRefused("refused"),
                    other => panic!("{name}: step {at}: no answer is called {other:?}"),
                };
                assert_eq!(answer, want, "{name}: step {at}");
                if !matches!(answer, Answer::Delivered { .. }) {
                    assert_eq!(count, None, "{name}: step {at}: no instance took the input");
                }
            }
            assert_eq!(pool.live(), number(step, "live", name), "{name}: step {at}");
        }
    }

    /// Every case of the table, run through this crate's pool. Red when the
    /// pool reaches another instance than the table's, starts one it should
    /// not, keeps one that ended, sheds or refuses where it should not, or the
    /// table stops being read.
    #[test]
    fn a_pool_in_lent_storage_keeps_the_rule_of_the_shared_table() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../tests/mesh/keyed_pool_bounded.json"
        );
        let table = std::fs::read_to_string(path).expect("the shared keyed pool table");
        let Value::Object(members) = parse(&table).expect("the table is JSON") else {
            panic!("the table is an object");
        };
        assert_eq!(number(&members, "key_room", "the table"), KEY_ROOM);
        let Some(Value::Array(cases)) = member(&members, "cases") else {
            panic!("the table has cases");
        };
        assert!(cases.len() >= 12, "the table lost cases: {}", cases.len());
        for case in cases {
            let Value::Object(case) = case else {
                panic!("a case is an object");
            };
            run(case);
        }
    }

    /// A pool dropped drops what its slots hold, and a run lent again starts
    /// empty. Red if a pool leaves a live instance in its run.
    #[test]
    fn a_run_lent_again_holds_nothing_of_the_pool_before() {
        let plan = PoolPlan {
            key: PoolKey::Client,
            max_key_bytes: 4,
            max_live: 2,
        };
        let mut slots = [PoolSlot::<Counter, KEY_ROOM>::EMPTY, PoolSlot::EMPTY];
        {
            let mut pool = KeyedPool::over(plan, &mut slots).expect("two slots of room");
            let answer = pool.deliver(
                b"a",
                |_key, slot| {
                    Ok::<_, ()>(slot.write(Counter {
                        count: 0,
                        ended: false,
                    }))
                },
                |counter| counter.take("hit"),
            );
            assert_eq!(
                answer,
                Answer::Delivered {
                    started: true,
                    ended: false
                }
            );
            assert_eq!(pool.get(b"a").map(|counter| counter.count), Some(1));
        }
        assert!(slots.iter().all(|slot| !slot.holds_instance()));
        let pool = KeyedPool::over(plan, &mut slots).expect("the same run, lent again");
        assert_eq!((pool.live(), pool.get(b"a").is_none()), (0, true));
    }
}
