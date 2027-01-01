// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A process's holding of one session under one lease, and the operations the session made in it
//! (ADR 0150, the amendment of 2026-12-27).
//!
//! What a store keeps under the identity of an operation (module [`crate::exchanges`]) is deleted
//! by the write after which the session starts the operation no more. A start that kept its request
//! after that deletion would take itself for the first and be sent a second time, so two things
//! hold, both of them here:
//!
//! - **A store keeps nothing for a holder that is gone.** A keep names the lease of its tenure
//!   ([`Tenure::keep_request`]), and the store refuses it, in the transaction that would keep it,
//!   once another lease is held on the key or none is ([`Keeping::Superseded`]). A process that was
//!   suspended while another took its session over keeps nothing, and sends nothing for it.
//! - **A holder deletes nothing one of its own starts may still keep.** A start is told as it begins
//!   ([`Tenure::begin`]) and is in hand until its [`Operation`] is dropped, which is once what runs
//!   it has returned, whether or not the session waits for it any more. [`Tenure::over`] names no
//!   operation in hand; a later write of the session deletes what that start kept.
//!
//! A tenure lasts from the moment a process took the session's lease until it lets go of the
//! session; the same process taking the session again takes another lease, and has another tenure.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};

use crate::exchanges::{
    ExchangeStore, Keeping, KeepingResult, KeptIdentity, KeptRequest, OperationIdentity,
};
use crate::kv::Identity;
use crate::values::Address;
use crate::{Failure, HeldLease};

/// What a tenure knows of an operation its session made in it.
#[derive(Debug, Default)]
struct Told {
    /// How many of its starts are in hand.
    in_hand: usize,
    /// Whether a store may keep something under it.
    kept: bool,
}

/// One process's holding of a session under one lease. See the module documentation.
#[derive(Debug)]
pub struct Tenure {
    key: String,
    fence: u64,
    /// Whether the session may keep anything more. A keep holds it for reading as long as the store
    /// takes, so that what [`Self::end`] answers holds every keep there will ever be.
    open: RwLock<bool>,
    operations: Mutex<BTreeMap<KeptIdentity, Told>>,
}

impl Tenure {
    /// The holding of the session `key` under the lease of fence `fence`.
    pub fn new(key: impl Into<String>, fence: u64) -> Self {
        Self {
            key: key.into(),
            fence,
            open: RwLock::new(true),
            operations: Mutex::new(BTreeMap::new()),
        }
    }

    /// The key of the session.
    pub fn key(&self) -> &str {
        &self.key
    }

    /// The lease the session is held under.
    pub fn lease(&self) -> HeldLease<'_> {
        HeldLease {
            key: &self.key,
            fence: self.fence,
        }
    }

    /// What the tenure knows of its operations. A thread that panicked while it held them left each
    /// as it was.
    fn operations(&self) -> MutexGuard<'_, BTreeMap<KeptIdentity, Told>> {
        self.operations
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// A start of `operation` begins: it is in hand until what this answers is dropped, which its
    /// host does once nothing acts for the start any more, and before it tells the session how the
    /// start ended. `again` is whether a restore makes the start again, for which an earlier
    /// tenure may have kept something.
    pub fn begin(self: &Arc<Self>, operation: KeptIdentity, again: bool) -> Operation {
        let mut operations = self.operations();
        let told = operations.entry(operation.clone()).or_default();
        told.in_hand += 1;
        told.kept |= again;
        drop(operations);
        Operation {
            tenure: Arc::clone(self),
            operation,
        }
    }

    /// Whether a start made for the entry of the journal at `position` (ADR 0243, D6) is in hand.
    pub fn carries_out(&self, position: u64) -> bool {
        self.operations().iter().any(|(operation, told)| {
            told.in_hand > 0
                && matches!(operation, KeptIdentity::Fact { position: of, .. } if *of == position)
        })
    }

    /// Whether any start is in hand.
    pub fn has_one_in_hand(&self) -> bool {
        self.operations().values().any(|told| told.in_hand > 0)
    }

    /// The request `store` keeps under `operation`, as [`ExchangeStore::kept_request`] answers it.
    pub fn kept_request<S: ExchangeStore + ?Sized>(
        &self,
        store: &S,
        operation: &OperationIdentity<'_>,
    ) -> Result<Option<KeptRequest>, Failure> {
        let kept = store.kept_request(operation)?;
        if kept.is_some() {
            self.keeps(operation);
        }
        Ok(kept)
    }

    /// Keep `request` under `operation` in `store`, the one that keeps the session, as
    /// [`ExchangeStore::keep_request`] keeps it under this tenure's lease; [`Keeping::Superseded`]
    /// also once the session was removed ([`Self::end`]).
    pub fn keep_request<S: ExchangeStore + ?Sized>(
        &self,
        store: &S,
        operation: &OperationIdentity<'_>,
        request: &KeptRequest,
    ) -> Result<Keeping, Failure> {
        self.keeping(operation, Keeping::Superseded, |lease| {
            store.keep_request(operation, Some(lease), request)
        })
    }

    /// [`Self::keep_request`] of one that names the blobs at `blobs`, as
    /// [`ExchangeStore::keep_request_holding`] keeps it.
    pub fn keep_request_holding<S: ExchangeStore + ?Sized>(
        &self,
        store: &S,
        invocation: &Identity<'_>,
        request: &KeptRequest,
        blobs: &[Address],
    ) -> Result<Keeping, Failure> {
        let operation = OperationIdentity::Invocation(*invocation);
        self.keeping(&operation, Keeping::Superseded, |lease| {
            store.keep_request_holding(invocation, Some(lease), request, blobs)
        })
    }

    /// The result `store` keeps under `invocation`, as [`ExchangeStore::kept_result`] answers it.
    pub fn kept_result<S: ExchangeStore + ?Sized>(
        &self,
        store: &S,
        invocation: &Identity<'_>,
    ) -> Result<Option<Vec<u8>>, Failure> {
        let kept = store.kept_result(invocation)?;
        if kept.is_some() {
            self.keeps(&OperationIdentity::Invocation(*invocation));
        }
        Ok(kept)
    }

    /// Keep `result` under `invocation` in `store`, as [`ExchangeStore::keep_result`] keeps it under
    /// this tenure's lease; [`KeepingResult::Superseded`] also once the session was removed.
    pub fn keep_result<S: ExchangeStore + ?Sized>(
        &self,
        store: &S,
        invocation: &Identity<'_>,
        result: &[u8],
        blobs: &[Address],
    ) -> Result<KeepingResult, Failure> {
        let operation = OperationIdentity::Invocation(*invocation);
        self.keeping(&operation, KeepingResult::Superseded, |lease| {
            store.keep_result(invocation, Some(lease), result, blobs)
        })
    }

    /// Have `keep` keep something under `operation` and this tenure's lease, or answer `superseded`
    /// once the session was removed ([`Self::end`]).
    fn keeping<K>(
        &self,
        operation: &OperationIdentity<'_>,
        superseded: K,
        keep: impl FnOnce(HeldLease<'_>) -> Result<K, Failure>,
    ) -> Result<K, Failure> {
        let open = self.open.read().unwrap_or_else(PoisonError::into_inner);
        if !*open {
            return Ok(superseded);
        }
        // Before the store is asked: one that fails may have kept it all the same.
        self.keeps(operation);
        keep(self.lease())
    }

    /// A store may keep something under `operation`. One whose start was never told ([`Self::begin`])
    /// is not named for deletion, since nothing says when it is in hand no more.
    fn keeps(&self, operation: &OperationIdentity<'_>) {
        if let Some(told) = self.operations().get_mut(&KeptIdentity::of(operation)) {
            told.kept = true;
        }
    }

    /// The operations a write of the session is to delete what the store keeps under
    /// ([`crate::Write::over`]): each that no start in hand is of and that `goes_on` denies, which
    /// says whether the session, as the write keeps it, may start the operation again.
    pub fn over(&self, goes_on: impl Fn(&OperationIdentity<'_>) -> bool) -> Vec<KeptIdentity> {
        self.operations()
            .iter()
            .filter(|(operation, told)| {
                told.kept && told.in_hand == 0 && !goes_on(&operation.identity())
            })
            .map(|(operation, _)| operation.clone())
            .collect()
    }

    /// The store kept the write that named `over` ([`Self::over`]): they are named no more.
    pub fn deleted(&self, over: &[KeptIdentity]) {
        let mut operations = self.operations();
        for operation in over {
            operations.remove(operation);
        }
    }

    /// The session is being removed: from here on nothing is kept for it, by a start in hand
    /// either, and every operation of its is over. Answers those a store may keep something under,
    /// which the write that removes the session deletes. Waits for a keep the store is making.
    pub fn end(&self) -> Vec<KeptIdentity> {
        *self.open.write().unwrap_or_else(PoisonError::into_inner) = false;
        self.operations()
            .iter()
            .filter(|(_, told)| told.kept)
            .map(|(operation, _)| operation.clone())
            .collect()
    }
}

/// A start of an operation, in hand until this is dropped ([`Tenure::begin`]).
#[derive(Debug)]
#[must_use = "a start is in hand only while this is held"]
pub struct Operation {
    tenure: Arc<Tenure>,
    operation: KeptIdentity,
}

impl Drop for Operation {
    fn drop(&mut self) {
        let mut operations = self.tenure.operations();
        if let Some(told) = operations.get_mut(&self.operation) {
            told.in_hand -= 1;
            // One a store keeps nothing under has nothing to delete.
            if told.in_hand == 0 && !told.kept {
                operations.remove(&self.operation);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FactIdentity, Identity, MemoryStore, SessionStore, LATEST_MOMENT};

    fn call(start: u64) -> KeptIdentity {
        KeptIdentity::of(&OperationIdentity::Invocation(Identity {
            session: "s",
            incarnation: None,
            invoke: "post",
            start,
        }))
    }

    fn carried(position: u64) -> KeptIdentity {
        KeptIdentity::of(&OperationIdentity::Fact(FactIdentity {
            store: "own",
            position,
            machine: "order_out",
            seam: "tracker",
            operation: "create",
        }))
    }

    fn request() -> KeptRequest {
        KeptRequest {
            request: b"POST".to_vec(),
            kept_ms: 1,
        }
    }

    /// The tenure of the session `key` that `store` holds the lease of.
    fn tenure(store: &MemoryStore, key: &str) -> Arc<Tenure> {
        let lease = store.acquire(key, "p", LATEST_MOMENT, 0).expect("a lease");
        Arc::new(Tenure::new(key, lease.fence))
    }

    /// An operation is over once no start in hand is of it and the session goes on without it. Red
    /// if one in hand is named: its start keeps its request after the deletion and is sent again.
    #[test]
    fn an_operation_in_hand_is_not_over() {
        let store = MemoryStore::new();
        let tenure = tenure(&store, "k");
        let started = tenure.begin(call(1), false);
        assert_eq!(
            tenure
                .keep_request(&store, &call(1).identity(), &request())
                .expect("a keep"),
            Keeping::Kept
        );
        assert!(tenure.has_one_in_hand());
        assert_eq!(tenure.over(|_| false), [], "its start is in hand");
        drop(started);
        assert!(!tenure.has_one_in_hand());
        assert_eq!(tenure.over(|_| true), [], "the session goes on with it");
        assert_eq!(tenure.over(|_| false), [call(1)]);
        assert_eq!(
            tenure.over(|_| false),
            [call(1)],
            "named until a write deleted it"
        );
        tenure.deleted(&[call(1)]);
        assert_eq!(tenure.over(|_| false), []);
    }

    /// Only an operation something may be kept under is named: one that kept its request, or a start
    /// a restore made again, for which an earlier process may have. Red if a start of either kind
    /// is forgotten as it ends, or one that kept nothing is remembered.
    #[test]
    fn an_operation_nothing_is_kept_under_is_forgotten_with_its_start() {
        let store = MemoryStore::new();
        let tenure = tenure(&store, "k");
        drop(tenure.begin(call(1), false));
        assert_eq!(tenure.over(|_| false), [], "it asked for no keep");
        drop(tenure.begin(call(2), true));
        assert_eq!(tenure.over(|_| false), [call(2)], "a restart");
        let found = tenure.begin(call(3), false);
        store
            .keep_request(&call(3).identity(), None, &request())
            .expect("a keep of an earlier start");
        assert_eq!(
            tenure
                .kept_request(&store, &call(3).identity())
                .expect("a read"),
            Some(request())
        );
        drop(found);
        assert_eq!(tenure.over(|_| false), [call(2), call(3)]);
        tenure
            .keep_request(&store, &call(4).identity(), &request())
            .expect("a keep no start was told of");
        assert_eq!(
            tenure.over(|_| false),
            [call(2), call(3)],
            "nothing says when it is in hand no more"
        );
    }

    /// A session being removed keeps nothing more, whoever still acts for it, and names all it may
    /// have kept. Red if a start in hand keeps its request after the removal deleted what the
    /// session kept: no write deletes that one.
    #[test]
    fn a_session_being_removed_keeps_nothing_more() {
        let store = MemoryStore::new();
        let tenure = tenure(&store, "k");
        let first = tenure.begin(call(1), false);
        tenure
            .keep_request(&store, &call(1).identity(), &request())
            .expect("a keep");
        let late = tenure.begin(call(2), false);
        assert_eq!(tenure.end(), [call(1)], "in hand or not");
        assert_eq!(
            tenure
                .keep_request(&store, &call(2).identity(), &request())
                .expect("a keep the tenure refuses"),
            Keeping::Superseded
        );
        assert_eq!(
            store.kept_request(&call(2).identity()).expect("a read"),
            None
        );
        drop((first, late));
    }

    /// The entry of a journal is carried out while a start made for it is in hand. Red if another
    /// entry's start, or an invocation's, is taken for one.
    #[test]
    fn an_entry_is_carried_out_while_a_start_for_it_is_in_hand() {
        let store = MemoryStore::new();
        let tenure = tenure(&store, "k");
        let own = tenure.begin(call(7), false);
        let started = tenure.begin(carried(7), false);
        let again = tenure.begin(carried(7), false);
        assert!(tenure.carries_out(7));
        assert!(!tenure.carries_out(8));
        drop(started);
        assert!(tenure.carries_out(7), "another start is in hand");
        drop(again);
        assert!(!tenure.carries_out(7));
        drop(own);
    }
}
