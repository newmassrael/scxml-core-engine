// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The inbox port: each item that enters a machine's external queue, told once
//! it has entered, with where it came from (docs/adr/0147, D3). An item is an
//! input the machine's inbox held, which a drain applied, or an event of the
//! machine's own: a `<send>` to itself, a delayed send come due, a host's
//! raise, a child's report. An event that applying an input queues is put
//! there by the drain, in that input's place, and is told as the drain's.
//!
//! The C11 lane's port is a machine's `_external_enqueue`, told the same
//! items in the same order. A host that posts to a machine and drives it
//! learns from the port which of its posts a step took in, and which events of
//! its own the machine queued: what the simulation host of docs/adr/0178 writes
//! as what a machine's step told.
//!
//! The port is empty unless a host sets one
//! ([`EngineState::set_inbox_port`](crate::EngineState::set_inbox_port)), and
//! the whole of it is the `inbox-port` feature, which no default asks for: a
//! build without it has no field, no call and no code for it, and with it and
//! no port set each enqueue asks one `Option`. It reads and is never asked
//! anything, so a machine with a port set takes the steps one without takes.

/// Where an item that entered a machine's external queue came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Entered {
    /// An input the machine's inbox held, put there by a drain of the inbox,
    /// or an event that applying such an input queued.
    Posted,
    /// An event of the machine's own.
    Own,
}

/// What the engine holds for a port a host set: any `FnMut + Send` closure.
pub(crate) type Port = Box<dyn FnMut(Entered) + Send>;

/// The port a host set, if any, and whether a drain of the inbox is under way.
pub(crate) struct Teller {
    port: Option<Port>,
    /// A drain is applying what the inbox held: what enters now is its.
    draining: bool,
}

impl Teller {
    /// No port, and no drain under way: what every engine starts with.
    pub(crate) const fn new() -> Teller {
        Teller {
            port: None,
            draining: false,
        }
    }

    /// Tell `port` each item that enters from now on.
    pub(crate) fn set(&mut self, port: Port) {
        self.port = Some(port);
    }

    /// Tell no port anything.
    pub(crate) fn clear(&mut self) {
        self.port = None;
    }

    /// A drain of the inbox begins (`true`) or is over (`false`).
    pub(crate) fn draining(&mut self, draining: bool) {
        self.draining = draining;
    }

    /// An item has entered the external queue: tell the port, if one is set,
    /// whether a drain put it there.
    pub(crate) fn entered(&mut self) {
        let from = if self.draining {
            Entered::Posted
        } else {
            Entered::Own
        };
        if let Some(port) = self.port.as_mut() {
            port(from);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Entered, Teller};
    use std::sync::{Arc, Mutex};

    /// An item that enters while a drain is under way is told as posted, and
    /// one that enters outside a drain as the machine's own, in the order they
    /// entered. Red if the teller reads the flag the wrong way round, or
    /// forgets that a drain is over.
    #[test]
    fn an_item_is_told_posted_inside_a_drain_and_own_outside_one() {
        let told: Arc<Mutex<Vec<Entered>>> = Arc::default();
        let sink = Arc::clone(&told);
        let mut teller = Teller::new();
        teller.set(Box::new(move |entered| {
            sink.lock().expect("not poisoned").push(entered);
        }));
        teller.entered();
        teller.draining(true);
        teller.entered();
        teller.entered();
        teller.draining(false);
        teller.entered();
        assert_eq!(
            *told.lock().expect("not poisoned"),
            vec![Entered::Own, Entered::Posted, Entered::Posted, Entered::Own]
        );
    }

    /// With no port set, or a port cleared, nothing is told.
    #[test]
    fn a_teller_with_no_port_tells_nothing() {
        let told: Arc<Mutex<Vec<Entered>>> = Arc::default();
        let sink = Arc::clone(&told);
        let mut teller = Teller::new();
        teller.entered();
        teller.set(Box::new(move |entered| {
            sink.lock().expect("not poisoned").push(entered);
        }));
        teller.clear();
        teller.draining(true);
        teller.entered();
        assert!(told.lock().expect("not poisoned").is_empty());
    }
}
