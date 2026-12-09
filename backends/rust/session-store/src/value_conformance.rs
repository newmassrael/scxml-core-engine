// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What every implementation of [`ValueStore`] is held to (ADR 0152, D2 and D3; module
//! [`values`](crate::values)).
//!
//! The contract is the documentation of [`ValueStore`] and of [`Write::values`]; these functions
//! are that documentation as histories with the answers a store must give. The two stores of this
//! crate run them (`tests/every_value_store_keeps_one_contract.rs`), and a store written elsewhere
//! runs the same functions from its own `#[test]`s, as with [`crate::conformance`].
//!
//! * [`a_value_is_kept_with_its_session_one_changelog_per_value_and_viewer`]: a write starts a
//!   changelog with its whole value, read from its first key, and each value and each viewer of a
//!   session, and each session, keeps its own.
//! * [`a_write_refused_for_its_fence_or_its_version_changes_no_row_of_a_value`]: a write the store
//!   refuses, alone or in a batch, leaves every changelog as it was.
//! * [`one_write_keeps_the_state_and_the_changelog_or_neither`]: a write whose values are refused,
//!   or that fails at any point the harness can make its store fail at, leaves neither its state
//!   nor a row, for every handle opened after; a removal drops every changelog of its session.
//! * [`what_is_owed_after_a_version_is_exactly_the_rows_and_markers_above_it`]: the rows and the
//!   markers above a version, no more and no fewer, and nothing for bytes that did not change.
//! * [`a_marker_is_dropped_past_its_time_and_past_the_count_and_the_floor_follows`]: markers that
//!   lapsed and the oldest past the count are dropped, the floor rises to the newest dropped, and
//!   the count's drops before their time are counted.
//! * [`a_version_below_the_floor_is_answered_as_a_reset`]: a cursor below the floor, of another
//!   generation or past the session's version is answered by a reset from the first key, read in
//!   pages a cursor the store still knows continues.
//! * [`a_session_is_owed_at_one_version_and_a_last_page_is_caught_up`]: the changelogs of a
//!   session read together are read at one version, and a reset's last page comes with what
//!   changed since its first.
//! * [`a_changelog_started_again_has_a_new_generation_and_ends_what_it_held`]: a start in place of
//!   a changelog and a drop end what it held, and a change of no changelog is refused.
//! * [`a_row_holds_a_grant_of_each_blob_it_names`] (ADR 0153, D3 and D4): a row's grants are
//!   given and ended by the writes that keep, change and remove it, and by its changelog's end.
//! * [`a_restart_keeps_every_version`]: what a store answers of every version, a handle opened
//!   after answers the same.
//!
//! Each function needs a harness whose store holds nothing when it starts. The clock is the one the
//! functions give; nothing here waits on time. A failed expectation panics, as a test's does.
//!
//! [`Write::values`]: crate::Write::values

use crate::batch::{Batched, Committed};
use crate::journal_conformance::Fault;
use crate::outbox::Write;
use crate::values::{
    Address, CaughtUp, Changelog, Cursor, Edit, Generation, Markers, Owed, Owing, Published,
    Removed, Row, ValueRow, ValueStore, ValueWrite,
};
use crate::{Conflict, Lease, SessionStore, Stored, WriteError, LATEST_MOMENT};

/// What gives the functions of this module their store.
pub trait ValueHarness {
    type Store: ValueStore;

    /// Another handle on the one store this harness holds: it sees everything every other handle
    /// wrote. For a store in a database, a connection of its own, as a process started again would
    /// have.
    fn handle(&self) -> Self::Store;

    /// The points inside a write at which this harness can make its store fail, as a medium that
    /// fails there would: for a store in a database, one for each row a write of values writes.
    /// None, as it stands, beside the refusals every store is put through.
    fn faults(&self) -> Vec<Fault<'_>> {
        Vec::new()
    }
}

/// The value the functions publish, the same to every subscriber.
const ROOM: Published<'static> = Published {
    value: "room",
    viewer: "",
};
/// The generations the functions start changelogs in.
const FIRST: Generation = [1; 16];
const SECOND: Generation = [2; 16];
/// Bounds that drop no marker in any history of these functions.
const KEPT: Markers = Markers {
    tombstones: 1_000,
    retention_ms: LATEST_MOMENT,
};
/// The addresses of three blobs.
const A: Address = [0xa; 32];
const B: Address = [0xb; 32];
const C: Address = [0xc; 32];
/// More rows than a page of these functions holds, unless one asks for fewer.
const PAGE: usize = 64;

/// A lease on `key`, granted to the functions' process.
fn lease(store: &impl SessionStore, key: &str) -> Lease {
    store
        .acquire(key, "a", LATEST_MOMENT, 0)
        .expect("a lease on the key")
}

/// A row of `key` holding `bytes`, naming no blob.
fn row<'a>(key: &'a [u8], bytes: &'a [u8]) -> Row<'a> {
    Row {
        key,
        bytes,
        blobs: &[],
    }
}

/// The start of the changelog `of` in `generation` with `rows`.
fn start<'a>(of: Published<'a>, generation: &'a Generation, rows: &'a [Row<'a>]) -> ValueWrite<'a> {
    ValueWrite {
        of,
        edit: Edit::Start { generation, rows },
    }
}

/// A change of the changelog `of`: `rows` kept, `removed` removed, its markers held to `markers`.
fn change<'a>(
    of: Published<'a>,
    rows: &'a [Row<'a>],
    removed: &'a [&'a [u8]],
    markers: Markers,
) -> ValueWrite<'a> {
    ValueWrite {
        of,
        edit: Edit::Change {
            rows,
            removed,
            markers,
        },
    }
}

/// Keep `state` as the session `key` names, from `version` under `fence` at `now_ms`, with
/// `values`; its new version.
fn keep(
    store: &impl SessionStore,
    key: &str,
    state: &[u8],
    version: u64,
    fence: u64,
    values: &[ValueWrite<'_>],
    now_ms: u64,
) -> u64 {
    store
        .write(
            key,
            &Write {
                values,
                now_ms,
                ..Write::put(state, None, version, fence)
            },
        )
        .expect("a write the store keeps")
        .version
}

/// A row as a read answers it, naming no blob.
fn kept(key: &[u8], version: u64, bytes: &[u8]) -> ValueRow {
    ValueRow {
        key: key.to_vec(),
        version,
        bytes: bytes.to_vec(),
        blobs: Vec::new(),
    }
}

/// A marker as a read answers it.
fn marker(key: &[u8], version: u64) -> Removed {
    Removed {
        key: key.to_vec(),
        version,
    }
}

/// What the changelog `of` of `key` owes `cursor`, a page of at most `limit` rows.
fn owed_of(
    store: &impl ValueStore,
    key: &str,
    of: Published<'_>,
    cursor: Cursor<'_>,
    limit: usize,
) -> Option<Owed> {
    store.owed(key, of, cursor, limit).expect("a read")
}

/// What the value `ROOM` of `key` owes a client that holds it whole at `version` of `FIRST`.
fn since(store: &impl ValueStore, key: &str, version: u64) -> Option<Owed> {
    owed_of(
        store,
        key,
        ROOM,
        Cursor::Whole {
            generation: &FIRST,
            version,
        },
        PAGE,
    )
}

/// The changes `from` a version up to `version`, of `FIRST`.
fn changes(version: u64, from: u64, rows: Vec<ValueRow>, removed: Vec<Removed>) -> Option<Owed> {
    Some(Owed::Changes {
        generation: FIRST,
        version,
        from,
        rows,
        removed,
    })
}

/// A reset's first page of `generation`, read at `version`, holding `rows`, the last.
fn reset(generation: Generation, version: u64, rows: Vec<ValueRow>) -> Option<Owed> {
    Some(Owed::Page {
        generation,
        version,
        first: version,
        after: None,
        rows,
        last: true,
    })
}

/// The changelog `of` of `key`.
fn changelog(store: &impl ValueStore, key: &str, of: Published<'_>) -> Option<Changelog> {
    store.changelog(key, of).expect("a read")
}

/// How many rows hold a grant of `address`.
fn grants(store: &impl ValueStore, address: &Address) -> u64 {
    store.held(address).expect("a read")
}

/// What a handle sees of the session `key` and its value `of`: the state, the changelog's head, the
/// whole value, and the grants of the three blobs.
type Seen = (Option<Stored>, Option<Changelog>, Option<Owed>, [u64; 3]);

fn seen(store: &impl ValueStore, key: &str, of: Published<'_>) -> Seen {
    (
        store.get(key).expect("a read"),
        changelog(store, key, of),
        owed_of(store, key, of, Cursor::Nothing, PAGE),
        [grants(store, &A), grants(store, &B), grants(store, &C)],
    )
}

/// A write starts a changelog with its whole value, each row at the write's version, which is its
/// floor; its value is read from the first key, in key order. Each value and each viewer of a
/// session keeps a changelog of its own, and an equal value of another session is another's.
pub fn a_value_is_kept_with_its_session_one_changelog_per_value_and_viewer(
    harness: &impl ValueHarness,
) {
    let store = harness.handle();
    let held = lease(&store, "k");
    let alice = Published {
        value: "room",
        viewer: "alice",
    };
    let bob = Published {
        value: "room",
        viewer: "bob",
    };
    let rows = [row(b"b", b"two"), row(b"a", b"one")];
    let alices = [row(b"a", b"of alice")];
    let bobs = [row(b"z", b"of bob")];
    let version = keep(
        &store,
        "k",
        b"s",
        0,
        held.fence,
        &[
            start(ROOM, &FIRST, &rows),
            start(alice, &SECOND, &alices),
            start(bob, &FIRST, &bobs),
        ],
        1_000,
    );
    assert_eq!(
        changelog(&store, "k", ROOM),
        Some(Changelog {
            generation: FIRST,
            floor: version,
            changed: version,
            markers: 0,
            dropped_early: 0,
        })
    );
    assert_eq!(
        owed_of(&store, "k", ROOM, Cursor::Nothing, PAGE),
        reset(
            FIRST,
            version,
            vec![kept(b"a", version, b"one"), kept(b"b", version, b"two")]
        ),
        "a value is read from its first key, in key order"
    );
    assert_eq!(
        owed_of(&store, "k", alice, Cursor::Nothing, PAGE),
        reset(SECOND, version, vec![kept(b"a", version, b"of alice")])
    );
    assert_eq!(
        owed_of(&store, "k", bob, Cursor::Nothing, PAGE),
        reset(FIRST, version, vec![kept(b"z", version, b"of bob")])
    );
    assert_eq!(
        changelog(
            &store,
            "k",
            Published {
                value: "other",
                viewer: ""
            }
        ),
        None
    );
    assert_eq!(owed_of(&store, "other", ROOM, Cursor::Nothing, PAGE), None);

    // Another session's equal value is its own.
    let other = lease(&store, "other");
    let others = [row(b"a", b"of the other")];
    let at = keep(
        &store,
        "other",
        b"s",
        0,
        other.fence,
        &[start(ROOM, &SECOND, &others)],
        2_000,
    );
    assert_eq!(
        owed_of(&store, "other", ROOM, Cursor::Nothing, PAGE),
        reset(SECOND, at, vec![kept(b"a", at, b"of the other")])
    );
    assert_eq!(
        owed_of(&store, "k", ROOM, Cursor::Nothing, PAGE),
        reset(
            FIRST,
            version,
            vec![kept(b"a", version, b"one"), kept(b"b", version, b"two")]
        ),
        "a write of another session changed a value of this one"
    );
}

/// A write the store refuses for its version or its fence, alone or as an item of a batch, leaves
/// every row and marker of every value as it was; the same change under the current fence and
/// version is kept.
pub fn a_write_refused_for_its_fence_or_its_version_changes_no_row_of_a_value(
    harness: &impl ValueHarness,
) {
    let store = harness.handle();
    let held = lease(&store, "k");
    let rows = [row(b"a", b"one"), row(b"b", b"two")];
    let first = keep(
        &store,
        "k",
        b"one",
        0,
        held.fence,
        &[start(ROOM, &FIRST, &rows)],
        1_000,
    );
    let before = seen(&store, "k", ROOM);
    let changed = [row(b"a", b"changed")];
    let gone: [&[u8]; 1] = [b"b"];
    let values = [change(ROOM, &changed, &gone, KEPT)];
    let stale = Write {
        values: &values,
        now_ms: 2_000,
        ..Write::put(b"stale", None, 0, held.fence)
    };
    assert!(
        matches!(
            store.write("k", &stale),
            Err(WriteError::Conflict(Conflict::Version { .. }))
        ),
        "a write from a version another write came after"
    );
    assert_eq!(
        seen(&store, "k", ROOM),
        before,
        "a stale write changed a value"
    );

    // The holder asks again, as a process that started again does: the first grant is fenced out.
    let taken = lease(&store, "k");
    let fenced = Write {
        values: &values,
        now_ms: 2_000,
        ..Write::put(b"fenced", None, first, held.fence)
    };
    assert!(
        matches!(
            store.write("k", &fenced),
            Err(WriteError::Conflict(Conflict::Fence { .. }))
        ),
        "a write under a fence another grant replaced"
    );
    assert_eq!(
        seen(&store, "k", ROOM),
        before,
        "a fenced write changed a value"
    );

    // In a batch, the refused item leaves nothing and the one beside it is kept.
    let other = lease(&store, "other");
    let others = [row(b"x", b"of the other")];
    let started = [start(ROOM, &SECOND, &others)];
    let decided = store
        .write_many(&[
            Batched::Write {
                key: "k",
                write: stale,
            },
            Batched::Write {
                key: "other",
                write: Write {
                    values: &started,
                    now_ms: 2_000,
                    ..Write::put(b"other", None, 0, other.fence)
                },
            },
        ])
        .expect("a batch the store could make");
    assert!(
        matches!(decided[0], Err(WriteError::Conflict(_))),
        "an item under a fence another grant replaced, from a stale version"
    );
    let at = match &decided[1] {
        Ok(Committed::Written(written)) => written.version,
        other => panic!("an item that should have been kept gave {other:?}"),
    };
    assert_eq!(
        seen(&store, "k", ROOM),
        before,
        "a refused item changed a value"
    );
    assert_eq!(
        owed_of(&store, "other", ROOM, Cursor::Nothing, PAGE),
        reset(SECOND, at, vec![kept(b"x", at, b"of the other")])
    );

    let second = keep(&store, "k", b"two", first, taken.fence, &values, 3_000);
    assert_eq!(
        since(&store, "k", first),
        changes(
            second,
            first,
            vec![kept(b"a", second, b"changed")],
            vec![marker(b"b", second)]
        ),
        "the change under the current fence and version"
    );
}

/// A write whose values the store refuses (a change of a changelog never started, or a removal
/// that gives values) fails whole, and leaves neither its state nor a row of a value; so does a
/// write that fails at any point the harness can make its store fail at, for the handle it was made
/// on and for one opened after, and the same write made again once nothing fails is kept whole. A
/// removal of the session drops every changelog of it.
pub fn one_write_keeps_the_state_and_the_changelog_or_neither(harness: &impl ValueHarness) {
    let store = harness.handle();
    let held = lease(&store, "k");
    let other = Published {
        value: "other",
        viewer: "",
    };
    let blobs = [A];
    let rows = [
        Row {
            key: b"r",
            bytes: b"first",
            blobs: &blobs,
        },
        row(b"s", b"kept"),
    ];
    let mut version = keep(
        &store,
        "k",
        b"first",
        0,
        held.fence,
        &[start(ROOM, &FIRST, &rows)],
        1_000,
    );
    let before = seen(&store, "k", ROOM);

    let changed = [row(b"s", b"changed")];
    let unstarted = [change(other, &changed, &[], KEPT)];
    assert!(
        matches!(
            store.write(
                "k",
                &Write {
                    values: &unstarted,
                    ..Write::put(b"second", None, version, held.fence)
                }
            ),
            Err(WriteError::Failed(_))
        ),
        "a change of a changelog never started"
    );
    let dropped_then_changed = [
        ValueWrite {
            of: ROOM,
            edit: Edit::Drop,
        },
        change(ROOM, &changed, &[], KEPT),
    ];
    assert!(
        matches!(
            store.write(
                "k",
                &Write {
                    values: &dropped_then_changed,
                    ..Write::put(b"second", None, version, held.fence)
                }
            ),
            Err(WriteError::Failed(_))
        ),
        "a change of a changelog the same write dropped"
    );
    let removal = [change(ROOM, &changed, &[], KEPT)];
    assert!(
        matches!(
            store.write(
                "k",
                &Write {
                    values: &removal,
                    ..Write::delete(version, held.fence)
                }
            ),
            Err(WriteError::Failed(_))
        ),
        "a removal that gives values"
    );
    for handle in [&store, &harness.handle()] {
        assert_eq!(
            seen(handle, "k", ROOM),
            before,
            "a write whose values were refused left something of itself"
        );
        assert_eq!(changelog(handle, "k", other), None);
    }

    // A change after a start in the same write is of the changelog that start made.
    let others = [row(b"o", b"one")];
    let started_then_changed = [
        start(other, &SECOND, &others),
        change(other, &changed, &[], KEPT),
    ];
    version = keep(
        &store,
        "k",
        b"second",
        version,
        held.fence,
        &started_then_changed,
        2_000,
    );
    assert_eq!(
        owed_of(&store, "k", other, Cursor::Nothing, PAGE),
        reset(
            SECOND,
            version,
            vec![kept(b"o", version, b"one"), kept(b"s", version, b"changed")]
        )
    );
    drop(store);

    // At every point a write of values writes: a changelog started, a row kept with a blob, a row
    // removed with its grants, a marker dropped by the count, the head moved.
    let names: Vec<String> = (0..harness.faults().len())
        .map(|at| format!("started-{at}"))
        .collect();
    let keys: Vec<Vec<u8>> = (0..=names.len())
        .map(|at| format!("row-{at}").into_bytes())
        .collect();
    let blobs = [B];
    let store = harness.handle();
    let first_rows = [Row {
        key: &keys[0],
        bytes: b"row",
        blobs: &blobs,
    }];
    version = keep(
        &store,
        "k",
        b"before the faults",
        version,
        held.fence,
        &[change(ROOM, &first_rows, &[], KEPT)],
        3_000,
    );
    drop(store);
    for (at, fault) in harness.faults().into_iter().enumerate() {
        let store = harness.handle();
        let started = Published {
            value: &names[at],
            viewer: "",
        };
        let before = (seen(&store, "k", ROOM), changelog(&store, "k", started));
        let kept_rows = [Row {
            key: &keys[at + 1],
            bytes: b"row",
            blobs: &blobs,
        }];
        let removed: [&[u8]; 1] = [&keys[at]];
        let started_rows = [row(b"a", b"started")];
        let values = [
            start(started, &FIRST, &started_rows),
            change(
                ROOM,
                &kept_rows,
                &removed,
                Markers {
                    tombstones: 0,
                    retention_ms: LATEST_MOMENT,
                },
            ),
        ];
        let write = Write {
            values: &values,
            now_ms: 4_000,
            ..Write::put(b"through a fault", None, version, held.fence)
        };
        (fault.set)();
        assert!(
            matches!(store.write("k", &write), Err(WriteError::Failed(_))),
            "a write that fails at {} was answered otherwise",
            fault.at
        );
        // The process that made it goes, and another opens the store.
        drop(store);
        (fault.clear)();
        let store = harness.handle();
        assert_eq!(
            (seen(&store, "k", ROOM), changelog(&store, "k", started)),
            before,
            "a write that failed at {} left its state or a row",
            fault.at
        );
        version = store
            .write("k", &write)
            .expect("the same write once nothing fails")
            .version;
        let page = owed_of(&store, "k", ROOM, Cursor::Nothing, PAGE);
        assert!(
            matches!(&page, Some(Owed::Page { rows, .. })
                if rows.iter().any(|kept| kept.key == keys[at + 1])
                    && !rows.iter().any(|kept| kept.key == keys[at])),
            "the write made again after it failed at {} kept its row and removed the other: {page:?}",
            fault.at
        );
        assert_eq!(
            changelog(&store, "k", ROOM).map(|head| (head.floor, head.markers)),
            Some((version, 0)),
            "the marker the count dropped raised the floor to the write's version"
        );
        assert_eq!(grants(&store, &B), 1, "the grant moved with the row");
        assert!(changelog(&store, "k", started).is_some());
    }

    // A removal drops every changelog of its session, and the grants of their rows.
    let store = harness.handle();
    store
        .write("k", &Write::delete(version, held.fence))
        .expect("a removal of the session");
    assert_eq!(changelog(&store, "k", ROOM), None);
    assert_eq!(changelog(&store, "k", other), None);
    assert_eq!(owed_of(&store, "k", ROOM, Cursor::Nothing, PAGE), None);
    assert_eq!([grants(&store, &A), grants(&store, &B)], [0, 0]);
}

/// What a client that holds a value whole at a version is owed is exactly the rows whose version
/// is above it and the markers above it, each at the version that wrote it, read at the session's
/// version: a row given with the bytes it holds keeps its version and moves nothing, a removal of a
/// key that holds no row writes no marker, and a key kept again after its removal replaces its
/// marker.
pub fn what_is_owed_after_a_version_is_exactly_the_rows_and_markers_above_it(
    harness: &impl ValueHarness,
) {
    let store = harness.handle();
    let held = lease(&store, "k");
    let rows = [row(b"a", b"1"), row(b"b", b"1"), row(b"c", b"1")];
    let v1 = keep(
        &store,
        "k",
        b"1",
        0,
        held.fence,
        &[start(ROOM, &FIRST, &rows)],
        1_000,
    );
    let second = [row(b"b", b"2"), row(b"d", b"1")];
    let gone: [&[u8]; 1] = [b"c"];
    let v2 = keep(
        &store,
        "k",
        b"2",
        v1,
        held.fence,
        &[change(ROOM, &second, &gone, KEPT)],
        2_000,
    );
    let third = [row(b"a", b"1"), row(b"d", b"2")];
    let never: [&[u8]; 2] = [b"x", b"c"];
    let v3 = keep(
        &store,
        "k",
        b"3",
        v2,
        held.fence,
        &[change(ROOM, &third, &never, KEPT)],
        3_000,
    );
    let v4 = keep(&store, "k", b"4", v3, held.fence, &[], 4_000);

    assert_eq!(
        since(&store, "k", v1),
        changes(
            v4,
            v1,
            vec![kept(b"b", v2, b"2"), kept(b"d", v3, b"2")],
            vec![marker(b"c", v2)]
        )
    );
    assert_eq!(
        since(&store, "k", v2),
        changes(v4, v2, vec![kept(b"d", v3, b"2")], Vec::new())
    );
    assert_eq!(
        since(&store, "k", v3),
        changes(v4, v3, Vec::new(), Vec::new())
    );
    assert_eq!(
        since(&store, "k", v4),
        changes(v4, v4, Vec::new(), Vec::new())
    );
    assert_eq!(
        changelog(&store, "k", ROOM).map(|held| (held.changed, held.markers)),
        Some((v3, 1)),
        "the last write that changed it is v3: v4 gave no values, v3 kept a with its bytes"
    );

    let again = [row(b"c", b"again")];
    let v5 = keep(
        &store,
        "k",
        b"5",
        v4,
        held.fence,
        &[change(ROOM, &again, &[], KEPT)],
        5_000,
    );
    assert_eq!(
        since(&store, "k", v1),
        changes(
            v5,
            v1,
            vec![
                kept(b"b", v2, b"2"),
                kept(b"d", v3, b"2"),
                kept(b"c", v5, b"again")
            ],
            Vec::new()
        ),
        "a key kept again after its removal is a row, not a marker"
    );
    assert_eq!(
        since(&store, "k", v4),
        changes(v5, v4, vec![kept(b"c", v5, b"again")], Vec::new())
    );
    assert_eq!(
        owed_of(&store, "k", ROOM, Cursor::Nothing, PAGE),
        reset(
            FIRST,
            v5,
            vec![
                kept(b"a", v1, b"1"),
                kept(b"b", v2, b"2"),
                kept(b"c", v5, b"again"),
                kept(b"d", v3, b"2"),
            ]
        )
    );
    assert_eq!(
        changelog(&store, "k", ROOM).map(|held| held.markers),
        Some(0)
    );
}

/// A marker is dropped by the write that changes its changelog once it lapsed, and, the oldest
/// first, past the count; the floor rises to the version of the newest marker dropped, and a
/// marker the count dropped before its time is counted. A changelog no write changes keeps its
/// markers.
pub fn a_marker_is_dropped_past_its_time_and_past_the_count_and_the_floor_follows(
    harness: &impl ValueHarness,
) {
    let store = harness.handle();
    let held = lease(&store, "k");
    let bounds = Markers {
        tombstones: 2,
        retention_ms: 100,
    };
    let quiet = Published {
        value: "quiet",
        viewer: "",
    };
    let rows = [
        row(b"a", b"1"),
        row(b"b", b"1"),
        row(b"c", b"1"),
        row(b"d", b"1"),
    ];
    let quiet_rows = [row(b"q", b"1")];
    let v1 = keep(
        &store,
        "k",
        b"1",
        0,
        held.fence,
        &[
            start(ROOM, &FIRST, &rows),
            start(quiet, &FIRST, &quiet_rows),
        ],
        1_000,
    );
    let a: [&[u8]; 1] = [b"a"];
    let q: [&[u8]; 1] = [b"q"];
    let v2 = keep(
        &store,
        "k",
        b"2",
        v1,
        held.fence,
        &[
            change(ROOM, &[], &a, bounds),
            change(quiet, &[], &q, bounds),
        ],
        1_000,
    );
    let b: [&[u8]; 1] = [b"b"];
    let v3 = keep(
        &store,
        "k",
        b"3",
        v2,
        held.fence,
        &[change(ROOM, &[], &b, bounds)],
        1_010,
    );
    let head =
        || changelog(&store, "k", ROOM).map(|held| (held.floor, held.markers, held.dropped_early));
    assert_eq!(head(), Some((v1, 2, 0)), "two markers within the count");

    // A third marker passes the count: the oldest goes before its time, and the floor follows.
    let c: [&[u8]; 1] = [b"c"];
    let v4 = keep(
        &store,
        "k",
        b"4",
        v3,
        held.fence,
        &[change(ROOM, &[], &c, bounds)],
        1_020,
    );
    assert_eq!(head(), Some((v2, 2, 1)));
    assert_eq!(
        since(&store, "k", v2),
        changes(v4, v2, Vec::new(), vec![marker(b"b", v3), marker(b"c", v4)])
    );

    // At 1_115 the marker of b (removed at 1_010) lapsed, and the one of c (1_020) has not.
    let e = [row(b"e", b"1")];
    let v5 = keep(
        &store,
        "k",
        b"5",
        v4,
        held.fence,
        &[change(ROOM, &e, &[], bounds)],
        1_115,
    );
    assert_eq!(head(), Some((v3, 1, 1)), "the time, not the count");
    // At 1_120 the one of c lapses too: a marker lapses at the moment its time ends.
    let v6 = keep(
        &store,
        "k",
        b"6",
        v5,
        held.fence,
        &[change(ROOM, &[], &[], bounds)],
        1_120,
    );
    assert_eq!(head(), Some((v4, 0, 1)));
    assert_eq!(
        since(&store, "k", v4),
        changes(v6, v4, vec![kept(b"e", v5, b"1")], Vec::new())
    );
    assert_eq!(
        changelog(&store, "k", quiet).map(|held| (held.floor, held.markers)),
        Some((v1, 1)),
        "a changelog no write changed since keeps its marker past its time"
    );
}

/// A cursor whose version is below the floor, above the session's version or of another
/// generation, and a client that holds nothing, are answered with the first page of a reset, read
/// at the session's version; a page holds at most what is asked and at least one row, never a
/// marker, and says whether it is the last; and a reset's cursor the store still knows is answered
/// with its next page, until the floor passes its first page's version.
pub fn a_version_below_the_floor_is_answered_as_a_reset(harness: &impl ValueHarness) {
    let store = harness.handle();
    let held = lease(&store, "k");
    let rows = [
        row(b"k1", b"1"),
        row(b"k2", b"1"),
        row(b"k3", b"1"),
        row(b"k4", b"1"),
        row(b"k5", b"1"),
    ];
    let v1 = keep(
        &store,
        "k",
        b"1",
        0,
        held.fence,
        &[start(ROOM, &FIRST, &rows)],
        1_000,
    );
    let page = |cursor: Cursor<'_>, limit: usize| owed_of(&store, "k", ROOM, cursor, limit);
    assert_eq!(
        page(Cursor::Nothing, 2),
        Some(Owed::Page {
            generation: FIRST,
            version: v1,
            first: v1,
            after: None,
            rows: vec![kept(b"k1", v1, b"1"), kept(b"k2", v1, b"1")],
            last: false,
        })
    );
    assert_eq!(
        page(Cursor::Nothing, 0),
        Some(Owed::Page {
            generation: FIRST,
            version: v1,
            first: v1,
            after: None,
            rows: vec![kept(b"k1", v1, b"1")],
            last: false,
        }),
        "a page of no row would never move on"
    );
    let reading = |first: u64, after: &'static [u8]| Cursor::Reading {
        generation: &FIRST,
        first,
        after,
    };
    assert_eq!(
        page(reading(v1, b"k2"), 2),
        Some(Owed::Page {
            generation: FIRST,
            version: v1,
            first: v1,
            after: Some(b"k2".to_vec()),
            rows: vec![kept(b"k3", v1, b"1"), kept(b"k4", v1, b"1")],
            last: false,
        })
    );
    assert_eq!(
        page(reading(v1, b"k4"), 2),
        Some(Owed::Page {
            generation: FIRST,
            version: v1,
            first: v1,
            after: Some(b"k4".to_vec()),
            rows: vec![kept(b"k5", v1, b"1")],
            last: true,
        })
    );

    // A removal kept as a marker is in no page; the reset goes on under the floor it keeps.
    let k1: [&[u8]; 1] = [b"k1"];
    let v2 = keep(
        &store,
        "k",
        b"2",
        v1,
        held.fence,
        &[change(ROOM, &[], &k1, KEPT)],
        2_000,
    );
    assert_eq!(
        page(Cursor::Nothing, 1),
        Some(Owed::Page {
            generation: FIRST,
            version: v2,
            first: v2,
            after: None,
            rows: vec![kept(b"k2", v1, b"1")],
            last: false,
        }),
        "a page carried a marker"
    );
    assert_eq!(
        page(reading(v1, b"k2"), 1),
        Some(Owed::Page {
            generation: FIRST,
            version: v2,
            first: v1,
            after: Some(b"k2".to_vec()),
            rows: vec![kept(b"k3", v1, b"1")],
            last: false,
        }),
        "a reset whose first page is at the floor goes on"
    );

    // A marker dropped by the count raises the floor past v1.
    let k2: [&[u8]; 1] = [b"k2"];
    let v3 = keep(
        &store,
        "k",
        b"3",
        v2,
        held.fence,
        &[change(
            ROOM,
            &[],
            &k2,
            Markers {
                tombstones: 0,
                retention_ms: LATEST_MOMENT,
            },
        )],
        3_000,
    );
    let whole = vec![
        kept(b"k3", v1, b"1"),
        kept(b"k4", v1, b"1"),
        kept(b"k5", v1, b"1"),
    ];
    assert_eq!(
        changelog(&store, "k", ROOM).map(|held| held.floor),
        Some(v3)
    );
    for (cursor, why) in [
        (
            Cursor::Whole {
                generation: &FIRST,
                version: v1,
            },
            "a version below the floor",
        ),
        (
            Cursor::Whole {
                generation: &FIRST,
                version: v2,
            },
            "a version below the floor, at a marker the count dropped",
        ),
        (
            reading(v1, b"k2"),
            "a reset whose first page is below the floor",
        ),
        (
            Cursor::Whole {
                generation: &SECOND,
                version: v3,
            },
            "a version of another generation",
        ),
        (
            Cursor::Whole {
                generation: &FIRST,
                version: v3 + 1,
            },
            "a version past the session's",
        ),
        (Cursor::Nothing, "a client that holds nothing"),
    ] {
        assert_eq!(page(cursor, PAGE), reset(FIRST, v3, whole.clone()), "{why}");
    }
    assert_eq!(
        page(
            Cursor::Whole {
                generation: &FIRST,
                version: v3,
            },
            PAGE
        ),
        changes(v3, v3, Vec::new(), Vec::new()),
        "a version at the floor is known"
    );
}

/// The changelogs of one session read together are read at one version of it, each as it is owed
/// alone; one the store does not hold is answered `None` in its place; and the last page of a
/// reset comes with every row and marker above its first page's version, read with it, which a
/// page that is not the last, and a cursor held whole, are not given (ADR 0152, D4).
pub fn a_session_is_owed_at_one_version_and_a_last_page_is_caught_up(harness: &impl ValueHarness) {
    const OTHER: Published<'static> = Published {
        value: "board",
        viewer: "",
    };
    const ABSENT: Published<'static> = Published {
        value: "absent",
        viewer: "",
    };
    let store = harness.handle();
    let held = lease(&store, "k");
    let rows = [row(b"k1", b"1"), row(b"k2", b"1"), row(b"k3", b"1")];
    let board = [row(b"b", b"1")];
    let v1 = keep(
        &store,
        "k",
        b"1",
        0,
        held.fence,
        &[start(ROOM, &FIRST, &rows), start(OTHER, &SECOND, &board)],
        1_000,
    );
    let k3: [&[u8]; 1] = [b"k3"];
    let changed = [row(b"k1", b"2")];
    let v2 = keep(
        &store,
        "k",
        b"2",
        v1,
        held.fence,
        &[change(ROOM, &changed, &k3, KEPT)],
        2_000,
    );
    let together =
        |asked: &[(Published<'static>, Cursor<'static>)], limit: usize| -> Vec<Option<Owing>> {
            store.owed_together("k", asked, limit).expect("a read")
        };

    // A client holding the board whole at v1, and reading a reset of the room begun at v1 whose
    // next page is its last: both read at v2, the last page caught up from v1.
    let owing = together(
        &[
            (
                OTHER,
                Cursor::Whole {
                    generation: &SECOND,
                    version: v1,
                },
            ),
            (
                ROOM,
                Cursor::Reading {
                    generation: &FIRST,
                    first: v1,
                    after: b"k1",
                },
            ),
            (ABSENT, Cursor::Nothing),
        ],
        PAGE,
    );
    assert_eq!(
        owing,
        vec![
            Some(Owing {
                owed: Owed::Changes {
                    generation: SECOND,
                    version: v2,
                    from: v1,
                    rows: Vec::new(),
                    removed: Vec::new(),
                },
                caught_up: None,
            }),
            Some(Owing {
                owed: Owed::Page {
                    generation: FIRST,
                    version: v2,
                    first: v1,
                    after: Some(b"k1".to_vec()),
                    rows: vec![kept(b"k2", v1, b"1")],
                    last: true,
                },
                caught_up: Some(CaughtUp {
                    rows: vec![kept(b"k1", v2, b"2")],
                    removed: vec![marker(b"k3", v2)],
                }),
            }),
            None,
        ]
    );

    // Each is what the read of it alone answers.
    assert_eq!(
        owing[1].as_ref().map(|owing| owing.owed.clone()),
        owed_of(
            &store,
            "k",
            ROOM,
            Cursor::Reading {
                generation: &FIRST,
                first: v1,
                after: b"k1",
            },
            PAGE,
        )
    );

    // A page that is not the last is not caught up; a first page that is the last is caught up
    // from the version it was read at, which nothing is above.
    let first = together(&[(ROOM, Cursor::Nothing)], 1);
    assert!(
        matches!(
            first.as_slice(),
            [Some(Owing {
                owed: Owed::Page { last: false, .. },
                caught_up: None,
            })]
        ),
        "{first:?}"
    );
    let whole = together(&[(ROOM, Cursor::Nothing)], PAGE);
    assert_eq!(
        whole,
        vec![Some(Owing {
            owed: Owed::Page {
                generation: FIRST,
                version: v2,
                first: v2,
                after: None,
                rows: vec![kept(b"k1", v2, b"2"), kept(b"k2", v1, b"1")],
                last: true,
            },
            caught_up: Some(CaughtUp {
                rows: Vec::new(),
                removed: Vec::new(),
            }),
        })]
    );
}

/// A start in place of a changelog gives it its new generation and its new value, at the floor of
/// its version, and ends every row and marker it held; a cursor of the generation before is
/// answered with a reset. A drop ends the changelog, and a change of it after is refused.
pub fn a_changelog_started_again_has_a_new_generation_and_ends_what_it_held(
    harness: &impl ValueHarness,
) {
    let store = harness.handle();
    let held = lease(&store, "k");
    let rows = [row(b"a", b"1"), row(b"b", b"1")];
    let v1 = keep(
        &store,
        "k",
        b"1",
        0,
        held.fence,
        &[start(ROOM, &FIRST, &rows)],
        1_000,
    );
    let b: [&[u8]; 1] = [b"b"];
    let v2 = keep(
        &store,
        "k",
        b"2",
        v1,
        held.fence,
        &[change(ROOM, &[], &b, KEPT)],
        2_000,
    );
    let again = [row(b"c", b"1")];
    let v3 = keep(
        &store,
        "k",
        b"3",
        v2,
        held.fence,
        &[start(ROOM, &SECOND, &again)],
        3_000,
    );
    assert_eq!(
        changelog(&store, "k", ROOM),
        Some(Changelog {
            generation: SECOND,
            floor: v3,
            changed: v3,
            markers: 0,
            dropped_early: 0,
        })
    );
    assert_eq!(
        since(&store, "k", v2),
        reset(SECOND, v3, vec![kept(b"c", v3, b"1")]),
        "a version of the generation before"
    );
    assert_eq!(
        owed_of(
            &store,
            "k",
            ROOM,
            Cursor::Whole {
                generation: &SECOND,
                version: v3,
            },
            PAGE
        ),
        Some(Owed::Changes {
            generation: SECOND,
            version: v3,
            from: v3,
            rows: Vec::new(),
            removed: Vec::new(),
        })
    );

    let dropped = [ValueWrite {
        of: ROOM,
        edit: Edit::Drop,
    }];
    let v4 = keep(&store, "k", b"4", v3, held.fence, &dropped, 4_000);
    assert_eq!(changelog(&store, "k", ROOM), None);
    assert_eq!(owed_of(&store, "k", ROOM, Cursor::Nothing, PAGE), None);
    let changed = [change(ROOM, &again, &[], KEPT)];
    assert!(
        matches!(
            store.write(
                "k",
                &Write {
                    values: &changed,
                    ..Write::put(b"5", None, v4, held.fence)
                }
            ),
            Err(WriteError::Failed(_))
        ),
        "a change of a changelog that was dropped"
    );
    assert_eq!(
        store.get("k").expect("a read").map(|stored| stored.version),
        Some(v4)
    );
    // A drop of a changelog no one holds drops nothing, and the write is kept.
    keep(&store, "k", b"5", v4, held.fence, &dropped, 5_000);
}

/// ADR 0153, D3 and D4: a row holds a grant of each blob it names, given by the write that keeps it;
/// a row changed holds the grants of what it names now, a row removed none, a changelog started
/// again or dropped none of what it held, and a removal of the session none of any of its values.
/// A refused write gives and ends nothing. A row answers the addresses in the order its write gave.
pub fn a_row_holds_a_grant_of_each_blob_it_names(harness: &impl ValueHarness) {
    let store = harness.handle();
    let held_lease = lease(&store, "k");
    let fence = held_lease.fence;
    let alice = Published {
        value: "room",
        viewer: "alice",
    };
    let both = [B, A];
    let one = [A];
    let rows = [
        Row {
            key: b"a",
            bytes: b"1",
            blobs: &both,
        },
        Row {
            key: b"b",
            bytes: b"1",
            blobs: &one,
        },
    ];
    let v1 = keep(
        &store,
        "k",
        b"1",
        0,
        fence,
        &[start(ROOM, &FIRST, &rows)],
        1_000,
    );
    assert_eq!(
        [grants(&store, &A), grants(&store, &B), grants(&store, &C)],
        [2, 1, 0]
    );
    assert_eq!(
        owed_of(&store, "k", ROOM, Cursor::Nothing, PAGE),
        reset(
            FIRST,
            v1,
            vec![
                ValueRow {
                    blobs: vec![B, A],
                    ..kept(b"a", v1, b"1")
                },
                ValueRow {
                    blobs: vec![A],
                    ..kept(b"b", v1, b"1")
                },
            ]
        )
    );

    let now = [C];
    let changed = [Row {
        key: b"a",
        bytes: b"2",
        blobs: &now,
    }];
    let b: [&[u8]; 1] = [b"b"];
    let values = [change(ROOM, &changed, &b, KEPT)];
    assert!(store
        .write(
            "k",
            &Write {
                values: &values,
                ..Write::put(b"stale", None, 0, fence)
            }
        )
        .is_err());
    assert_eq!(
        [grants(&store, &A), grants(&store, &B), grants(&store, &C)],
        [2, 1, 0],
        "a refused write gave or ended a grant"
    );
    let v2 = keep(&store, "k", b"2", v1, fence, &values, 2_000);
    assert_eq!(
        [grants(&store, &A), grants(&store, &B), grants(&store, &C)],
        [0, 0, 1],
        "a row changed holds what it names now, and a row removed nothing"
    );
    assert_eq!(
        since(&store, "k", v1),
        changes(
            v2,
            v1,
            vec![ValueRow {
                blobs: vec![C],
                ..kept(b"a", v2, b"2")
            }],
            vec![marker(b"b", v2)]
        )
    );

    let alices = [Row {
        key: b"x",
        bytes: b"1",
        blobs: &now,
    }];
    let v3 = keep(
        &store,
        "k",
        b"3",
        v2,
        fence,
        &[start(alice, &FIRST, &alices)],
        3_000,
    );
    assert_eq!(grants(&store, &C), 2, "two rows of two changelogs");
    let v4 = keep(
        &store,
        "k",
        b"4",
        v3,
        fence,
        &[start(ROOM, &SECOND, &[])],
        4_000,
    );
    assert_eq!(
        grants(&store, &C),
        1,
        "a changelog started again holds nothing it held"
    );
    let v5 = keep(
        &store,
        "k",
        b"5",
        v4,
        fence,
        &[
            start(ROOM, &FIRST, &changed),
            ValueWrite {
                of: alice,
                edit: Edit::Drop,
            },
        ],
        5_000,
    );
    assert_eq!(grants(&store, &C), 1, "a changelog dropped holds nothing");
    store
        .write("k", &Write::delete(v5, fence))
        .expect("a removal of the session");
    assert_eq!(
        grants(&store, &C),
        0,
        "a session removed holds nothing of its values"
    );
}

/// What a store answers of a value at every version it wrote, the head and what each version is
/// owed, a handle opened after it answers the same: for a store in a database, a process started
/// again. And a write made after goes on above every version given before.
pub fn a_restart_keeps_every_version(harness: &impl ValueHarness) {
    let store = harness.handle();
    let held = lease(&store, "k");
    let bounds = Markers {
        tombstones: 1,
        retention_ms: LATEST_MOMENT,
    };
    let rows = [row(b"a", b"1"), row(b"b", b"1"), row(b"c", b"1")];
    let (second, third, fourth) = ([row(b"a", b"2")], [row(b"d", b"1")], [row(b"b", b"again")]);
    let b: [&[u8]; 1] = [b"b"];
    let c: [&[u8]; 1] = [b"c"];
    let v1 = keep(
        &store,
        "k",
        b"1",
        0,
        held.fence,
        &[start(ROOM, &FIRST, &rows)],
        1_000,
    );
    let v2 = keep(
        &store,
        "k",
        b"2",
        v1,
        held.fence,
        &[change(ROOM, &second, &b, bounds)],
        2_000,
    );
    let v3 = keep(
        &store,
        "k",
        b"3",
        v2,
        held.fence,
        &[change(ROOM, &third, &[], bounds)],
        3_000,
    );
    let v4 = keep(
        &store,
        "k",
        b"4",
        v3,
        held.fence,
        &[change(ROOM, &fourth, &c, bounds)],
        4_000,
    );
    let versions = [v1, v2, v3, v4];
    let before = answers(&store, &versions);
    assert!(
        before
            .1
            .iter()
            .all(|owed| matches!(owed, Some(Owed::Changes { .. }))),
        "every version written is above the floor: {before:?}"
    );
    drop(store);
    let store = harness.handle();
    assert_eq!(
        answers(&store, &versions),
        before,
        "a handle opened after answered otherwise"
    );
    let after = keep(&store, "k", b"after", v4, held.fence, &[], 9_000);
    assert!(
        versions.iter().all(|version| *version < after),
        "a version given after the restart is not above every one given before"
    );
}

/// What a handle answers of the value `ROOM` of `k`: its head, what each of `versions` is owed,
/// and its whole value.
type Answers = (Option<Changelog>, Vec<Option<Owed>>, Option<Owed>);

fn answers(store: &impl ValueStore, versions: &[u64]) -> Answers {
    (
        changelog(store, "k", ROOM),
        versions
            .iter()
            .map(|version| since(store, "k", *version))
            .collect(),
        owed_of(store, "k", ROOM, Cursor::Nothing, PAGE),
    )
}
