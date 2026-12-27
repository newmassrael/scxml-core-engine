// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A store of which one kind of call fails while the others are answered.

use super::*;
use sce_rust_session_store::{
    Address, AddressSecret, Admission, Appended, AsOf, AsOfCursor, AsOfError, Changelog, Cursor,
    Ended, Exchange, Expiry, Join, Joined, JournalPage, Judging, Membership, Named, Note,
    Observation, Outbox, Owing, PersonKey, Queue, QueueName, QueuePage, QueueStore, Renewal,
    Revocation, RevokedMember, RowPlace, SealedRow, Settlement, Settling, Stream, Subscribing,
    Subscription, SubscriptionStore, Terms,
};

/// What another thread does while a journal is read.
pub(super) type Meanwhile = Box<dyn FnOnce() + Send>;

/// What another process or another thread does to a store once a sweep of its members is written.
pub(super) type AfterSweep = Box<dyn FnOnce(&MemoryStore) + Send>;

/// A store that answers every call as `inner` does but the reading of a membership while
/// `unread` is set, the save of a session while `unsaved` is, its removal while `unremoved` is,
/// the giving back of a lease while `unreleased` is, the sweep of members while `unswept` is, the
/// reading of a changelog while `unlisted` is and the reading of the journal while `unasked` is,
/// each of which then fails as a medium that is down fails it. What `swept` holds is done to
/// `inner` once, after a sweep's write and before the sweep answers. The first reading of the
/// journal it answers does what `meanwhile` holds first.
#[derive(Default)]
pub(super) struct HalfDown {
    pub(super) inner: MemoryStore,
    pub(super) unread: AtomicBool,
    pub(super) unsaved: AtomicBool,
    pub(super) unremoved: AtomicBool,
    pub(super) unreleased: AtomicBool,
    pub(super) unswept: AtomicBool,
    pub(super) swept: Mutex<Option<AfterSweep>>,
    pub(super) unlisted: AtomicBool,
    pub(super) unasked: AtomicBool,
    pub(super) meanwhile: Mutex<Option<Meanwhile>>,
}

impl SessionStore for HalfDown {
    fn machine(&self) -> &str {
        self.inner.machine()
    }

    fn get(&self, key: &str) -> Result<Option<Stored>, Failure> {
        self.inner.get(key)
    }

    fn write(&self, key: &str, write: &Write<'_>) -> Result<Written, WriteError> {
        let fails = match write.change {
            Change::Keep { .. } => &self.unsaved,
            Change::Remove => &self.unremoved,
        };
        if fails.load(Ordering::SeqCst) {
            return Err(WriteError::Failed(Failure::new("the medium is down")));
        }
        self.inner.write(key, write)
    }

    fn due_before(&self, ms: u64, limit: usize) -> Result<Vec<Due>, Failure> {
        self.inner.due_before(ms, limit)
    }

    fn indexed(&self, key: &str) -> String {
        self.inner.indexed(key)
    }

    fn key_of(&self, indexed: &str) -> Result<Option<String>, Failure> {
        self.inner.key_of(indexed)
    }

    fn indexed_after(&self, after: Option<&str>, limit: usize) -> Result<Vec<String>, Failure> {
        self.inner.indexed_after(after, limit)
    }

    fn acquire(
        &self,
        key: &str,
        owner: &str,
        ttl_ms: u64,
        now_ms: u64,
    ) -> Result<Lease, AcquireError> {
        self.inner.acquire(key, owner, ttl_ms, now_ms)
    }

    fn renew(&self, key: &str, fence: u64, ttl_ms: u64, now_ms: u64) -> Result<Lease, LeaseError> {
        self.inner.renew(key, fence, ttl_ms, now_ms)
    }

    fn release(&self, key: &str, fence: u64) -> Result<(), LeaseError> {
        if self.unreleased.load(Ordering::SeqCst) {
            return Err(LeaseError::Failed(Failure::new("the medium is down")));
        }
        self.inner.release(key, fence)
    }

    fn append(
        &self,
        appends: &[Append<'_>],
        now_ms: u64,
    ) -> Result<Vec<Option<Appended>>, Failure> {
        self.inner.append(appends, now_ms)
    }

    fn outbox(&self, client: &str) -> Result<Option<Outbox>, Failure> {
        self.inner.outbox(client)
    }

    fn open_outbox(&self, client: &str, incarnation: &str, now_ms: u64) -> Result<Outbox, Failure> {
        self.inner.open_outbox(client, incarnation, now_ms)
    }

    fn acknowledge(
        &self,
        client: &str,
        incarnation: &str,
        through: u64,
        now_ms: u64,
    ) -> Result<u64, Failure> {
        self.inner.acknowledge(client, incarnation, through, now_ms)
    }

    fn expire(&self, client: &str, before_ms: u64, limit: usize) -> Result<Expiry, Failure> {
        self.inner.expire(client, before_ms, limit)
    }

    fn notes(&self, key: &str) -> Result<Vec<Note>, Failure> {
        self.inner.notes(key)
    }

    fn outbox_clients_after(
        &self,
        after: Option<&str>,
        limit: usize,
    ) -> Result<Vec<String>, Failure> {
        self.inner.outbox_clients_after(after, limit)
    }
}

impl MembershipStore for HalfDown {
    fn offer_as(
        &self,
        member: &str,
        join: &Join<'_>,
        ttl_ms: u64,
        now_ms: u64,
    ) -> Result<Joined, Failure> {
        self.inner.offer_as(member, join, ttl_ms, now_ms)
    }

    fn admit_as(
        &self,
        member: &str,
        exchange: &Exchange<'_>,
        terms: Terms,
        now_ms: u64,
    ) -> Result<Admission, Failure> {
        self.inner.admit_as(member, exchange, terms, now_ms)
    }

    fn judge_offer(
        &self,
        member: &str,
        incarnation: u64,
        most: u32,
        now_ms: u64,
    ) -> Result<Judging, Failure> {
        self.inner.judge_offer(member, incarnation, most, now_ms)
    }

    fn membership(&self, member: &str) -> Result<Membership, Failure> {
        if self.unread.load(Ordering::SeqCst) {
            return Err(Failure::new("the medium is down"));
        }
        self.inner.membership(member)
    }

    fn end_expired(&self, before_ms: u64, limit: usize) -> Result<Vec<Ended>, Failure> {
        if self.unswept.load(Ordering::SeqCst) {
            return Err(Failure::new("the medium is down"));
        }
        let ended = self.inner.end_expired(before_ms, limit)?;
        let after = lock(&self.swept).take();
        if let Some(after) = after {
            after(&self.inner);
        }
        Ok(ended)
    }

    fn end_revoked(&self, revocation: Revocation<'_>) -> Result<Vec<RevokedMember>, Failure> {
        self.inner.end_revoked(revocation)
    }

    fn renew_delegation(
        &self,
        member: &str,
        incarnation: u64,
        person: PersonKey<'_>,
        until_ms: u64,
        now_ms: u64,
    ) -> Result<Renewal, Failure> {
        self.inner
            .renew_delegation(member, incarnation, person, until_ms, now_ms)
    }

    fn delegated_after(&self, after: Option<&str>, limit: usize) -> Result<Vec<String>, Failure> {
        self.inner.delegated_after(after, limit)
    }

    fn reseal_delegation(
        &self,
        member: &str,
        incarnation: u64,
        held: &[u8],
        sealed: &[u8],
    ) -> Result<bool, Failure> {
        self.inner
            .reseal_delegation(member, incarnation, held, sealed)
    }

    fn member_entry(&self, member: &str) -> String {
        self.inner.member_entry(member)
    }

    fn credential_entry(&self, credential: &str) -> String {
        self.inner.credential_entry(credential)
    }

    fn settle(&self, settling: &[Settling<'_>]) -> Result<Settlement, Failure> {
        self.inner.settle(settling)
    }

    fn keep_address_secret(&self, drawn: &[u8]) -> Result<AddressSecret, Failure> {
        self.inner.keep_address_secret(drawn)
    }

    fn address_secret(&self) -> Result<Option<Vec<u8>>, Failure> {
        self.inner.address_secret()
    }

    fn reseal_address_secret(&self, held: &[u8], sealed: &[u8]) -> Result<bool, Failure> {
        self.inner.reseal_address_secret(held, sealed)
    }
}

impl SubscriptionStore for HalfDown {
    fn subscribe(
        &self,
        member: &str,
        incarnation: u64,
        number: u64,
        named: Named<'_>,
        max_subscriptions: u64,
        now_ms: u64,
    ) -> Result<Subscribing, Failure> {
        self.inner.subscribe(
            member,
            incarnation,
            number,
            named,
            max_subscriptions,
            now_ms,
        )
    }

    fn unsubscribe(
        &self,
        member: &str,
        incarnation: u64,
        number: u64,
        now_ms: u64,
    ) -> Result<bool, Failure> {
        self.inner.unsubscribe(member, incarnation, number, now_ms)
    }

    fn subscriptions(
        &self,
        member: &str,
        incarnation: u64,
        now_ms: u64,
    ) -> Result<Vec<Subscription>, Failure> {
        self.inner.subscriptions(member, incarnation, now_ms)
    }

    fn subscribed_after(
        &self,
        after: Option<(u64, u64)>,
        limit: usize,
    ) -> Result<Vec<(u64, Subscription)>, Failure> {
        self.inner.subscribed_after(after, limit)
    }

    fn reseal_subscription(
        &self,
        incarnation: u64,
        number: u64,
        held: &[u8],
        sealed: &[u8],
    ) -> Result<bool, Failure> {
        self.inner
            .reseal_subscription(incarnation, number, held, sealed)
    }
}

impl ValueStore for HalfDown {
    fn changelog(&self, key: &str, of: Published<'_>) -> Result<Option<Changelog>, Failure> {
        if self.unlisted.load(Ordering::SeqCst) {
            return Err(Failure::new("the medium is down"));
        }
        self.inner.changelog(key, of)
    }

    fn owed_together(
        &self,
        key: &str,
        asked: &[(Published<'_>, Cursor<'_>)],
        limit: usize,
    ) -> Result<Vec<Option<Owing>>, Failure> {
        self.inner.owed_together(key, asked, limit)
    }

    fn held(&self, address: &Address) -> Result<u64, Failure> {
        self.inner.held(address)
    }

    fn value_rows_after(
        &self,
        after: Option<&RowPlace>,
        limit: usize,
    ) -> Result<Vec<RowPlace>, Failure> {
        self.inner.value_rows_after(after, limit)
    }

    fn sealed_value_row(&self, place: &RowPlace) -> Result<Option<SealedRow>, Failure> {
        self.inner.sealed_value_row(place)
    }

    fn reseal_value_row(
        &self,
        place: &RowPlace,
        held: &SealedRow,
        sealed: &SealedRow,
    ) -> Result<bool, Failure> {
        self.inner.reseal_value_row(place, held, sealed)
    }
}

impl QueueStore for HalfDown {
    fn identity(&self) -> Result<String, Failure> {
        self.inner.identity()
    }

    fn queued(&self, queue: Queue<'_>, after: u64, limit: usize) -> Result<QueuePage, Failure> {
        self.inner.queued(queue, after, limit)
    }

    fn queue_depth(&self, queue: Queue<'_>) -> Result<u64, Failure> {
        self.inner.queue_depth(queue)
    }

    fn queue_read_through(&self, queue: Queue<'_>) -> Result<u64, Failure> {
        self.inner.queue_read_through(queue)
    }

    fn keep_queue_read(&self, queue: Queue<'_>, position: u64) -> Result<u64, Failure> {
        self.inner.keep_queue_read(queue, position)
    }

    fn queues_after(
        &self,
        after: Option<Queue<'_>>,
        limit: usize,
    ) -> Result<Vec<QueueName>, Failure> {
        self.inner.queues_after(after, limit)
    }

    fn reseal_queued(
        &self,
        queue: Queue<'_>,
        position: u64,
        held: &[u8],
        envelope: &[u8],
    ) -> Result<bool, Failure> {
        self.inner.reseal_queued(queue, position, held, envelope)
    }
}

impl JournalStore for HalfDown {
    fn store_identity(&self) -> Result<String, Failure> {
        self.inner.store_identity()
    }

    fn after(&self, position: u64, limit: usize) -> Result<JournalPage, Failure> {
        if self.unasked.load(Ordering::SeqCst) {
            return Err(Failure::new("the journal is unavailable"));
        }
        let meanwhile = lock(&self.meanwhile).take();
        if let Some(meanwhile) = meanwhile {
            meanwhile();
        }
        JournalStore::after(&self.inner, position, limit)
    }

    fn stream(&self, stream: Stream<'_>, after: u64, limit: usize) -> Result<JournalPage, Failure> {
        self.inner.stream(stream, after, limit)
    }

    fn position_at(&self, ms: u64) -> Result<u64, Failure> {
        self.inner.position_at(ms)
    }

    fn as_of(
        &self,
        stream: Stream<'_>,
        as_of: &AsOf,
        after: AsOfCursor,
        limit: usize,
    ) -> Result<JournalPage, AsOfError> {
        self.inner.as_of(stream, as_of, after, limit)
    }

    fn observe(
        &self,
        name: &str,
        origin: &str,
        version: &[u8],
        fact: &Fact<'_>,
        now_ms: u64,
    ) -> Result<Observation, Failure> {
        self.inner.observe(name, origin, version, fact, now_ms)
    }

    fn reseal_journaled(&self, position: u64, held: &[u8], data: &[u8]) -> Result<bool, Failure> {
        self.inner.reseal_journaled(position, held, data)
    }

    fn read_through(&self, reader: &str) -> Result<u64, Failure> {
        self.inner.read_through(reader)
    }

    fn keep_read(&self, reader: &str, position: u64) -> Result<u64, Failure> {
        self.inner.keep_read(reader, position)
    }
}
