// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a pool decides of one session's slot under the slot's locks (docs/adr/0107, D3;
//! docs/adr/0109, D1; SCE_MESH.md section 14.4): whether an input for a key is admitted, to the
//! session the table holds for it or to a new one, or meets a bound; how an inbox counts what it
//! holds, and when a session may leave the table; and the lease the process holds on the key,
//! when it comes due for renewal, and what is written and given up under it. `Pool` holds the
//! table, the inputs, the clock and the store, and decides none of this. These rules are here by
//! themselves, over counts, fences and moments alone, and proved by Verus (docs/adr/0115, D13): a
//! stopping pool admits nothing; the table holds no more sessions than `max_live` and an inbox no
//! more of the inputs its bound counts than `max_inbox`; every input an inbox took is applied once by its session or
//! answered when the session left the table, which it leaves by itself only when its inbox holds
//! nothing;
//! a lease keeps the fence it was granted, a lost lease is neither written under nor renewed, and
//! a release gives up only the lease held; a renewal comes due when the pool wakes for it; and what
//! a process answers from its memory is of a lease no other can have taken, whose clock reads no
//! more than a tenth of the term ahead.
//!
//! Who holds which lock and when is the pool's (`crate::pool`), judged by the model
//! `SessionPool` (docs/formal/SessionPool.tla): a post and a removal both hold the table, so no
//! input reaches an inbox that left it; a session leaves the table only in a thread that holds its
//! slot's `live` lock, so never while another serves it; and the stop is set and read with the
//! table held, so no admit lands after a stop drained the inboxes.
//!
//! Taken as given, and judged elsewhere: what the shell posts and takes is what it tells the
//! [`Door`] (the inbox's queue and its door move together, in `Pool`'s one place for each); an
//! inbox holds fewer inputs than a `usize` counts; and a fence the store grants names the lease
//! it granted (the store's own rules, `sce_rust_session_store`'s `rules/lease.rs`).
//!
//! The contracts and the proofs are read by Verus and by nothing else: without `cfg(verus_only)`
//! this file is the plain Rust it compiles as, and needs no crate. What is proved is of this code,
//! with no second rendering of it. `docs/formal/proofs.json` declares the proof, and the changes
//! of this code that it must refuse.

#[cfg(verus_only)]
use vstd::prelude::*;

/// Which bound of what the pool holds in memory an input met (docs/adr/0109, D1).
#[cfg_attr(verus_only, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Full {
    /// Its session's inbox holds `sessions.max_inbox` of the inputs the bound counts.
    Inbox,
    /// Its key is not in memory, and the pool holds `sessions.max_live`.
    Live,
    /// The pool is stopping (`Pool::stop`): it admits nothing.
    Stopping,
}

/// What one session's inbox holds, as the pool's bounds count it: how many inputs, how many of
/// them the bound `max_inbox` counts, and whether the inbox is closed, which it is once its
/// session left the table. The inputs the bound counts are those that arrive from outside the
/// pool and wait for their session: an envelope, and an entry of a followed journal, which waits
/// as an envelope does so that a follower that cannot keep up stops its reader at the bound
/// (docs/adr/0114, D4), unless the entry was handed past the bound to a session whose envelopes
/// wait for the reader (docs/adr/0116, D5). Which inputs those are is
/// `Input::waits_as_an_envelope`'s, in `crate::pool`; every other input is told ([`Door::tell`]).
#[cfg_attr(verus_only, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Door {
    held: usize,
    bounded: usize,
    closed: bool,
}

#[cfg_attr(verus_only, verus_verify)]
impl Door {
    /// The inbox of a session the table takes in: it holds nothing.
    #[cfg_attr(verus_only, verus_spec(made =>
        ensures
            made.held == 0,
            made.bounded == 0,
            !made.closed,
    ))]
    pub(crate) const fn open() -> Door {
        Door {
            held: 0,
            bounded: 0,
            closed: false,
        }
    }

    /// Whether the inbox holds no input.
    #[cfg_attr(verus_only, verus_spec(empty =>
        ensures
            empty == (self.held == 0),
    ))]
    pub(crate) fn is_empty(&self) -> bool {
        self.held == 0
    }

    /// An input the bound counts is posted to the inbox: whether it is taken, which it is while
    /// fewer than `max_inbox` of those wait in it. One refused changes nothing.
    #[cfg_attr(verus_only, verus_spec(taken =>
        requires
            old(self).held < usize::MAX,
        ensures
            taken == (old(self).bounded < max_inbox as usize),
            taken ==> final(self).held == old(self).held + 1
                && final(self).bounded == old(self).bounded + 1
                && final(self).closed == old(self).closed,
            !taken ==> *final(self) == *old(self),
    ))]
    pub(crate) fn post(&mut self, max_inbox: u32) -> bool {
        if self.bounded >= max_inbox as usize {
            return false;
        }
        self.held += 1;
        self.bounded += 1;
        true
    }

    /// An input the bound does not count is put in the inbox: one the pool makes itself (a link's
    /// readiness, a wake, a note), at most one per session for each call of the host's; a tick, of
    /// which an inbox holds one at most; or an entry of a followed journal handed past the bound to
    /// a session whose envelopes wait for the reader, which the reader's window bounds instead
    /// (docs/adr/0116, D5).
    #[cfg_attr(verus_only, verus_spec(
        requires
            old(self).held < usize::MAX,
        ensures
            final(self).held == old(self).held + 1,
            final(self).bounded == old(self).bounded,
            final(self).closed == old(self).closed,
    ))]
    pub(crate) fn tell(&mut self) {
        self.held += 1;
    }

    /// The session's owner took the inbox's oldest input, one the bound counts when `counted`.
    #[cfg_attr(verus_only, verus_spec(
        requires
            old(self).held > 0,
            counted ==> old(self).bounded > 0,
            !counted ==> old(self).bounded < old(self).held,
        ensures
            final(self).held == old(self).held - 1,
            final(self).bounded
                == (if counted { old(self).bounded - 1 } else { old(self).bounded as int }),
            final(self).closed == old(self).closed,
    ))]
    pub(crate) fn took(&mut self, counted: bool) {
        self.held -= 1;
        if counted {
            self.bounded -= 1;
        }
    }

    /// The session is to leave the table, which it does by itself only when its inbox holds
    /// nothing, so that no input it took is dropped: whether it is out, closed now or before. One
    /// that holds an input stays, open, and its owner takes the input.
    #[cfg_attr(verus_only, verus_spec(out =>
        ensures
            out == (old(self).closed || old(self).held == 0),
            out ==> final(self).closed && final(self).held == old(self).held
                && final(self).bounded == old(self).bounded,
            !out ==> *final(self) == *old(self),
    ))]
    pub(crate) fn retire(&mut self) -> bool {
        if self.closed {
            return true;
        }
        if self.held > 0 {
            return false;
        }
        self.closed = true;
        true
    }

    /// The session leaves the table whatever its inbox holds (its key is no longer this
    /// process's, or the pool stopped): the inbox is closed and empty, and the count of what it
    /// held is given back, each of which the pool answers.
    #[cfg_attr(verus_only, verus_spec(given =>
        ensures
            given == old(self).held,
            final(self).closed,
            final(self).held == 0,
            final(self).bounded == 0,
    ))]
    pub(crate) fn close(&mut self) -> usize {
        let given = self.held;
        self.closed = true;
        self.held = 0;
        self.bounded = 0;
        given
    }
}

/// What becomes of an input the bound counts posted for a session, with the table held: `door` is
/// the door of the session the table holds for its key, or `None` when it holds none, and `live`
/// how many sessions it holds. A stopping pool admits nothing; a key the table holds no session
/// for is given a new one while the table holds fewer than `max_live`; and the session's inbox
/// takes the input while fewer than `max_inbox` of those wait in it. Admitted, the door after
/// the post.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(admitted =>
    requires
        door matches Some(before) ==> before.held < usize::MAX,
    ensures
        match admitted {
            Ok(after) => !stopping && match door {
                Some(before) => before.bounded < max_inbox as usize
                    && after.held == before.held + 1
                    && after.bounded == before.bounded + 1
                    && after.closed == before.closed,
                None => live < max_live as usize && 0 < max_inbox
                    && after.held == 1 && after.bounded == 1 && !after.closed,
            },
            Err(full) => match full {
                Full::Stopping => stopping,
                Full::Live => !stopping && door is None && live >= max_live as usize,
                Full::Inbox => !stopping && match door {
                    Some(before) => before.bounded >= max_inbox as usize,
                    None => live < max_live as usize && max_inbox == 0,
                },
            },
        },
))]
pub(crate) fn admission(
    stopping: bool,
    door: Option<Door>,
    live: usize,
    max_live: u32,
    max_inbox: u32,
) -> Result<Door, Full> {
    if stopping {
        return Err(Full::Stopping);
    }
    let mut door = match door {
        Some(door) => door,
        None => {
            if live >= max_live as usize {
                return Err(Full::Live);
            }
            Door::open()
        }
    };
    if door.post(max_inbox) {
        Ok(door)
    } else {
        Err(Full::Inbox)
    }
}

/// How many more sessions a table that holds `live` may take in before it holds `max_live`.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(left =>
    ensures
        left as int == (if live < max_live as usize { max_live as int - live as int } else { 0 }),
))]
pub(crate) fn room(live: usize, max_live: u32) -> usize {
    let most = max_live as usize;
    if live >= most {
        return 0;
    }
    most - live
}

/// The lease the process holds on a session's key, as the pool keeps it beside the session.
#[cfg_attr(verus_only, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct KeyLease {
    state: Tenure,
    /// When the store was asked for what it last answered of a lease held, its grant or a renewal,
    /// read before the call on the process's monotonic clock: `None` before the first. One that
    /// stands for an earlier lease is an earlier moment, so what is judged by it ends sooner.
    asked_ms: Option<u64>,
}

/// Where a lease stands. Read only through a [`KeyLease`], whose field holding it no code
/// outside this module reaches.
#[cfg_attr(verus_only, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tenure {
    /// The process holds no lease on the key.
    Unheld,
    /// The process holds the lease of fence `fence`, last granted or renewed at `renewed_ms`.
    Held { fence: u64, renewed_ms: u64 },
    /// Taken over, or not renewed: the session is dropped at its next run.
    Lost,
}

/// The moment a lease renewed at `renewed_ms` comes due again, every `every_ms`: their sum, or
/// the last moment there is, so that a renewal never comes due early by wrapping.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(moment =>
    ensures
        moment as int == when_due(renewed_ms, every_ms),
))]
pub(crate) fn renewal_moment(renewed_ms: u64, every_ms: u64) -> u64 {
    if renewed_ms > u64::MAX - every_ms {
        u64::MAX
    } else {
        renewed_ms + every_ms
    }
}

#[cfg_attr(verus_only, verus_verify)]
impl KeyLease {
    /// The process holds no lease on the key yet.
    #[cfg_attr(verus_only, verus_spec(made =>
        ensures
            made.state is Unheld,
    ))]
    pub(crate) const fn unheld() -> KeyLease {
        KeyLease {
            state: Tenure::Unheld,
            asked_ms: None,
        }
    }

    /// The store granted the lease of `fence` at `now_ms`.
    #[cfg_attr(verus_only, verus_spec(
        ensures
            final(self).state == (Tenure::Held { fence, renewed_ms: now_ms }),
            final(self).asked_ms == old(self).asked_ms,
    ))]
    pub(crate) fn granted(&mut self, fence: u64, now_ms: u64) {
        self.state = Tenure::Held {
            fence,
            renewed_ms: now_ms,
        };
    }

    /// The fence a write of the session is made under: the one of the lease held, and none
    /// when the process holds none or lost it, so that a session whose key it lost writes nothing.
    #[cfg_attr(verus_only, verus_spec(held =>
        ensures
            self.state matches Tenure::Held { fence, .. } ==> held == Some(fence),
            !(self.state is Held) ==> held is None,
    ))]
    pub(crate) fn fence(&self) -> Option<u64> {
        match self.state {
            Tenure::Held { fence, .. } => Some(fence),
            Tenure::Unheld | Tenure::Lost => None,
        }
    }

    /// Whether the lease was lost, so that the session's run drops it before it takes an input.
    #[cfg_attr(verus_only, verus_spec(lost =>
        ensures
            lost == (self.state is Lost),
    ))]
    pub(crate) fn is_lost(&self) -> bool {
        matches!(self.state, Tenure::Lost)
    }

    /// The fence of the lease to renew at `now_ms`, renewed every `every_ms`: the lease held, once
    /// `every_ms` passed since it was last granted or renewed; none otherwise.
    #[cfg_attr(verus_only, verus_spec(due =>
        ensures
            self.state matches Tenure::Held { fence, renewed_ms } ==> due
                == (if now_ms as int >= when_due(renewed_ms, every_ms) {
                    Some(fence)
                } else {
                    None
                }),
            !(self.state is Held) ==> due is None,
    ))]
    pub(crate) fn renewal_due(&self, now_ms: u64, every_ms: u64) -> Option<u64> {
        match self.state {
            Tenure::Held { fence, renewed_ms } => {
                if now_ms >= renewal_moment(renewed_ms, every_ms) {
                    Some(fence)
                } else {
                    None
                }
            }
            Tenure::Unheld | Tenure::Lost => None,
        }
    }

    /// The moment the lease held comes due for renewal, every `every_ms`, which the pool wakes at;
    /// none when it holds none.
    #[cfg_attr(verus_only, verus_spec(at =>
        ensures
            self.state matches Tenure::Held { renewed_ms, .. }
                ==> (at matches Some(moment) && moment as int == when_due(renewed_ms, every_ms)),
            !(self.state is Held) ==> at is None,
    ))]
    pub(crate) fn next_renewal_ms(&self, every_ms: u64) -> Option<u64> {
        match self.state {
            Tenure::Held { renewed_ms, .. } => Some(renewal_moment(renewed_ms, every_ms)),
            Tenure::Unheld | Tenure::Lost => None,
        }
    }

    /// Whether the lease held is the one of fence `fence`.
    #[cfg_attr(verus_only, verus_spec(is_held =>
        ensures
            is_held == (self.state matches Tenure::Held { fence: held, .. } && held == fence),
    ))]
    pub(crate) fn holds(&self, fence: u64) -> bool {
        match self.state {
            Tenure::Held { fence: held, .. } => held == fence,
            Tenure::Unheld | Tenure::Lost => false,
        }
    }

    /// The store renewed the lease of `fence` at `now_ms`: the lease held keeps its fence, and comes
    /// due again from then. The answer is about that lease alone, which may have been given up or
    /// lost while the store worked: any other the process holds by now stays as it is, and a renewal
    /// revives no lease that was lost.
    #[cfg_attr(verus_only, verus_spec(
        ensures
            old(self).state matches Tenure::Held { fence: held, .. } ==> final(self).state
                == (if held == fence {
                    Tenure::Held { fence: held, renewed_ms: now_ms }
                } else {
                    old(self).state
                }),
            final(self).asked_ms == old(self).asked_ms,
            !(old(self).state is Held) ==> *final(self) == *old(self),
    ))]
    pub(crate) fn renewed(&mut self, fence: u64, now_ms: u64) {
        if self.holds(fence) {
            self.state = Tenure::Held {
                fence,
                renewed_ms: now_ms,
            };
        }
    }

    /// The store refused to renew the lease of `fence` as lost. Whether that lost the lease held:
    /// one given up while the store worked is refused as well, and any other the process holds by
    /// now stays as it is.
    #[cfg_attr(verus_only, verus_spec(lost =>
        ensures
            lost == (old(self).state matches Tenure::Held { fence: held, .. } && held == fence),
            lost ==> final(self).state is Lost && final(self).asked_ms == old(self).asked_ms,
            !lost ==> *final(self) == *old(self),
    ))]
    pub(crate) fn refused(&mut self, fence: u64) -> bool {
        let held = self.holds(fence);
        if held {
            self.lose();
        }
        held
    }

    /// The store refused a renewal as lost, or a write as fenced out: another process holds the
    /// key.
    #[cfg_attr(verus_only, verus_spec(
        ensures
            final(self).state is Lost,
            final(self).asked_ms == old(self).asked_ms,
    ))]
    pub(crate) fn lose(&mut self) {
        self.state = Tenure::Lost;
    }

    /// The session was dropped without giving the lease up: the key is another's, its lease ran
    /// out, or the store just failed what the session was loaded or ended by and is asked for no
    /// more.
    #[cfg_attr(verus_only, verus_spec(
        ensures
            final(self).state is Unheld,
            final(self).asked_ms == old(self).asked_ms,
    ))]
    pub(crate) fn forget(&mut self) {
        self.state = Tenure::Unheld;
    }

    /// The session gives its lease up: the fence of the lease held, which the store releases, and
    /// none when the process holds none or lost it, since a lease taken over is not this
    /// process's to give up.
    #[cfg_attr(verus_only, verus_spec(given =>
        ensures
            final(self).state is Unheld,
            final(self).asked_ms == old(self).asked_ms,
            old(self).state matches Tenure::Held { fence, .. } ==> given == Some(fence),
            !(old(self).state is Held) ==> given is None,
    ))]
    pub(crate) fn give_up(&mut self) -> Option<u64> {
        let given = self.fence();
        self.state = Tenure::Unheld;
        given
    }
}

/// How much of a lease of `ttl_ms` the process that holds it answers by: nine tenths of it, rounded
/// down. The tenth left out is how far apart the clocks of two processes of one store may read the
/// time (docs/SCE_SERVER_DEPLOY.md, section 6).
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(term =>
    ensures
        term as int == nine_tenths(ttl_ms),
))]
fn safe_term(ttl_ms: u64) -> u64 {
    ttl_ms / 10 * 9 + ttl_ms % 10 * 9 / 10
}

/// What the process answers by when it writes nothing, and so asks no store whether the key is
/// still its own (docs/adr/0238, step 8, item 18).
#[cfg_attr(verus_only, verus_verify)]
impl KeyLease {
    /// The store was asked for the lease of `fence`, or for its renewal, at `monotonic_ms`, and
    /// granted it: the term is counted from before it was asked, by a clock nobody sets. An answer
    /// about another fence than the one held moves nothing.
    #[cfg_attr(verus_only, verus_spec(
        ensures
            final(self).state == old(self).state,
            old(self).state matches Tenure::Held { fence: held, .. } ==> final(self).asked_ms
                == (if held == fence { Some(monotonic_ms) } else { old(self).asked_ms }),
            !(old(self).state is Held) ==> *final(self) == *old(self),
    ))]
    pub(crate) fn asked_at(&mut self, fence: u64, monotonic_ms: u64) {
        if self.holds(fence) {
            self.asked_ms = Some(monotonic_ms);
        }
    }

    /// Whether the process may answer for the key from its memory at `now_ms` on the wall clock and
    /// `monotonic_ms` on its monotonic one, of a lease of `ttl_ms`: less than [`safe_term`] of the
    /// term passed by either. The wall clock is the one another process takes the key by, at the
    /// moment the term ends and not after it, and the monotonic one tells a wall clock that was set
    /// back.
    #[cfg_attr(verus_only, verus_spec(answered =>
        ensures
            answered == match self.state {
                Tenure::Held { renewed_ms, .. } => match self.asked_ms {
                    Some(asked_ms) => within_nine_tenths(renewed_ms, now_ms, ttl_ms)
                        && within_nine_tenths(asked_ms, monotonic_ms, ttl_ms),
                    None => false,
                },
                Tenure::Unheld | Tenure::Lost => false,
            },
    ))]
    pub(crate) fn answers(&self, now_ms: u64, monotonic_ms: u64, ttl_ms: u64) -> bool {
        match self.state {
            Tenure::Held { renewed_ms, .. } => match self.asked_ms {
                Some(asked_ms) => {
                    let safe_ms = safe_term(ttl_ms);
                    now_ms < renewal_moment(renewed_ms, safe_ms)
                        && monotonic_ms < renewal_moment(asked_ms, safe_ms)
                }
                None => false,
            },
            Tenure::Unheld | Tenure::Lost => false,
        }
    }
}

#[cfg(verus_only)]
verus! {

/// When a lease renewed at `renewed_ms` comes due, every `every_ms`: their sum, or the last moment
/// a `u64` holds.
spec fn when_due(renewed_ms: u64, every_ms: u64) -> int {
    if renewed_ms as int + every_ms as int <= u64::MAX as int {
        renewed_ms as int + every_ms as int
    } else {
        u64::MAX as int
    }
}

/// Nine tenths of a term of `ttl_ms`, rounded down.
spec fn nine_tenths(ttl_ms: u64) -> int {
    ttl_ms as int * 9 / 10
}

/// Less than nine tenths of a term of `ttl_ms` passed at `now_ms` since `since_ms`, both read on
/// one clock, whose last moment ends every term.
spec fn within_nine_tenths(since_ms: u64, now_ms: u64, ttl_ms: u64) -> bool {
    &&& since_ms as int + nine_tenths(ttl_ms) > now_ms as int
    &&& u64::MAX > now_ms
}

/// An inbox within the pool's bounds: no more inputs the bound counts than inputs, no more than
/// `max_inbox` of them, and nothing in it once it is closed.
spec fn within_bounds(door: Door, max_inbox: u32) -> bool {
    &&& door.bounded <= door.held
    &&& door.bounded <= max_inbox as usize
    &&& door.closed ==> door.held == 0
}

/// What became of the inputs one inbox took, a history no pool keeps: `posted` of them taken,
/// `applied` by the session's owner, and `answered` when the session left the table.
pub(crate) ghost struct Ledger {
    posted: int,
    applied: int,
    answered: int,
}

/// Every input the inbox took and that was neither applied nor answered is one it holds.
spec fn accounts(door: Door, ledger: Ledger) -> bool {
    door.held as int == ledger.posted - ledger.applied - ledger.answered
}

/// An input the bound counts posted with the table held, as `Pool::try_post` posts it: admitted, it is counted
/// once and the inbox stays within its bound, and a new session keeps the table within
/// `max_live`; refused, nothing moves. A stopping pool admits nothing.
fn an_admit_keeps_the_bounds(
    stopping: bool, door: Option<Door>, live: usize, max_live: u32, max_inbox: u32,
    ledger: Ghost<Ledger>,
) -> (answer: (Result<Door, Full>, Ghost<Ledger>))
    requires
        live <= max_live as usize,
        door matches Some(before) ==> within_bounds(before, max_inbox) && !before.closed
            && before.held < usize::MAX && accounts(before, ledger@),
        door is None ==> ledger@ == (Ledger { posted: 0, applied: 0, answered: 0 }),
    ensures
        stopping ==> answer.0 is Err,
        answer.0 matches Ok(after) ==> within_bounds(after, max_inbox) && !after.closed
            && accounts(after, answer.1@) && answer.1@.posted == ledger@.posted + 1
            && answer.1@.applied == ledger@.applied && answer.1@.answered == ledger@.answered
            && (door is None ==> live + 1 <= max_live as usize),
        answer.0 is Err ==> answer.1@ == ledger@,
{
    let admitted = admission(stopping, door, live, max_live, max_inbox);
    match admitted {
        Ok(_) => (admitted, Ghost(Ledger {
            posted: ledger@.posted + 1,
            applied: ledger@.applied,
            answered: ledger@.answered,
        })),
        Err(_) => (admitted, ledger),
    }
}

/// An input the pool makes itself put in an inbox the table holds, as `Inbox::tell` puts it:
/// counted once, and the count the bound reads is as it was.
fn an_input_told_is_counted(
    door: &mut Door, max_inbox: Ghost<u32>, ledger: Ghost<Ledger>,
) -> (after: Ghost<Ledger>)
    requires
        within_bounds(*old(door), max_inbox@),
        !old(door).closed,
        old(door).held < usize::MAX,
        accounts(*old(door), ledger@),
    ensures
        within_bounds(*final(door), max_inbox@),
        !final(door).closed,
        accounts(*final(door), after@),
        after@.posted == ledger@.posted + 1,
        after@.applied == ledger@.applied,
        after@.answered == ledger@.answered,
{
    door.tell();
    Ghost(Ledger {
        posted: ledger@.posted + 1,
        applied: ledger@.applied,
        answered: ledger@.answered,
    })
}

/// The owner takes the inbox's oldest input, as `Inbox::take` takes it: it is applied once, and the
/// inbox holds one fewer. That the oldest is one the bound counts or not is the queue's.
fn an_input_taken_is_applied_once(
    door: &mut Door, counted: bool, max_inbox: Ghost<u32>, ledger: Ghost<Ledger>,
) -> (after: Ghost<Ledger>)
    requires
        within_bounds(*old(door), max_inbox@),
        accounts(*old(door), ledger@),
        old(door).held > 0,
        counted ==> old(door).bounded > 0,
        !counted ==> old(door).bounded < old(door).held,
    ensures
        within_bounds(*final(door), max_inbox@),
        accounts(*final(door), after@),
        after@.applied == ledger@.applied + 1,
        after@.posted == ledger@.posted,
        after@.answered == ledger@.answered,
{
    door.took(counted);
    Ghost(Ledger {
        posted: ledger@.posted,
        applied: ledger@.applied + 1,
        answered: ledger@.answered,
    })
}

/// A session that leaves the table by itself, as `Pool::retire_if_idle` and `Pool::evict` take it
/// out: only with nothing in its inbox, so every input it took was applied or answered, and
/// closed, so nothing reaches it after.
fn a_session_leaves_by_itself_only_empty(
    door: &mut Door, max_inbox: Ghost<u32>, ledger: Ghost<Ledger>,
) -> (out: bool)
    requires
        within_bounds(*old(door), max_inbox@),
        accounts(*old(door), ledger@),
    ensures
        within_bounds(*final(door), max_inbox@),
        accounts(*final(door), ledger@),
        out ==> final(door).closed && final(door).held == 0
            && ledger@.posted == ledger@.applied + ledger@.answered,
        !out ==> *final(door) == *old(door) && !old(door).closed,
{
    door.retire()
}

/// A session taken out of the table whatever its inbox holds, as `Pool::abandon` takes it: every
/// input it held is answered, once, and nothing reaches it after.
fn a_session_abandoned_answers_what_it_held(
    door: &mut Door, max_inbox: Ghost<u32>, ledger: Ghost<Ledger>,
) -> (answer: (usize, Ghost<Ledger>))
    requires
        within_bounds(*old(door), max_inbox@),
        accounts(*old(door), ledger@),
    ensures
        within_bounds(*final(door), max_inbox@),
        final(door).closed,
        accounts(*final(door), answer.1@),
        answer.0 == old(door).held,
        answer.1@.answered == ledger@.answered + answer.0,
        answer.1@.posted == answer.1@.applied + answer.1@.answered,
{
    let given = door.close();
    (given, Ghost(Ledger {
        posted: ledger@.posted,
        applied: ledger@.applied,
        answered: ledger@.answered + given,
    }))
}

/// The pool wakes for a renewal at the moment it comes due, as `Pool::next_wake_ms` and
/// `Pool::renew_leases` read the lease: a renewal is due at `now_ms` exactly when the moment the
/// pool wakes at has come, so it is neither missed nor made early; and what it renews is the
/// lease held, by its fence.
fn a_renewal_comes_due_when_the_pool_wakes(
    lease: &KeyLease, now_ms: u64, every_ms: u64,
) -> (answer: (Option<u64>, Option<u64>))
    ensures
        (answer.0 is Some) == (answer.1 matches Some(moment) && now_ms >= moment),
        answer.0 matches Some(fence)
            ==> (lease.state matches Tenure::Held { fence: held, .. } && held == fence),
{
    let due = lease.renewal_due(now_ms, every_ms);
    let at = lease.next_renewal_ms(every_ms);
    (due, at)
}

/// A lease the store granted and then renewed, as `Pool::load` and `Pool::renew_leases` take it: it
/// keeps the fence it was granted, so every write of the session is made under that fence, and it
/// comes due again from the moment it was granted or, once renewed, from the renewal.
fn a_lease_keeps_the_fence_it_was_granted(
    lease: &mut KeyLease, fence: u64, granted_ms: u64, now_ms: u64, every_ms: u64,
) -> (written: Option<u64>)
    ensures
        written == Some(fence),
        final(lease).state matches Tenure::Held { renewed_ms, .. }
            && (renewed_ms == granted_ms || renewed_ms == now_ms),
{
    lease.granted(fence, granted_ms);
    if let Some(due) = lease.renewal_due(now_ms, every_ms) {
        lease.renewed(due, now_ms);
    }
    lease.fence()
}

/// What the store answers of a lease given up while it worked, as `Pool::renew_leases` hands it to a
/// session that was granted another since: neither a renewal nor a refusal moves the lease held,
/// which counts from its grant and is not lost.
fn an_answer_about_an_earlier_lease_moves_nothing(
    lease: &mut KeyLease, asked: u64, fence: u64, granted_ms: u64, now_ms: u64,
) -> (lost: bool)
    requires
        asked != fence,
    ensures
        !lost,
        final(lease).state == (Tenure::Held { fence, renewed_ms: granted_ms }),
{
    lease.granted(fence, granted_ms);
    lease.renewed(asked, now_ms);
    lease.refused(asked)
}

/// A lease lost, as `Pool::renew_leases` and `Pool::checkpoint` mark it: no write is made under
/// it, no renewal comes due or revives it, that of its own fence included, and its run drops the
/// session; a release gives nothing up, since the lease is another's now.
fn a_lost_lease_is_neither_written_nor_renewed(
    lease: &mut KeyLease, fence: u64, now_ms: u64, every_ms: u64,
) -> (after: (Option<u64>, Option<u64>, bool, Option<u64>))
    ensures
        after.0 is None,
        after.1 is None,
        after.2,
        after.3 is None,
        final(lease).state is Unheld,
{
    lease.lose();
    lease.renewed(fence, now_ms);
    let written = lease.fence();
    let due = lease.renewal_due(now_ms, every_ms);
    let lost = lease.is_lost();
    let given = lease.give_up();
    (written, due, lost, given)
}

/// What a process answers from its memory is of a lease no other process can have taken, as
/// `Pool::answers_for` asks before the pool answers without a write. A store lets another owner take
/// a key once the clock that owner gives reads the end of its lease, `ttl_ms` after it was granted or
/// renewed (`takes_over` of the store's `rules/lease.rs`); `theirs_ms` is what that clock reads, no
/// more than a tenth of the term ahead (docs/SCE_SERVER_DEPLOY.md, section 6). And by the monotonic
/// clock, which nobody sets, the term has not run since the store was asked for it.
fn an_answer_from_memory_is_of_a_lease_no_other_can_take(
    lease: &KeyLease, now_ms: u64, monotonic_ms: u64, ttl_ms: u64, theirs_ms: Ghost<int>,
) -> (answered: bool)
    requires
        theirs_ms@ * 10 <= now_ms as int * 10 + ttl_ms as int,
    ensures
        answered ==> (lease.state matches Tenure::Held { renewed_ms, .. }
            && renewed_ms as int + ttl_ms as int > theirs_ms@),
        answered ==> (lease.asked_ms matches Some(asked_ms)
            && asked_ms as int + ttl_ms as int > monotonic_ms as int),
{
    lease.answers(now_ms, monotonic_ms, ttl_ms)
}

/// What a lease is answered by from its grant on, as `Pool::load` and `Pool::renew_leases` take what
/// the store answers: the wall clock's part of the term counts from the moment the store was given,
/// the monotonic one's from before the store was asked, and an answer about a lease given up before,
/// however late it comes, moves neither.
fn a_lease_is_answered_by_from_before_it_was_asked_for(
    lease: &mut KeyLease, earlier: u64, fence: u64, granted_ms: u64, asked_ms: u64, later_ms: u64,
    now_ms: u64, monotonic_ms: u64, ttl_ms: u64,
) -> (answered: bool)
    requires
        earlier != fence,
    ensures
        answered == (within_nine_tenths(granted_ms, now_ms, ttl_ms)
            && within_nine_tenths(asked_ms, monotonic_ms, ttl_ms)),
{
    lease.granted(fence, granted_ms);
    lease.asked_at(fence, asked_ms);
    lease.renewed(earlier, later_ms);
    lease.asked_at(earlier, later_ms);
    lease.answers(now_ms, monotonic_ms, ttl_ms)
}

}

#[cfg(test)]
mod tests {
    use super::{admission, renewal_moment, room, safe_term, Door, Full, KeyLease};

    /// An inbox that took `counted` inputs the bound counts and `told` others, under a bound none
    /// met.
    fn holding(counted: usize, told: usize) -> Door {
        let mut door = Door::open();
        for _ in 0..counted {
            assert!(door.post(u32::MAX));
        }
        for _ in 0..told {
            door.tell();
        }
        door
    }

    #[test]
    fn an_inbox_takes_envelopes_below_its_bound_and_inputs_it_makes_past_it() {
        let mut door = holding(1, 0);
        assert!(door.post(2));
        assert!(!door.post(2), "an inbox took an envelope past max_inbox");
        assert_eq!(door, holding(2, 0), "a refused envelope moved the count");
        door.tell();
        assert_eq!(door, holding(2, 1), "an input the pool makes was refused");
    }

    #[test]
    fn an_inbox_empties_as_its_owner_takes_each_input_once() {
        let mut door = holding(1, 1);
        door.took(false);
        assert!(!door.is_empty());
        door.took(true);
        assert!(door.is_empty());
        assert!(
            door.post(1),
            "a taken envelope still counted against the bound"
        );
    }

    #[test]
    fn a_session_leaves_by_itself_only_with_its_inbox_empty() {
        let mut held = holding(1, 0);
        assert!(!held.retire(), "a session left the table holding an input");
        assert_eq!(held, holding(1, 0));
        held.took(true);
        assert!(held.retire());
        assert!(
            held.retire(),
            "a session out of the table was read as in it"
        );
    }

    #[test]
    fn a_session_abandoned_gives_back_what_it_held() {
        let mut door = holding(2, 1);
        assert_eq!(door.close(), 3);
        assert!(door.is_empty());
        assert!(door.retire(), "a closed inbox was read as open");
    }

    #[test]
    fn an_admit_meets_the_stop_the_live_bound_and_the_inbox_bound_in_that_order() {
        assert_eq!(
            admission(true, Some(Door::open()), 0, 1, 1),
            Err(Full::Stopping)
        );
        assert_eq!(admission(true, None, 1, 1, 1), Err(Full::Stopping));
        assert_eq!(admission(false, None, 1, 1, 1), Err(Full::Live));
        assert_eq!(admission(false, None, 0, 1, 1), Ok(holding(1, 0)));
        assert_eq!(
            admission(false, Some(holding(1, 0)), 1, 1, 1),
            Err(Full::Inbox),
            "a session at max_inbox took one more"
        );
        assert_eq!(
            admission(false, Some(holding(0, 2)), 1, 1, 1),
            Ok(holding(1, 2)),
            "the inputs the pool makes counted against max_inbox"
        );
    }

    #[test]
    fn a_new_session_whose_inbox_takes_nothing_is_not_made() {
        assert_eq!(admission(false, None, 0, 1, 0), Err(Full::Inbox));
    }

    #[test]
    fn the_room_left_is_what_max_live_leaves() {
        assert_eq!(room(1, 3), 2);
        assert_eq!(room(3, 3), 0);
        assert_eq!(room(4, 3), 0, "a table past its bound read as having room");
    }

    #[test]
    fn a_renewal_comes_due_every_period_and_never_early_by_wrapping() {
        assert_eq!(renewal_moment(10, 5), 15);
        assert_eq!(renewal_moment(u64::MAX - 1, 5), u64::MAX);
        let mut lease = KeyLease::unheld();
        assert_eq!(lease.renewal_due(u64::MAX, 5), None);
        assert_eq!(lease.next_renewal_ms(5), None);
        lease.granted(7, 100);
        assert_eq!(lease.next_renewal_ms(50), Some(150));
        assert_eq!(lease.renewal_due(149, 50), None);
        assert_eq!(lease.renewal_due(150, 50), Some(7));
        lease.renewed(7, 150);
        assert_eq!(lease.fence(), Some(7), "a renewal moved the fence");
        assert_eq!(lease.renewal_due(150, 50), None);
        assert_eq!(lease.next_renewal_ms(50), Some(200));
    }

    #[test]
    fn an_answer_about_another_lease_moves_nothing_of_the_one_held() {
        let mut lease = KeyLease::unheld();
        lease.granted(7, 100);
        // Given up and granted again while the store was asked to renew the one of fence 7.
        assert_eq!(lease.give_up(), Some(7));
        assert!(!lease.refused(7), "a lease given up was read as lost");
        assert!(!lease.is_lost());
        lease.granted(9, 120);
        lease.renewed(7, 500);
        assert_eq!(
            lease.next_renewal_ms(50),
            Some(170),
            "a renewal of another lease moved the clock of the one held"
        );
        assert!(
            !lease.refused(7),
            "a refusal of another lease lost the one held"
        );
        assert_eq!(lease.fence(), Some(9));
        assert!(lease.refused(9));
        assert!(lease.is_lost());
        assert!(!lease.refused(9), "a lease lost is lost once");
    }

    #[test]
    fn a_lost_lease_is_neither_written_nor_renewed_nor_given_up() {
        let mut lease = KeyLease::unheld();
        lease.granted(7, 100);
        lease.lose();
        assert!(lease.is_lost());
        lease.renewed(7, 500);
        assert!(lease.is_lost(), "a renewal revived a lost lease");
        assert_eq!(lease.fence(), None);
        assert_eq!(lease.renewal_due(u64::MAX, 1), None);
        assert_eq!(
            lease.give_up(),
            None,
            "a release gave up a lease another holds"
        );
        assert!(!lease.is_lost());
    }

    /// Nine tenths of a term, never more: red if rounding gives a holder a moment more than the
    /// store's clocks are held together by.
    #[test]
    fn a_holder_answers_by_nine_tenths_of_its_lease() {
        assert_eq!(safe_term(10_000), 9_000);
        assert_eq!(safe_term(15), 13);
        assert_eq!([safe_term(0), safe_term(1), safe_term(9)], [0, 0, 8]);
        assert_eq!(safe_term(u64::MAX), u64::MAX - u64::MAX / 10 - 1);
    }

    /// A lease answers while both clocks say it is held (docs/adr/0238, step 8, item 18). Red if
    /// one of the two is not asked: the wall clock set back would lengthen the term, and one that
    /// was set forward, by which another process takes the key, would not end it.
    #[test]
    fn a_lease_answers_while_both_clocks_say_it_is_held() {
        let mut lease = KeyLease::unheld();
        lease.asked_at(7, 5);
        assert!(!lease.answers(100, 5, 100), "no lease is held");
        lease.granted(7, 1_000);
        assert!(
            !lease.answers(1_000, 5, 100),
            "nobody said when it was asked for"
        );
        lease.asked_at(6, 5);
        assert!(!lease.answers(1_000, 5, 100), "another lease was asked for");
        lease.asked_at(7, 5);
        assert!(lease.answers(1_000, 5, 100));
        assert!(lease.answers(1_089, 94, 100));
        assert!(
            !lease.answers(1_090, 94, 100),
            "a clock a tenth of the term ahead reads the end, and takes the key"
        );
        assert!(!lease.answers(1_089, 95, 100), "the term has run");
        assert!(
            !lease.answers(500, 95, 100),
            "a clock set back lengthened it"
        );
        lease.renewed(7, 1_050);
        assert!(
            !lease.answers(1_090, 95, 100),
            "renewed, and not yet counted"
        );
        lease.asked_at(7, 55);
        assert!(lease.answers(1_139, 144, 100));
        lease.lose();
        assert!(!lease.answers(1_051, 56, 100), "it is another's");
    }

    #[test]
    fn a_lease_held_is_given_up_once_and_a_dropped_one_is_forgotten() {
        let mut lease = KeyLease::unheld();
        lease.granted(9, 0);
        assert_eq!(lease.give_up(), Some(9));
        assert_eq!(lease.give_up(), None);
        lease.granted(10, 0);
        lease.forget();
        assert_eq!(lease.fence(), None);
        assert_eq!(lease.give_up(), None);
    }
}
