// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The decisions of the contract, written once.
//!
//! Every store reads what a call needs (the lease held on a key, the session's version) inside its
//! transaction, asks these functions whether the call may go on, and writes only if they say so.
//! What differs between stores is where the records live and how a transaction is made; whether a
//! write is fenced out, a lease is held or a renewal comes too late is decided here, so that no
//! two stores can answer the same history differently.
//!
//! What they decide of a key's lease and of a write under it is the module `lease`'s, over the
//! numbers alone, proved by Verus to refine the store's actions of `EventJournal`
//! (docs/adr/0115, D13). What they decide of the journal's positions, the one a new entry is
//! given, the horizon and what a read answers, is the module `position`'s, over the numbers alone
//! too. Here each is read off what a store holds and answered as the contract's refusals.

mod lease;
mod position;

use std::ops::RangeInclusive;

use crate::journal::NoPositionLeft;
use crate::{moment, Conflict, Failure, Held, Lost};
use lease::{Commit, Grant, Renewal};

pub(crate) use position::{horizon, settled};

/// The lease a store holds on a key: whose it is, its fence, and when it runs out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Holding {
    pub(crate) owner: String,
    pub(crate) fence: u64,
    pub(crate) expires_ms: u64,
}

/// Whether a put or a delete made under `fence` from version `expected_version` may write, over a
/// key whose lease is `holding` and whose session is at `current_version` (`0` for none). The
/// fence first: a writer that was fenced out is told so, whatever version it read.
pub(crate) fn admit_write(
    holding: Option<&Holding>,
    fence: u64,
    current_version: u64,
    expected_version: u64,
) -> Result<(), Conflict> {
    let current = holding.map(|held| held.fence);
    match lease::commit(current, fence, current_version, expected_version) {
        Commit::Made => Ok(()),
        Commit::Fenced => Err(Conflict::Fence {
            presented: fence,
            current,
        }),
        Commit::Stale => Err(Conflict::Version {
            expected: expected_version,
            current: current_version,
        }),
    }
}

/// Whether `owner` may be granted a lease at `now_ms` over a key whose lease is `holding`: unless
/// another owner holds one that has not run out.
pub(crate) fn admit_acquire(
    holding: Option<&Holding>,
    owner: &str,
    now_ms: u64,
) -> Result<(), Held> {
    match holding {
        Some(held) if !lease::takes_over(held.expires_ms, held.owner == owner, now_ms) => {
            Err(Held {
                owner: held.owner.clone(),
                expires_ms: held.expires_ms,
            })
        }
        _ => Ok(()),
    }
}

/// Whether the lease of fence `fence` is the one `holding` records, which a release needs.
pub(crate) fn admit_release(holding: Option<&Holding>, fence: u64) -> Result<(), Lost> {
    let current = holding.map(|held| held.fence);
    if lease::is_held(current, fence) {
        Ok(())
    } else {
        Err(Lost::Superseded { current })
    }
}

/// Whether a request may be kept for a session held under the lease of fence `fence`, over a key
/// whose lease is `holding` (ADR 0150, the amendment of 2026-12-27): only while it is the one held,
/// as a write of the session may be made only under it.
pub(crate) fn admits_keep(holding: Option<&Holding>, fence: u64) -> bool {
    lease::is_held(holding.map(|held| held.fence), fence)
}

/// Whether the lease of fence `fence` may be renewed at `now_ms`: it is the one held, and it has
/// not run out.
pub(crate) fn admit_renew(holding: Option<&Holding>, fence: u64, now_ms: u64) -> Result<(), Lost> {
    let held = holding.map(|held| Grant {
        fence: held.fence,
        expires_ms: held.expires_ms,
    });
    match lease::renewal(held, fence, now_ms) {
        Renewal::Renewed => Ok(()),
        Renewal::Superseded => Err(Lost::Superseded {
            current: holding.map(|held| held.fence),
        }),
        Renewal::Expired(expires_ms) => Err(Lost::Expired { expires_ms }),
    }
}

/// When a lease granted or renewed at `now_ms` for `ttl_ms` runs out, as a store keeps it.
pub(crate) fn expiry(now_ms: u64, ttl_ms: u64) -> u64 {
    moment(now_ms.saturating_add(ttl_ms))
}

/// The earliest due an expiry gives the session it wrote a note for: the Unix epoch, which every
/// moment a host reads its clock at is past, so the session is loaded at the first look at what
/// came due and told of the note.
pub(crate) const DUE_AT_ONCE: u64 = 0;

/// Whether an acknowledgement counted in `incarnation` deletes from an outbox that numbers in
/// `held` (`None` when the store holds no outbox for the client): only in the outbox's own.
pub(crate) fn acknowledges(held: Option<&str>, incarnation: &str) -> bool {
    held == Some(incarnation)
}

/// The position a store gives the next entry of its journal, whose last position given is
/// `issued`: refused when that is the last position there is, since none is given twice.
pub(crate) fn next_position(issued: u64) -> Result<u64, Failure> {
    position::next_position(issued).ok_or_else(|| Failure::new(NoPositionLeft))
}

/// The positions a read past `after` answers over a journal whose horizon is `horizon`, as the
/// range a store reads its entries over; `None` when there is none to read.
pub(crate) fn readable(after: u64, horizon: u64) -> Option<RangeInclusive<u64>> {
    position::readable(after, horizon).map(|span| span.first..=span.last)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(owner: &str, fence: u64, expires_ms: u64) -> Holding {
        Holding {
            owner: owner.to_string(),
            fence,
            expires_ms,
        }
    }

    #[test]
    fn a_write_is_fenced_before_its_version_is_compared() {
        let lease = held("a", 7, 100);
        assert_eq!(admit_write(Some(&lease), 7, 3, 3), Ok(()));
        assert_eq!(
            admit_write(Some(&lease), 6, 3, 2),
            Err(Conflict::Fence {
                presented: 6,
                current: Some(7)
            })
        );
        assert_eq!(
            admit_write(None, 7, 0, 0),
            Err(Conflict::Fence {
                presented: 7,
                current: None
            })
        );
        assert_eq!(
            admit_write(Some(&lease), 7, 3, 2),
            Err(Conflict::Version {
                expected: 2,
                current: 3
            })
        );
    }

    #[test]
    fn a_lease_is_held_against_others_until_the_moment_it_runs_out() {
        let lease = held("a", 7, 100);
        assert_eq!(
            admit_acquire(Some(&lease), "b", 99),
            Err(Held {
                owner: "a".to_string(),
                expires_ms: 100
            })
        );
        assert_eq!(admit_acquire(Some(&lease), "b", 100), Ok(()));
        assert_eq!(admit_acquire(Some(&lease), "a", 50), Ok(()));
        assert_eq!(admit_acquire(None, "b", 0), Ok(()));
    }

    #[test]
    fn a_renewal_needs_the_held_lease_before_it_runs_out() {
        let lease = held("a", 7, 100);
        assert_eq!(admit_renew(Some(&lease), 7, 99), Ok(()));
        assert_eq!(
            admit_renew(Some(&lease), 7, 100),
            Err(Lost::Expired { expires_ms: 100 })
        );
        assert_eq!(
            admit_renew(Some(&lease), 6, 50),
            Err(Lost::Superseded { current: Some(7) })
        );
        assert_eq!(
            admit_renew(None, 7, 50),
            Err(Lost::Superseded { current: None })
        );
        assert_eq!(admit_release(Some(&lease), 7), Ok(()));
        assert_eq!(
            admit_release(Some(&lease), 8),
            Err(Lost::Superseded { current: Some(7) })
        );
    }

    #[test]
    fn an_acknowledgement_deletes_only_in_the_outboxs_own_incarnation() {
        assert!(acknowledges(Some("a1"), "a1"));
        assert!(!acknowledges(Some("a1"), "b2"));
        assert!(!acknowledges(None, "a1"));
    }

    #[test]
    fn a_position_is_the_one_after_the_last_and_none_is_given_past_the_largest() {
        assert_eq!(next_position(0).ok(), Some(1));
        assert_eq!(next_position(41).ok(), Some(42));
        assert_eq!(next_position(u64::MAX - 1).ok(), Some(u64::MAX));
        let refused = next_position(u64::MAX).expect_err("no position is left");
        assert!(refused.to_string().contains("last position"), "{refused}");
    }

    #[test]
    fn a_read_answers_past_its_cursor_up_to_the_horizon_and_nothing_from_it() {
        assert_eq!(readable(3, 7), Some(4..=7));
        assert_eq!(readable(6, 7), Some(7..=7));
        assert_eq!(readable(0, 7), Some(1..=7));
        assert_eq!(readable(7, 7), None);
        assert_eq!(readable(8, 7), None);
        assert_eq!(readable(u64::MAX, 7), None);
        assert_eq!(readable(0, 0), None);
        assert_eq!(readable(u64::MAX - 1, u64::MAX), Some(u64::MAX..=u64::MAX));
    }

    #[test]
    fn the_horizon_is_the_last_position_given_and_an_answer_is_given_at_or_below_it() {
        assert_eq!(horizon(0), 0);
        assert_eq!(horizon(9), 9);
        assert!(settled(9, 9));
        assert!(settled(0, 0));
        assert!(!settled(10, 9));
        assert!(!settled(u64::MAX, 0));
    }

    #[test]
    fn an_expiry_past_the_latest_moment_is_kept_as_it() {
        assert_eq!(expiry(10, 5), 15);
        assert_eq!(expiry(u64::MAX - 1, 5), crate::LATEST_MOMENT);
        assert_eq!(expiry(crate::LATEST_MOMENT, 1), crate::LATEST_MOMENT);
    }
}
