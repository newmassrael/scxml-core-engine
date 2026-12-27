// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What the keyed pools of one process that are bound to each other over the store share
//! (docs/adr/0182). A program makes one [`Queues`] and names it with the store of every pool it
//! builds ([`KeptIn::queues`](crate::pool::KeptIn::queues)):
//!
//! - **One store** (D1). The first pool joins it to its store, and a pool given a handle of another
//!   store is refused before anything is sent, since what one pool appends to a queue another
//!   reads only from the store it was appended in.
//! - **The windows of the queues** (D6). Every session's router takes a place in the window of the
//!   queue to a peer for each envelope it writes to one of the peer's sessions
//!   ([`crate::router::Window`]), and one that finds none is refused at admit as SCE_MESH.md
//!   section 16.7 row 9: a send that was never accepted is told, and nothing accepted is dropped.
//!   A queue's window counts the queue's depth as this process last read it, the envelopes its
//!   writes appended since, and the places its sessions took for envelopes no write appended yet.
//!   The depth is read again when a window looks full and when the process's own reader passed
//!   what was taken in, so a place comes back once the reader's mark passes its envelope, in this
//!   process or another; a place taken for an envelope whose session was dropped before a write
//!   appended it is given back then. What another process reserved and has not appended is not
//!   seen, so the bound is per process.
//! - **The places of the notices** (D6, as docs/adr/0116, "Amendment of 2026-12-25", amends it). A
//!   session that refuses an envelope tells the session that sent it by a notice, which goes back
//!   through the queue the other way. It is admitted while that queue counts fewer than twice its
//!   window, so that two machines whose windows are full of what the other refuses still tell each
//!   other: past its window a queue holds notices alone, and taking a notice in needs no place.
//! - **The wake** (D7). Once a write that appended to a queue is durable, the receiving machine's
//!   watcher ([`Queues::watch`]) is told the sending machine's name, so a hop within one process
//!   waits for no poll.
//!
//! What the process counts of its queues is reported to the metrics it was given
//! ([`Queues::observed`]): every depth read or appended moves `sce_pool_queue_depth`, and every
//! send refused at admit moves `sce_pool_queue_refusals`.

use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::sync::Arc;
use std::sync::{Mutex, MutexGuard, PoisonError};

use sce_rust_metrics::{Counter, Gauge, Metrics};
use sce_rust_session_store::{Failure, Queue, QueueStore};

use crate::router::Window;

/// What a receiving machine's watcher is told when an append to a queue it reads is durable: the
/// sending machine's name. It is called on the thread that committed the write, while the session
/// that sent is held, so it schedules the read ([`Pool::read_queues`]) and returns.
///
/// [`Pool::read_queues`]: crate::pool::Pool::read_queues
pub type Wake = Arc<dyn Fn(&str) + Send + Sync>;

/// What the pools of one process bound over one store share. See the module documentation.
pub struct Queues {
    /// The identity of the store the first pool joined; `None` before.
    identity: Mutex<Option<String>>,
    /// What the process counts of each queue it sends on, by its sending and receiving machines.
    counted: Mutex<BTreeMap<(String, String), Counted>>,
    /// The watcher of each receiving machine, by its name.
    wakes: Mutex<BTreeMap<String, Wake>>,
    metrics: Arc<dyn Metrics>,
}

/// What the process counts of one queue against its window.
#[derive(Debug, Default)]
struct Counted {
    /// The envelopes the queue holds: as last read, with what this process appended since;
    /// `None` until read.
    depth: Option<usize>,
    /// The places taken by envelopes the sessions produced for the queue that no write appended
    /// yet.
    reserved: usize,
}

/// Why a queue's window gives no place.
enum NoPlace {
    /// It counts this many envelopes, its most or past it.
    Full(usize),
    /// The store did not answer its depth, so the bound cannot be kept.
    Unread(Failure),
}

impl core::fmt::Debug for Queues {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Queues")
            .field("identity", &self.identity())
            .finish_non_exhaustive()
    }
}

impl Queues {
    /// Nothing joined yet, reporting to no metrics.
    pub fn new() -> Arc<Self> {
        Self::observed(sce_rust_metrics::none())
    }

    /// Nothing joined yet, reporting what the process counts of its queues to `metrics`.
    pub fn observed(metrics: Arc<dyn Metrics>) -> Arc<Self> {
        Arc::new(Queues {
            identity: Mutex::new(None),
            counted: Mutex::new(BTreeMap::new()),
            wakes: Mutex::new(BTreeMap::new()),
            metrics,
        })
    }

    /// The identity of the store the pools joined, once one did.
    pub fn identity(&self) -> Option<String> {
        lock(&self.identity).clone()
    }

    /// Join the store whose identity is `identity`: the first store joined is the one, and
    /// another is refused, as the reason.
    pub(crate) fn join(&self, identity: &str) -> Result<(), String> {
        let mut joined = lock(&self.identity);
        match joined.as_deref() {
            None => {
                *joined = Some(identity.into());
                Ok(())
            }
            Some(held) if held == identity => Ok(()),
            Some(held) => Err(alloc::format!(
                "the store is '{identity}', and the pools of the process bound over the store \
                 keep their sessions in '{held}'"
            )),
        }
    }

    /// Call `wake` with the sending machine's name whenever a write that appended to a queue to
    /// `receiver` is durable (D7): the host of `receiver`'s pool reads its queues then. A
    /// watcher replaces the one before.
    pub fn watch(&self, receiver: &str, wake: Wake) {
        lock(&self.wakes).insert(receiver.to_string(), wake);
    }

    /// The window of the queue from `sender` to `receiver` in `store`, of `window` places, which
    /// every session's router of `sender` takes a place in for each envelope it writes to a
    /// session of `receiver` (`Router::bound_window`).
    pub(crate) fn window(
        self: &Arc<Self>,
        store: Arc<dyn QueueStore>,
        sender: &str,
        receiver: &str,
        window: usize,
    ) -> Arc<dyn Window> {
        Arc::new(QueueWindow {
            queues: Arc::clone(self),
            store,
            sender: sender.to_string(),
            receiver: receiver.to_string(),
            window,
        })
    }

    /// Take a place in `queue`'s window of `window` places for an envelope a session sends, or
    /// answer how many envelopes it counts when it holds its most. A depth that cannot be read is
    /// answered as a full window, so that no envelope is accepted that the bound cannot be kept
    /// for.
    fn reserve(&self, store: &dyn QueueStore, queue: Queue<'_>, window: usize) -> Result<(), u32> {
        self.take(store, queue, window).map_err(|none| {
            self.metrics.count(Counter::QueueRefusals, 1);
            let depth = match none {
                NoPlace::Full(depth) => depth,
                NoPlace::Unread(_) => window,
            };
            u32::try_from(depth).unwrap_or(u32::MAX)
        })
    }

    /// Take a place in `queue`, whose window is of `window` places, for the notice of a refusal,
    /// and answer whether it had one: it has while it counts fewer than twice its window
    /// (docs/adr/0116, "Amendment of 2026-12-25"). The place is given back as an envelope's is
    /// ([`Self::committed`], [`Self::unreserve`]).
    pub(crate) fn reserve_notice(
        &self,
        store: &dyn QueueStore,
        queue: Queue<'_>,
        window: usize,
    ) -> Result<bool, Failure> {
        match self.take(store, queue, window.saturating_mul(2)) {
            Ok(()) => Ok(true),
            Err(NoPlace::Full(_)) => Ok(false),
            Err(NoPlace::Unread(failure)) => Err(failure),
        }
    }

    /// Take one of the `places` of `queue`. The depth is read when it was never read and when
    /// they look taken, so that what a reader passed since counts no more.
    fn take(&self, store: &dyn QueueStore, queue: Queue<'_>, places: usize) -> Result<(), NoPlace> {
        let mut counted = lock(&self.counted);
        let held = counted.entry(key(queue)).or_default();
        let reserved = held.reserved;
        if held
            .depth
            .is_none_or(|depth| depth.saturating_add(reserved) >= places)
        {
            let depth = store.queue_depth(queue).map_err(NoPlace::Unread)?;
            self.count(held, usize::try_from(depth).unwrap_or(usize::MAX));
        }
        let depth = held.depth.unwrap_or(0).saturating_add(reserved);
        if depth >= places {
            return Err(NoPlace::Full(depth));
        }
        held.reserved += 1;
        Ok(())
    }

    /// Give back `places` taken in `queue`'s window by envelopes no write will append: their
    /// session was dropped before a durable write held them.
    pub(crate) fn unreserve(&self, queue: Queue<'_>, places: usize) {
        if places == 0 {
            return;
        }
        if let Some(held) = lock(&self.counted).get_mut(&key(queue)) {
            held.reserved = held.reserved.saturating_sub(places);
        }
    }

    /// A durable write appended `appended` envelopes to `queue`, each of which took a place at
    /// admit: the queue holds them now, and the receiving machine's watcher is told.
    pub(crate) fn committed(&self, queue: Queue<'_>, appended: usize) {
        if appended == 0 {
            return;
        }
        {
            let mut counted = lock(&self.counted);
            let held = counted.entry(key(queue)).or_default();
            held.reserved = held.reserved.saturating_sub(appended);
            if let Some(depth) = held.depth {
                self.count(held, depth.saturating_add(appended));
            }
        }
        let wake = lock(&self.wakes).get(queue.receiver).cloned();
        if let Some(wake) = wake {
            wake(queue.sender);
        }
    }

    /// The reader of `queue` in this process kept its mark, and the store deleted what the mark
    /// passed: the depth of a queue this process sends on is read again, so its places come back.
    pub(crate) fn passed(&self, store: &dyn QueueStore, queue: Queue<'_>) {
        let mut counted = lock(&self.counted);
        if let Some(held) = counted.get_mut(&key(queue)) {
            if let Ok(depth) = store.queue_depth(queue) {
                self.count(held, usize::try_from(depth).unwrap_or(usize::MAX));
            }
        }
    }

    /// Count `depth` envelopes in the queue `held` is of, and move `sce_pool_queue_depth` by
    /// what changed.
    fn count(&self, held: &mut Counted, depth: usize) {
        let before = held.depth.unwrap_or(0);
        held.depth = Some(depth);
        if before != depth {
            let delta = i64::try_from(depth).unwrap_or(i64::MAX)
                - i64::try_from(before).unwrap_or(i64::MAX);
            self.metrics.adjust(Gauge::QueueDepth, delta);
        }
    }
}

/// The window of one queue, as a session's router of its sending machine takes places in it.
struct QueueWindow {
    queues: Arc<Queues>,
    store: Arc<dyn QueueStore>,
    sender: String,
    receiver: String,
    window: usize,
}

impl Window for QueueWindow {
    fn reserve(&self) -> Result<(), u32> {
        let queue = Queue {
            sender: &self.sender,
            receiver: &self.receiver,
        };
        self.queues.reserve(&*self.store, queue, self.window)
    }
}

/// What a queue is counted under: its sending and receiving machines.
fn key(queue: Queue<'_>) -> (String, String) {
    (queue.sender.to_string(), queue.receiver.to_string())
}

/// `mutex`'s value, whatever a thread that panicked while it held it left: every value here is
/// changed in steps that leave it whole.
fn lock<V>(mutex: &Mutex<V>) -> MutexGuard<'_, V> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sce_rust_metrics::recording::Recording;
    use sce_rust_session_store::MemoryStore;

    const LOBBY_TO_ROOMS: Queue<'static> = Queue {
        sender: "lobby",
        receiver: "rooms",
    };

    /// docs/adr/0182, D1: the first store joined is the one, a handle on it joins again, and
    /// another store is refused. Red if `join` takes the last store joined, or any store.
    #[test]
    fn the_pools_of_a_process_join_one_store() {
        let queues = Queues::new();
        assert_eq!(queues.identity(), None);
        assert_eq!(queues.join("store-a"), Ok(()));
        assert_eq!(queues.join("store-a"), Ok(()));
        let refused = queues.join("store-b").expect_err("another store");
        assert!(
            refused.contains("store-b") && refused.contains("store-a"),
            "{refused}"
        );
        assert_eq!(queues.identity().as_deref(), Some("store-a"));
    }

    /// docs/adr/0182, D6: a queue's window admits as many envelopes as it has places, less what
    /// the queue and the sessions hold; one past is refused with the depth counted, and counted
    /// as a refusal; a place given back by a dropped session admits one more. Red if a window
    /// admits past its places, or `unreserve` gives nothing back.
    #[test]
    fn a_queue_admits_as_many_as_its_window_holds() {
        let metrics = Arc::new(Recording::new());
        let queues = Queues::observed(metrics.clone());
        let store = MemoryStore::new();
        let window = queues.window(Arc::new(store.of_machine("lobby")), "lobby", "rooms", 2);
        assert_eq!(window.reserve(), Ok(()));
        assert_eq!(window.reserve(), Ok(()));
        assert_eq!(window.reserve(), Err(2), "two places taken");
        assert_eq!(metrics.counted(Counter::QueueRefusals), 1);
        queues.unreserve(LOBBY_TO_ROOMS, 1);
        assert_eq!(window.reserve(), Ok(()), "a place given back");
        assert_eq!(window.reserve(), Err(2));
        assert_eq!(metrics.counted(Counter::QueueRefusals), 2);
    }

    /// docs/adr/0116, "Amendment of 2026-12-25": a queue whose window is full of what its sessions
    /// send has a place for the notice of a refusal still, until it counts twice its window, and
    /// each place a notice takes is one a send does not find. Red if a notice is admitted as a
    /// send is, past twice the window, or beside the sends' count.
    #[test]
    fn a_notice_has_a_place_where_a_send_has_none() {
        let queues = Queues::new();
        let store = MemoryStore::new();
        let window = queues.window(Arc::new(store.of_machine("lobby")), "lobby", "rooms", 2);
        let notice = || {
            queues
                .reserve_notice(&store.of_machine("lobby"), LOBBY_TO_ROOMS, 2)
                .expect("the depth read")
        };
        assert!(notice(), "in an empty queue");
        assert_eq!(window.reserve(), Ok(()));
        assert_eq!(window.reserve(), Err(2), "the notice took a place");
        assert!(notice(), "past the window");
        assert!(notice());
        assert!(!notice(), "twice the window");
        queues.unreserve(LOBBY_TO_ROOMS, 1);
        assert!(notice(), "a place given back");
    }

    /// docs/adr/0182, D6 and D7: a durable append gives back the places its envelopes took, counts
    /// them in the queue's depth and tells the receiving machine's watcher the sending machine;
    /// a window that then looks full reads the store's depth again, so what a reader passed (here,
    /// all of it: the store holds none) counts no more. Red if the append keeps its places, the
    /// watcher is not told, or a full-looking window is refused without reading the store.
    #[test]
    fn an_append_moves_its_places_into_the_queue_and_wakes_its_receiver() {
        let metrics = Arc::new(Recording::new());
        let queues = Queues::observed(metrics.clone());
        let woken: Arc<Mutex<alloc::vec::Vec<String>>> = Arc::default();
        let told = Arc::clone(&woken);
        queues.watch(
            "rooms",
            Arc::new(move |sender: &str| lock(&told).push(sender.to_string())),
        );
        let store = MemoryStore::new();
        let window = queues.window(Arc::new(store.of_machine("lobby")), "lobby", "rooms", 2);
        assert_eq!(window.reserve(), Ok(()));
        assert_eq!(window.reserve(), Ok(()));
        queues.committed(LOBBY_TO_ROOMS, 2);
        assert_eq!(*lock(&woken), ["lobby"]);
        assert_eq!(metrics.level(Gauge::QueueDepth), 2);
        queues.committed(
            Queue {
                sender: "rooms",
                receiver: "lobby",
            },
            1,
        );
        assert_eq!(*lock(&woken), ["lobby"], "no watcher of the lobby");
        assert_eq!(window.reserve(), Ok(()), "the store's depth read again");
        assert_eq!(metrics.level(Gauge::QueueDepth), 0);
        assert_eq!(metrics.counted(Counter::QueueRefusals), 0);
    }
}
