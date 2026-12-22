// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The checked caller of an operation that pulls (docs/adr/0243, D2) lends its
//! body an empty page and holds what the body wrote there to the record it
//! answered: a page that holds a change unless the outcome is `pulled`, a page
//! of another count than `changes`, and a `next` that holds a cursor unless the
//! outcome is `pulled` are each a breach of the contract, named by its clause;
//! a page of `pulled` is handed back in the source's order.
//!
//! The unit of the seam under `src/integration/pulling_seam/` is generated from
//! `backends/rust/seam-conformance/documents/tracker.scxml` by the crate's
//! build script (tree `rust-integration`), beside the units of its records and
//! of the library's `pulled` it answers. The body here answers what each case
//! scripts.

use sce_portable_bytes::{Inline, SceBytes, SceString};
use sce_rust_tests::integration::pulling_seam::item_changed::ItemChangedPayload;
use sce_rust_tests::integration::pulling_seam::item_removed::ItemRemovedPayload;
use sce_rust_tests::integration::pulling_seam::pull_outcome::PullOutcome;
use sce_rust_tests::integration::pulling_seam::pulled::PulledPayload;
use sce_rust_tests::integration::pulling_seam::tracker::{
    Tracker, TrackerBytesJournalCursor, TrackerCaller, TrackerCalls, TrackerChangesChange,
    TrackerChangesEntry, TrackerChangesPage, TrackerFault, TrackerWorld,
};

/// The identity of the call the caller is handed.
const IDENTITY: &[u8] = b"tracker-root/pull/1";

/// The other system, which the body reads nothing of here: it only makes the
/// handle of a call.
struct Source;

impl TrackerWorld for Source {
    type Call = Vec<u8>;

    fn call(&mut self, identity: &[u8]) -> Self::Call {
        identity.to_vec()
    }
}

/// A body that writes the entries it is scripted with into the page it is
/// lent and answers the record it is scripted with, and records each cursor
/// and each call it was handed.
struct Scripted {
    entries: Vec<TrackerChangesEntry>,
    answer: PulledPayload<Inline>,
    handed: Vec<(Vec<u8>, Vec<u8>)>,
}

impl Tracker<Source> for Scripted {
    fn changes(
        &mut self,
        _world: &mut Source,
        call: Vec<u8>,
        page: &mut TrackerChangesPage,
        cursor: &TrackerBytesJournalCursor,
        _most: u16,
    ) -> PulledPayload<Inline> {
        self.handed.push((call, cursor.as_slice().to_vec()));
        assert!(page.as_slice().is_empty(), "the page is lent empty");
        for entry in self.entries.drain(..) {
            page.push(entry).expect("the script holds a page's worth");
        }
        self.answer.clone()
    }
}

/// The change of the item `origin` to the title `title`, made at `at`.
fn changed(origin: &str, title: &str, at: i64) -> TrackerChangesEntry {
    TrackerChangesEntry {
        origin: SceString::from_text(origin).expect("an origin within its bound"),
        version: SceBytes::new(),
        change: TrackerChangesChange::Changed(ItemChangedPayload {
            title: SceString::from_text(title).expect("a title within its bound"),
            at,
        }),
    }
}

/// The removal of the item `origin` at `at`, of the source's version
/// `version`.
fn removed(origin: &str, version: &[u8], at: i64) -> TrackerChangesEntry {
    TrackerChangesEntry {
        origin: SceString::from_text(origin).expect("an origin within its bound"),
        version: SceBytes::from_slice(version).expect("a version within its bound"),
        change: TrackerChangesChange::Removed(ItemRemovedPayload { at }),
    }
}

/// The record a call answers: `outcome`, the cursor `next` and the count
/// `changes`.
fn answer(outcome: PullOutcome, next: &[u8], changes: u16) -> PulledPayload<Inline> {
    PulledPayload {
        outcome,
        next: SceBytes::from_slice(next).expect("a cursor within its bound"),
        more: false,
        changes,
    }
}

/// What one call of `changes` leaves: what the caller answers, what the page
/// holds after it, and each call's handle and cursor the body was handed.
type Pulled = (
    Result<PulledPayload<Inline>, TrackerFault>,
    Vec<TrackerChangesEntry>,
    Vec<(Vec<u8>, Vec<u8>)>,
);

/// One call of `changes` after the cursor `cursor`, the body scripted with
/// `entries` and `answered`.
fn pull(
    cursor: &[u8],
    entries: Vec<TrackerChangesEntry>,
    answered: PulledPayload<Inline>,
) -> Pulled {
    let body = Scripted {
        entries,
        answer: answered,
        handed: Vec::new(),
    };
    let mut caller = TrackerCaller::new(body, Source, || 0u64);
    let mut page = TrackerChangesPage::new();
    let cursor = TrackerBytesJournalCursor::from_slice(cursor).expect("a cursor within its bound");
    let answered = caller.changes(IDENTITY, &mut page, &cursor, 8);
    let (body, _, _) = caller.into_parts();
    (answered, page.as_slice().to_vec(), body.handed)
}

/// The breach of the clause `clause` of `changes`.
fn breach(clause: &'static str) -> TrackerFault {
    TrackerFault::Contract {
        operation: "changes",
        clause,
    }
}

/// A page of `pulled` is handed back as the body wrote it, in its order, with
/// the record the body answered; the body was handed the call's handle and
/// the cursor. Red if the checked caller lends no page, or if it refuses a
/// page whose count is its `changes`.
#[test]
fn a_page_of_pulled_is_handed_back_in_the_sources_order() {
    let entries = vec![
        changed("item-7", "Draft", 1_700_000_000_000),
        removed("item-3", b"v9", 1_700_000_000_500),
    ];
    let (answered, page, handed) = pull(
        b"c1",
        entries.clone(),
        answer(PullOutcome::Pulled, b"c2", 2),
    );
    assert_eq!(answered, Ok(answer(PullOutcome::Pulled, b"c2", 2)));
    assert_eq!(page, entries);
    assert_eq!(handed, vec![(IDENTITY.to_vec(), b"c1".to_vec())]);
}

/// A call that is not `pulled` answers an empty page and an empty `next`,
/// and a source that no longer serves the cursor is one: the caller hands it
/// back. Red if the caller refuses every outcome but `pulled`.
#[test]
fn an_empty_page_of_an_expired_cursor_is_handed_back() {
    let (answered, page, _) = pull(
        b"c1",
        Vec::new(),
        answer(PullOutcome::CursorExpired, b"", 0),
    );
    assert_eq!(answered, Ok(answer(PullOutcome::CursorExpired, b"", 0)));
    assert!(page.is_empty());
}

/// Each rule the caller holds a page to is a breach of the contract, named by
/// its clause: a change in the page of a refused call, a count that is not
/// the page's, and a cursor after a call that did not pull. Red if the
/// caller's check of that rule is gone, or names another clause.
#[test]
fn a_page_its_outcome_does_not_admit_is_a_breach_of_the_contract() {
    let (answered, _, _) = pull(
        b"c1",
        vec![changed("item-7", "Draft", 1)],
        answer(PullOutcome::Refused, b"", 1),
    );
    assert_eq!(
        answered,
        Err(breach(
            "ensures the page is empty unless the outcome is pulled"
        ))
    );

    let (answered, _, _) = pull(
        b"c1",
        vec![changed("item-7", "Draft", 1)],
        answer(PullOutcome::Pulled, b"c2", 2),
    );
    assert_eq!(
        answered,
        Err(breach("ensures the page holds result.changes changes"))
    );

    let (answered, _, _) = pull(
        b"c1",
        Vec::new(),
        answer(PullOutcome::Unavailable, b"c9", 0),
    );
    assert_eq!(
        answered,
        Err(breach(
            "ensures result.next is empty unless the outcome is pulled"
        ))
    );
}

/// The operation's precondition is checked before the body runs, as every
/// waiting call's is. Red if the caller of a pull skips its admission.
#[test]
fn a_pull_of_no_changes_at_most_is_refused_before_its_body_runs() {
    let body = Scripted {
        entries: Vec::new(),
        answer: answer(PullOutcome::Pulled, b"", 0),
        handed: Vec::new(),
    };
    let mut caller = TrackerCaller::new(body, Source, || 0u64);
    let mut page = TrackerChangesPage::new();
    let cursor = TrackerBytesJournalCursor::new();
    let answered = caller.changes(IDENTITY, &mut page, &cursor, 0);
    assert_eq!(answered, Err(breach("requires most > 0")));
    let (body, _, _) = caller.into_parts();
    assert!(body.handed.is_empty(), "the body never ran");
}
