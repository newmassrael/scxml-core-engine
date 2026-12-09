// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What the keyed pools of one process that are bound to each other over the store share
//! (docs/adr/0182, D1): the identity of the one store their sessions and their queues are kept in.
//! A program makes one [`Queues`] and gives it to every pool it builds with
//! [`Pool::over_store`](crate::pool::Pool::over_store); the first pool joins it to its store, and a
//! pool given a handle of another store is refused before anything is sent, since what one pool
//! appends to a queue another reads only from the store it was appended in.

use alloc::string::String;
use std::sync::{Arc, Mutex, PoisonError};

/// What the pools of one process bound over one store share. See the module documentation.
#[derive(Debug, Default)]
pub struct Queues {
    /// The identity of the store the first pool joined; `None` before.
    identity: Mutex<Option<String>>,
}

impl Queues {
    /// Nothing joined yet.
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// The identity of the store the pools joined, once one did.
    pub fn identity(&self) -> Option<String> {
        self.identity
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Join the store whose identity is `identity`: the first store joined is the one, and
    /// another is refused, as the reason.
    pub(crate) fn join(&self, identity: &str) -> Result<(), String> {
        let mut joined = self.identity.lock().unwrap_or_else(PoisonError::into_inner);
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
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
