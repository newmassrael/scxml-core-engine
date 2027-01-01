// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What every implementation of [`BlobStore`] is held to (ADR 0153, D2 to D5).
//!
//! The contract is the documentation of [`BlobStore`]; these functions are that documentation as
//! histories with the answers a store must give. The two stores of this crate run them
//! (`tests/every_blob_store_keeps_one_contract.rs`), a sealing store runs them over both, and a store
//! written elsewhere runs the same functions from its own `#[test]`s, as with
//! [`crate::conformance`]. What is checked of the bytes themselves is the stream's that writes and
//! reads them, whose tests run over the same stores (`sce_rust_crypto::blobs`).
//!
//! * [`an_upload_is_found_by_nobody_until_one_write_makes_it_a_blob`]: a staged upload is no grant's,
//!   and the finish gives the blob and its grant together.
//! * [`an_upload_past_its_lease_keeps_nothing_and_is_swept`]: each chunk kept moves the lease; past it
//!   the upload takes no chunk and no finish, and the sweep leaves nothing of it.
//! * [`a_finish_over_a_kept_blob_gives_that_one`]: the second upload of an address is answered as the
//!   first, its grant is of the blob there is, and its own chunks are swept.
//! * [`a_finish_over_a_corrupt_blob_gives_it_the_uploads_chunks`]: the blob is whole again for every
//!   grant it has, and the chunks it had are swept.
//! * [`a_blob_is_kept_while_any_holder_has_it_and_collected_after_the_last`]: for every kind of
//!   holder, each ended in turn.
//! * [`an_upload_of_a_blob_that_is_being_swept_is_another_blob`]: with the sweep at every row of the
//!   first.
//! * [`changes_of_grants_are_one_write`]: a grant ends and another is given with no moment between, and
//!   a change that gives one of no kept blob writes none.
//! * [`a_grant_is_its_holders_alone`]: another holder, another kind of the same id and another handle
//!   are answered alike, as is a store that never had the bytes.
//! * [`a_leased_grant_ends_by_itself_and_is_renewed_by_giving_it_again`]: and a renewal shortens none.
//! * [`a_lease_moves_the_end_of_a_grant_and_nothing_else`]: and gives one where there is none.
//! * [`a_holder_is_charged_whole_for_what_it_holds`]: whoever else holds it, and for its uploads at
//!   their bound.
//! * [`a_row_is_sealed_again_only_from_what_it_holds`]: every row is listed a page at a time, and
//!   replaced only over what was read.
//! * [`a_grant_of_the_stores_own_holders_is_given_by_no_caller`]: of an entry of the journal, an
//!   envelope or a row of a changelog.
//! * [`what_the_store_keeps_holds_the_blobs_it_names`]: from the write that keeps an entry to the one
//!   that deletes it, with no moment between the grant it takes over from and its own.
//! * [`a_sessions_grants_change_with_its_state_or_not_at_all`]: a refused write changes none.
//! * [`a_write_that_names_a_collected_blob_is_refused_whole`]: wherever it names it.
//! * [`the_end_of_a_membership_ends_the_grants_of_its_client`]: in the write that removes the member.
//! * [`every_step_is_kept_by_another_handle`]: after each write of an upload, a repair and a sweep, a
//!   store opened again finds every blob a grant names with all its chunks.
//!
//! Each function needs a harness whose store holds nothing when it starts.

use crate::batch::{Batched, Committed};
use crate::blob::{
    journal_entry, named_by, BlobForm, BlobStore, BlobUsage, Chunk, ChunkPlace, Finishing, Grant,
    GrantChange, GrantPlace, HeldBlob, Holder, HolderKind,
};
use crate::journal::{Actor, Fact, FactData, Journal, JournalStore, Observed};
use crate::membership::{Addressee, MembershipStore, Terms};
use crate::outbox::{Append, Write};
use crate::queue::{Enqueue, Queue, QueueStore};
use crate::values::{Address, Edit, Published, Row, ValueWrite};
use crate::{Conflict, SessionStore, WriteError, LATEST_MOMENT};

/// What gives the functions of this module their store.
pub trait BlobHarness {
    type Store: BlobStore;

    /// Another handle on the one store this harness holds: it sees everything every other handle
    /// wrote. For a store in a database, a connection of its own, as a second process would have.
    fn handle(&self) -> Self::Store;
}

/// The addresses of two blobs. No store computes one, so any bytes will do.
const A: Address = [0xA1; 32];
const B: Address = [0xB2; 32];

/// How many bytes the chunks of these histories have.
const PIECE: u32 = 4;

const ALICE: Holder<'static> = Holder {
    kind: HolderKind::Client,
    id: "phone/alice",
};
const ROOM: Holder<'static> = Holder {
    kind: HolderKind::Session,
    id: "room-1",
};

/// The form of a blob whose root is `root` over and over.
fn form(root: u8) -> BlobForm {
    BlobForm::Clear {
        chunk_bytes: PIECE,
        root: [root; 32],
    }
}

/// The chunk `index` of `of`, whose bytes are all `fill`.
fn piece(index: u32, of: u32, fill: u8) -> Chunk {
    Chunk {
        last: index + 1 == of,
        digest: vec![fill, index as u8],
        bytes: vec![fill; PIECE as usize],
    }
}

fn grant<'a>(holder: Holder<'a>, handle: &'a str) -> Grant<'a> {
    Grant {
        holder,
        handle,
        until_ms: None,
        by: None,
        sealed: &[],
    }
}

/// An upload for `holder` of two chunks filled with `fill`, staged at `now_ms` and not finished.
fn staged(store: &impl BlobStore, holder: Holder<'_>, fill: u8, now_ms: u64) -> u64 {
    let upload = store
        .stage_blob(holder, u64::from(PIECE) * 2, now_ms + 100)
        .expect("an upload");
    for index in 0..2 {
        let place = ChunkPlace {
            chunks: upload,
            index,
        };
        assert!(store
            .keep_chunk(place, &piece(index, 2, fill), now_ms, now_ms + 100)
            .expect("a chunk"));
    }
    upload
}

/// Finish `upload` as the blob at `address` for `holder`, which is given `handle`.
fn finished(
    store: &impl BlobStore,
    upload: u64,
    address: &Address,
    form: &BlobForm,
    grant: Grant<'_>,
    now_ms: u64,
) -> bool {
    store
        .finish_blob(&Finishing {
            upload,
            address,
            size: u64::from(PIECE) * 2,
            form,
            grant,
            now_ms,
        })
        .expect("a finish")
}

/// A blob at `address` of two chunks filled with `fill`, which `holder` has under `handle`.
fn kept(
    store: &impl BlobStore,
    address: &Address,
    fill: u8,
    holder: Holder<'_>,
    handle: &str,
) -> HeldBlob {
    let upload = staged(store, holder, fill, 0);
    assert!(finished(
        store,
        upload,
        address,
        &form(fill),
        grant(holder, handle),
        0
    ));
    held(store, holder, handle).expect("the blob just finished")
}

/// Keep a blob of a few bytes at `address`, which `holder` has under `handle`: for the tests of what
/// names a blob, which look at no byte of it.
pub fn keep_one(store: &impl BlobStore, address: &Address, holder: Holder<'_>, handle: &str) {
    kept(store, address, address[0], holder, handle);
}

/// What holds the blob at `address`, in the order of the kinds.
pub fn holders_of(store: &impl BlobStore, address: &Address) -> Vec<GrantPlace> {
    let mut holders = Vec::new();
    let mut after: Option<GrantPlace> = None;
    loop {
        let page = store
            .blob_grants_after(after.as_ref(), 64)
            .expect("a page of grants");
        let Some(last) = page.last() else {
            holders.sort();
            return holders;
        };
        after = Some(last.place.clone());
        let named = page.into_iter().filter(|row| row.address == *address);
        holders.extend(named.map(|row| row.place));
    }
}

fn held(store: &impl BlobStore, holder: Holder<'_>, handle: &str) -> Option<HeldBlob> {
    store.held_blob(holder, handle, 0).expect("reading a grant")
}

/// What fills the chunks kept under `chunks`, in their order.
fn fills(store: &impl BlobStore, chunks: u64) -> Vec<u8> {
    let digests = store.chunk_digests(chunks).expect("reading digests");
    digests
        .iter()
        .map(|digest| {
            let place = ChunkPlace {
                chunks,
                index: digest.index,
            };
            let chunk = store
                .chunk(place)
                .expect("reading a chunk")
                .expect("a chunk whose digest is kept");
            assert_eq!((&chunk.digest, chunk.last), (&digest.digest, digest.last));
            chunk.bytes[0]
        })
        .collect()
}

/// Run the sweep to its end, a row at a time, and answer how many calls it took.
fn swept(store: &impl BlobStore, now_ms: u64) -> usize {
    let mut calls = 1;
    while store.sweep_blobs(now_ms, 1).expect("a sweep") {
        calls += 1;
        assert!(calls < 1_000, "a sweep that comes to no end");
    }
    calls
}

/// The store holds no blob, no chunk and no grant.
fn assert_empty(store: &impl BlobStore) {
    assert_eq!(store.blobs_after(None, 9).expect("the blobs"), []);
    assert_eq!(store.chunks_after(None, 9).expect("the chunks"), []);
    assert_eq!(store.blob_grants_after(None, 9).expect("the grants"), []);
}

fn end<'a>(holder: Holder<'a>, handle: &'a str) -> GrantChange<'a> {
    GrantChange::End { holder, handle }
}

/// D2: nobody reads an upload before one write makes it a blob.
pub fn an_upload_is_found_by_nobody_until_one_write_makes_it_a_blob(harness: &impl BlobHarness) {
    let store = harness.handle();
    let upload = staged(&store, ALICE, 7, 0);
    assert_eq!(held(&store, ALICE, "h"), None);
    assert!(
        !store
            .change_grants(&[GrantChange::Give {
                address: &A,
                grant: grant(ROOM, "r"),
            }])
            .expect("a grant of what is staged"),
        "what is staged is no blob yet"
    );
    assert!(finished(&store, upload, &A, &form(7), grant(ALICE, "h"), 0));
    let blob = held(&harness.handle(), ALICE, "h").expect("the blob");
    assert_eq!(
        blob,
        HeldBlob {
            address: A,
            size: 8,
            chunks: upload,
            form: form(7),
            corrupt: false,
        }
    );
    assert_eq!(fills(&store, blob.chunks), [7, 7]);
    let place = ChunkPlace {
        chunks: blob.chunks,
        index: 2,
    };
    assert_eq!(store.chunk(place).expect("reading"), None);
    assert!(
        !finished(&store, upload, &A, &form(7), grant(ROOM, "r"), 0),
        "an upload is finished once"
    );
    assert!(
        !store
            .keep_chunk(place, &piece(0, 1, 9), 0, 100)
            .expect("a chunk of a finished upload"),
        "nothing is written to a blob"
    );
    assert!(!store.sweep_blobs(1_000, 9).expect("a sweep"));
    assert_eq!(fills(&store, blob.chunks), [7, 7], "a held blob is kept");
}

/// D2: an upload cut at any chunk leaves nothing once its lease ended and the sweep ran.
pub fn an_upload_past_its_lease_keeps_nothing_and_is_swept(harness: &impl BlobHarness) {
    let store = harness.handle();
    let place = |chunks, index| ChunkPlace { chunks, index };
    for cut in 0..3 {
        let upload = store.stage_blob(ALICE, 100, 10).expect("an upload");
        for index in 0..cut {
            // Each comes past the end the one before found, and moves it.
            let at = 5 + u64::from(index) * 10;
            assert!(store
                .keep_chunk(place(upload, index), &piece(index, 9, 7), at, at + 11)
                .expect("a chunk"));
        }
        let ends = if cut == 0 {
            10
        } else {
            5 + u64::from(cut - 1) * 10 + 11
        };
        assert!(!store.sweep_blobs(ends - 1, 99).expect("a sweep"));
        assert_eq!(
            store.chunks_after(None, 9).expect("the chunks").len(),
            cut as usize,
            "an upload whose lease stands is kept"
        );
        assert!(
            !store
                .keep_chunk(place(upload, cut), &piece(cut, 9, 7), ends, ends + 50)
                .expect("a late chunk"),
            "a chunk past the lease, cut at {cut}"
        );
        assert!(!finished(
            &store,
            upload,
            &A,
            &form(7),
            grant(ALICE, "h"),
            ends
        ));
        swept(&harness.handle(), ends);
        assert_empty(&store);
        assert!(
            !store
                .keep_chunk(place(upload, cut), &piece(cut, 9, 7), 0, 50)
                .expect("a chunk of an upload that is gone"),
            "a number is given once"
        );
    }
}

/// D2: a duplicate is answered as a new blob is, and one blob is kept.
pub fn a_finish_over_a_kept_blob_gives_that_one(harness: &impl BlobHarness) {
    let store = harness.handle();
    let first = kept(&store, &A, 7, ALICE, "h");
    let upload = staged(&store, ROOM, 7, 0);
    assert!(finished(&store, upload, &A, &form(9), grant(ROOM, "r"), 0));
    assert_eq!(held(&store, ROOM, "r"), Some(first.clone()));
    swept(&store, 0);
    assert_eq!(fills(&store, upload), [0_u8; 0], "its chunks are swept");
    assert_eq!(fills(&store, first.chunks), [7, 7]);
    // The one who has it already is given no second grant.
    let again = staged(&store, ALICE, 7, 0);
    assert!(finished(&store, again, &A, &form(7), grant(ALICE, "h"), 0));
    assert!(store.change_grants(&[end(ALICE, "h")]).expect("an end"));
    assert!(store.change_grants(&[end(ROOM, "r")]).expect("an end"));
    swept(&store, 0);
    assert_empty(&store);
}

/// D2 and D5: an upload of a corrupt blob's bytes mends it for all who hold it.
pub fn a_finish_over_a_corrupt_blob_gives_it_the_uploads_chunks(harness: &impl BlobHarness) {
    let store = harness.handle();
    let damaged = kept(&store, &A, 7, ALICE, "h");
    assert!(store.mark_corrupt(damaged.chunks).expect("a mark"));
    assert!(
        held(&harness.handle(), ALICE, "h")
            .expect("the blob")
            .corrupt
    );
    let upload = staged(&store, ROOM, 8, 0);
    assert!(finished(&store, upload, &A, &form(8), grant(ROOM, "r"), 0));
    let mended = HeldBlob {
        address: A,
        size: 8,
        chunks: upload,
        form: form(8),
        corrupt: false,
    };
    for (holder, handle) in [(ALICE, "h"), (ROOM, "r")] {
        assert_eq!(held(&store, holder, handle), Some(mended.clone()));
    }
    assert!(
        !store.mark_corrupt(damaged.chunks).expect("a late mark"),
        "what a reader found of the chunks before says nothing of these"
    );
    swept(&store, 0);
    assert_eq!(fills(&store, damaged.chunks), [0_u8; 0]);
    assert_eq!(fills(&store, mended.chunks), [8, 8]);
    assert!(store
        .change_grants(&[end(ALICE, "h"), end(ROOM, "r")])
        .expect("the ends"));
    assert!(
        !store.mark_corrupt(mended.chunks).expect("a mark"),
        "a blob that is collected is marked no more"
    );
    swept(&store, 0);
    assert_empty(&store);
}

/// D4: a blob is kept while anything holds it, and removed once nothing does.
pub fn a_blob_is_kept_while_any_holder_has_it_and_collected_after_the_last(
    harness: &impl BlobHarness,
) {
    let store = harness.handle();
    let holders: Vec<Holder<'_>> = HolderKind::ALL
        .into_iter()
        .filter(|kind| !kind.is_the_stores())
        .map(|kind| Holder { kind, id: "one" })
        .collect();
    let blob = kept(&store, &A, 7, ALICE, "h");
    let mut given: Vec<GrantChange<'_>> = holders
        .iter()
        .map(|holder| GrantChange::Give {
            address: &A,
            grant: grant(*holder, "h"),
        })
        .collect();
    given.push(end(ALICE, "h"));
    assert!(store.change_grants(&given).expect("the grants"));
    for holder in holders {
        assert!(!store.sweep_blobs(0, 99).expect("a sweep"));
        assert_eq!(held(&store, holder, "h"), Some(blob.clone()));
        assert_eq!(fills(&store, blob.chunks), [7, 7], "held by {holder:?}");
        assert!(store
            .change_grants(&[GrantChange::EndAll { holder }])
            .expect("an end"));
        assert_eq!(held(&store, holder, "h"), None);
        assert!(
            store.change_grants(&[end(holder, "h")]).expect("an end"),
            "a grant that ended ends again as nothing"
        );
    }
    assert!(
        !store
            .change_grants(&[GrantChange::Give {
                address: &A,
                grant: grant(ROOM, "r"),
            }])
            .expect("a grant"),
        "nothing takes a collected blob back"
    );
    swept(&store, 0);
    assert_empty(&store);
}

/// D4: a sweep removes nothing of a blob made meanwhile of the same bytes.
pub fn an_upload_of_a_blob_that_is_being_swept_is_another_blob(harness: &impl BlobHarness) {
    let store = harness.handle();
    // Nothing of the first is swept, one chunk, both.
    for rows in 0..3 {
        let first = kept(&store, &A, 7, ALICE, "h");
        let upload = staged(&store, ROOM, 8, 0);
        assert!(store.change_grants(&[end(ALICE, "h")]).expect("an end"));
        for _ in 0..rows {
            assert!(store.sweep_blobs(0, 1).expect("a sweep"));
        }
        assert_eq!(fills(&store, first.chunks).len(), 2 - rows);
        assert!(finished(&store, upload, &A, &form(8), grant(ROOM, "r"), 0));
        swept(&harness.handle(), 0);
        let second = held(&store, ROOM, "r").expect("the second blob");
        assert_ne!(second.chunks, first.chunks);
        assert_eq!(fills(&store, second.chunks), [8, 8], "{rows} rows swept");
        assert_eq!(fills(&store, first.chunks), [0_u8; 0]);
        assert!(store.change_grants(&[end(ROOM, "r")]).expect("an end"));
        swept(&store, 0);
        assert_empty(&store);
    }
}

/// D3 and D4: what takes over from a grant is given in the write that ends it.
pub fn changes_of_grants_are_one_write(harness: &impl BlobHarness) {
    let store = harness.handle();
    let blob = kept(&store, &A, 7, ALICE, "h");
    let carrier = Holder {
        kind: HolderKind::DelayedSend,
        id: "envelope-1",
    };
    // The one grant ends before the other is given, and the blob is not collected between.
    assert!(store
        .change_grants(&[
            end(ALICE, "h"),
            GrantChange::Give {
                address: &A,
                grant: grant(carrier, "c"),
            },
        ])
        .expect("the changes"));
    assert!(!store.sweep_blobs(0, 9).expect("a sweep"));
    assert_eq!(held(&store, carrier, "c"), Some(blob.clone()));
    assert!(
        !store
            .change_grants(&[
                end(carrier, "c"),
                GrantChange::Give {
                    address: &B,
                    grant: grant(ROOM, "r"),
                },
            ])
            .expect("a grant of no blob"),
        "the store keeps nothing at that address"
    );
    assert_eq!(held(&store, carrier, "c"), Some(blob), "none was written");
    // A handle given for another blob names that one from then on, and the first is collected.
    let other = kept(&store, &B, 8, ROOM, "r");
    assert!(store
        .change_grants(&[GrantChange::Give {
            address: &B,
            grant: grant(carrier, "c"),
        }])
        .expect("a grant"));
    assert_eq!(held(&store, carrier, "c"), Some(other));
    swept(&store, 0);
    assert_eq!(store.blobs_after(None, 9).expect("the blobs").len(), 1);
}

/// D3: what the store keeps under numbers of its own is given its grants by the write that keeps it.
pub fn a_grant_of_the_stores_own_holders_is_given_by_no_caller(harness: &impl BlobHarness) {
    let store = harness.handle();
    let blob = kept(&store, &A, 7, ALICE, "h");
    let stores = HolderKind::ALL
        .into_iter()
        .filter(|kind| kind.is_the_stores());
    for kind in stores {
        let holder = Holder { kind, id: "1" };
        let give = GrantChange::Give {
            address: &A,
            grant: grant(holder, "c"),
        };
        for change in [give, end(holder, "c"), GrantChange::EndAll { holder }] {
            let refused = store.change_grants(&[end(ALICE, "h"), change]);
            assert!(refused.is_err(), "{change:?}");
        }
        assert!(store.stage_blob(holder, 8, 100).is_err(), "{kind:?}");
        let upload = staged(&store, ALICE, 8, 0);
        let finishing = Finishing {
            upload,
            address: &B,
            size: u64::from(PIECE) * 2,
            form: &form(8),
            grant: grant(holder, "c"),
            now_ms: 0,
        };
        assert!(store.finish_blob(&finishing).is_err(), "{kind:?}");
    }
    assert_eq!(held(&store, ALICE, "h"), Some(blob), "none was written");
}

/// The machine the facts of these histories are of.
const MACHINE: &str = "rooms";
const TO_LOBBY: Queue<'static> = Queue {
    sender: "",
    receiver: "lobby",
};

fn fact<'a>(data: &'a [u8], blobs: &'a [Address]) -> Fact<'a> {
    Fact {
        schema: "said",
        revision: 1,
        data: FactData::Bytes(data),
        valid_ms: None,
        actor: None,
        read: &[],
        blobs,
    }
}

fn append<'a>(client: &'a str, blobs: &'a [Address]) -> Append<'a> {
    Append {
        client,
        incarnation: "i",
        sender: None,
        under: None,
        addressed: Addressee::Incarnation,
        envelope: b"an envelope",
        blobs,
    }
}

fn enqueue(blobs: &[Address]) -> Enqueue<'_> {
    Enqueue {
        receiver: "lobby",
        key: "r",
        envelope: FactData::Bytes(b"an envelope"),
        blobs,
    }
}

/// The start of a changelog of `rows`.
fn published<'a>(rows: &'a [Row<'a>]) -> ValueWrite<'a> {
    ValueWrite {
        of: Published {
            value: "pages",
            viewer: "",
        },
        edit: Edit::Start {
            generation: &[1; 16],
            rows,
        },
    }
}

/// The kinds of what holds the blob at `address`.
fn kinds(store: &impl BlobStore, address: &Address) -> Vec<HolderKind> {
    holders_of(store, address)
        .into_iter()
        .map(|place| place.kind)
        .collect()
}

/// D3 and D4: an entry holds what it names from the write that keeps it to the one that deletes it.
/// The grant it takes over from ends in the same write, and the blob is not collected between.
pub fn what_the_store_keeps_holds_the_blobs_it_names<S>(harness: &impl BlobHarness<Store = S>)
where
    S: BlobStore + SessionStore + JournalStore + QueueStore,
{
    let store = harness.handle();
    let lease = store.acquire("k", "a", LATEST_MOMENT, 0).expect("a lease");
    let blob = kept(&store, &A, 7, ALICE, "h");
    // Two of one: an entry that names a blob twice holds one grant of it.
    let (twice, once) = ([A, A], [A]);
    let facts = [fact(b"one", &twice), fact(b"two", &[])];
    let rows = [
        Row::new(b"a", b"1", &twice),
        Row::new(b"b", b"1", &once),
        Row::new(b"c", b"1", &[]),
    ];
    let written = store
        .write(
            "k",
            &Write {
                journal: Some(Journal {
                    machine: MACHINE,
                    facts: &facts,
                }),
                outbox: &[append("phone", &twice), append("phone", &once)],
                queue: &[enqueue(&twice), enqueue(&once)],
                values: &[published(&rows)],
                blobs: &[end(ALICE, "h")],
                ..Write::put(b"one", None, 0, lease.fence)
            },
        )
        .expect("the write");
    let all = [
        HolderKind::JournalEntry,
        HolderKind::OutboxEnvelope,
        HolderKind::OutboxEnvelope,
        HolderKind::SessionEnvelope,
        HolderKind::SessionEnvelope,
        HolderKind::ChangelogRow,
        HolderKind::ChangelogRow,
    ];
    assert_eq!(kinds(&store, &A), all);
    assert!(!store.sweep_blobs(0, 99).expect("a sweep"));
    assert_eq!(fills(&store, blob.chunks), [7, 7]);

    // The entry of the journal is asked for by its position and the address its data names.
    let position = store.after(0, 1).expect("the journal").entries[0].position;
    let entry = journal_entry(position);
    let of_entry = Holder {
        kind: HolderKind::JournalEntry,
        id: &entry,
    };
    assert_eq!(held(&store, of_entry, &named_by(&A)), Some(blob.clone()));
    assert_eq!(held(&store, of_entry, &named_by(&B)), None);
    let next = journal_entry(position + 1);
    let of_next = Holder {
        id: &next,
        ..of_entry
    };
    assert_eq!(held(&store, of_next, &named_by(&A)), None);
    assert_eq!(store.blob_grants_of(of_entry).expect("its grants").len(), 1);

    // Each is ended with what it was for, and with no other.
    let acknowledge = |through| {
        let batch = [Batched::Acknowledge {
            client: "phone",
            incarnation: "i",
            through,
            now_ms: 1,
        }];
        let decided = store.write_many(&batch).expect("a batch");
        assert!(matches!(decided[..], [Ok(Committed::Acknowledged(1))]));
    };
    acknowledge(1);
    assert_eq!(kinds(&store, &A), [&all[..1], &all[2..]].concat());
    store.keep_queue_read(TO_LOBBY, 1).expect("a mark");
    assert_eq!(
        kinds(&store, &A),
        [&all[..1], &all[2..3], &all[4..]].concat()
    );
    store.expire("phone", 9, 9).expect("an expiry");
    store.keep_queue_read(TO_LOBBY, 2).expect("a mark");
    assert_eq!(kinds(&store, &A), [&all[..1], &all[5..]].concat());
    store
        .write("k", &Write::delete(written.version, lease.fence))
        .expect("the session's end");
    assert_eq!(
        kinds(&store, &A),
        all[..1],
        "the journal keeps what it says"
    );

    // What is said outside a session's write holds alike.
    kept(&store, &B, 8, ROOM, "r");
    let of_b = [B];
    store
        .append(&[append("tablet", &of_b)], 1)
        .expect("an append");
    for _ in 0..2 {
        store
            .observe("feed", "one", b"1", &fact(b"seen", &of_b), 1)
            .expect("an observation");
    }
    assert!(store
        .change_grants(&[end(ROOM, "r")])
        .expect("the end of the room's"));
    assert_eq!(
        kinds(&store, &B),
        [HolderKind::JournalEntry, HolderKind::OutboxEnvelope],
        "a repeated observation is no entry of its own"
    );
    assert_eq!(store.acknowledge("tablet", "i", 1, 1).expect("one"), 1);
    assert_eq!(kinds(&store, &B), [HolderKind::JournalEntry]);
}

/// D3: the grants of a session change in the write that keeps its state.
pub fn a_sessions_grants_change_with_its_state_or_not_at_all<S>(
    harness: &impl BlobHarness<Store = S>,
) where
    S: BlobStore + SessionStore,
{
    let store = harness.handle();
    let lease = store.acquire("k", "a", LATEST_MOMENT, 0).expect("a lease");
    let of_a = kept(&store, &A, 7, ALICE, "h");
    kept(&store, &B, 8, ALICE, "i");
    let give = |address| GrantChange::Give {
        address,
        grant: grant(ROOM, "r"),
    };
    let first = store
        .write(
            "k",
            &Write {
                blobs: &[give(&A), end(ALICE, "h")],
                ..Write::put(b"one", None, 0, lease.fence)
            },
        )
        .expect("the write")
        .version;
    assert_eq!(held(&store, ROOM, "r"), Some(of_a.clone()));
    assert_eq!(held(&store, ALICE, "h"), None);

    for (expected, fence) in [(0, lease.fence), (first, lease.fence + 1)] {
        let refused = store.write(
            "k",
            &Write {
                blobs: &[end(ROOM, "r"), give(&B)],
                ..Write::put(b"stale", None, expected, fence)
            },
        );
        assert!(matches!(refused, Err(WriteError::Conflict(_))));
        assert_eq!(held(&store, ROOM, "r"), Some(of_a.clone()));
    }
    store
        .write(
            "k",
            &Write {
                blobs: &[GrantChange::EndAll { holder: ROOM }],
                ..Write::delete(first, lease.fence)
            },
        )
        .expect("the session's end");
    assert_eq!(held(&store, ROOM, "r"), None);
    swept(&store, 0);
    assert_eq!(fills(&store, of_a.chunks), [0_u8; 0]);
}

/// D4: a write that names a blob collected since its address was read keeps nothing.
pub fn a_write_that_names_a_collected_blob_is_refused_whole<S>(
    harness: &impl BlobHarness<Store = S>,
) where
    S: BlobStore + SessionStore + JournalStore + QueueStore,
{
    let store = harness.handle();
    let lease = store.acquire("k", "a", LATEST_MOMENT, 0).expect("a lease");
    kept(&store, &A, 7, ALICE, "h");
    kept(&store, &B, 8, ALICE, "i");
    let both = [A, B];
    let facts = [fact(b"one", &both)];
    let rows = [Row::new(b"a", b"1", &both)];
    let values = [published(&rows)];
    let observed = [Observed {
        name: "feed",
        origin: "one",
        version: b"1",
        fact: facts[0],
    }];
    let (outbox, queue) = ([append("phone", &both)], [enqueue(&both)]);
    let given = [GrantChange::Give {
        address: &B,
        grant: grant(ROOM, "r"),
    }];
    let alone = Write::put(b"one", None, 0, lease.fence);
    let writes = [
        Write {
            journal: Some(Journal {
                machine: MACHINE,
                facts: &facts,
            }),
            ..alone
        },
        Write {
            observed: &observed,
            ..alone
        },
        Write {
            outbox: &outbox,
            ..alone
        },
        Write {
            queue: &queue,
            ..alone
        },
        Write {
            values: &values,
            ..alone
        },
        Write {
            blobs: &given,
            ..alone
        },
    ];
    // The last grant of `B` ends in an item before the ones that name it.
    let ends = store
        .acquire("ends", "a", LATEST_MOMENT, 0)
        .expect("another");
    let last = [end(ALICE, "i")];
    let mut batch = vec![Batched::Write {
        key: "ends",
        write: Write {
            blobs: &last,
            ..Write::put(b"", None, 0, ends.fence)
        },
    }];
    batch.extend(writes.map(|write| Batched::Write { key: "k", write }));
    let decided = store.write_many(&batch).expect("the batch");
    assert!(matches!(decided[0], Ok(Committed::Written(_))));
    for (at, item) in decided.iter().enumerate().skip(1) {
        assert!(
            matches!(item, Err(WriteError::Conflict(Conflict::Collected))),
            "{at}: {item:?}"
        );
    }
    for write in writes {
        let refused = store.write("k", &write);
        assert!(
            matches!(refused, Err(WriteError::Conflict(Conflict::Collected))),
            "{refused:?}"
        );
    }
    assert!(store.append(&outbox, 0).is_err());
    assert!(store.observe("feed", "one", b"1", &facts[0], 0).is_err());
    assert_eq!(kinds(&store, &A), [HolderKind::Client], "none was written");
    assert_eq!(store.get("k").expect("a read"), None);
    assert!(store.after(0, 9).expect("the journal").entries.is_empty());
    assert_eq!(store.outbox("phone").expect("a read"), None);
    assert_eq!(store.queue_depth(TO_LOBBY).expect("a depth"), 0);
}

/// D3: a handle says nothing to one it was not given to.
pub fn a_grant_is_its_holders_alone(harness: &impl BlobHarness) {
    let store = harness.handle();
    kept(&store, &A, 7, ALICE, "h");
    for (holder, handle) in [
        (ROOM, "h"),
        (ALICE, "r"),
        (ALICE, ""),
        (
            Holder {
                kind: HolderKind::Session,
                id: ALICE.id,
            },
            "h",
        ),
        (
            Holder {
                kind: HolderKind::Client,
                id: "phone/alic",
            },
            "h",
        ),
    ] {
        assert_eq!(held(&store, holder, handle), None, "{holder:?} {handle:?}");
        assert!(store.change_grants(&[end(holder, handle)]).expect("an end"));
    }
    for holder in [
        ROOM,
        Holder {
            kind: HolderKind::Client,
            id: "phone/alic",
        },
    ] {
        assert!(store
            .change_grants(&[GrantChange::EndAll { holder }])
            .expect("an end"));
    }
    assert!(held(&store, ALICE, "h").is_some(), "nobody else ended it");
}

/// D4: what a client holds ends with its membership, in the write that removes the member, and
/// nobody else's of its blob does. Red if an instance that joins again is charged for what the one
/// before it held, or if a blob nobody can ask for stays until a lease of days runs out.
pub fn the_end_of_a_membership_ends_the_grants_of_its_client<S>(
    harness: &impl BlobHarness<Store = S>,
) where
    S: BlobStore + MembershipStore,
{
    const TERMS: Terms = Terms {
        lease_ms: 1_000,
        provisional_ms: 1_000,
        max_members: 2,
        proof_required: false,
    };
    const BOB: Holder<'static> = Holder {
        kind: HolderKind::Client,
        id: "phone/bob",
    };
    let store = harness.handle();
    for (holder, now_ms) in [(ALICE, 0), (BOB, 500)] {
        let offered = store
            .offer(holder.id, "n", TERMS.provisional_ms, now_ms)
            .expect("a join");
        store
            .admit(holder.id, offered.incarnation, 1, TERMS, now_ms)
            .expect("a member");
    }
    let of_a = kept(&store, &A, 7, ALICE, "h");
    let of_b = kept(&store, &B, 8, ALICE, "i");
    // A session of the client's name is another holder.
    let namesake = Holder {
        kind: HolderKind::Session,
        ..ALICE
    };
    let given = [(BOB, "b"), (namesake, "s")].map(|(holder, handle)| GrantChange::Give {
        address: &B,
        grant: grant(holder, handle),
    });
    assert!(store
        .change_grants(&given)
        .expect("the grants of two others"));

    let ended = store.end_expired(1_000, 9).expect("a sweep");
    assert_eq!(ended.len(), 1, "{ended:?}");
    let other = harness.handle();
    assert_eq!(held(&other, ALICE, "h"), None);
    assert_eq!(held(&other, ALICE, "i"), None);
    assert_eq!(held(&other, BOB, "b"), Some(of_b.clone()));
    assert_eq!(kinds(&other, &B), [HolderKind::Session, HolderKind::Client]);
    swept(&store, 0);
    assert_eq!(fills(&store, of_a.chunks), [0_u8; 0], "nobody has it");
    assert_eq!(fills(&store, of_b.chunks), [8, 8]);
}

/// D4: a client's grant is leased.
pub fn a_leased_grant_ends_by_itself_and_is_renewed_by_giving_it_again(harness: &impl BlobHarness) {
    let store = harness.handle();
    let until = |until_ms| Grant {
        until_ms,
        ..grant(ALICE, "h")
    };
    let give = |until_ms| {
        store
            .change_grants(&[GrantChange::Give {
                address: &A,
                grant: until(until_ms),
            }])
            .expect("a grant")
    };
    let stands = |now_ms| {
        harness
            .handle()
            .held_blob(ALICE, "h", now_ms)
            .expect("reading a grant")
            .is_some()
    };
    let upload = staged(&store, ALICE, 7, 0);
    assert!(finished(&store, upload, &A, &form(7), until(Some(100)), 0));
    assert!(stands(99) && !stands(100));
    assert!(give(Some(200)) && give(Some(150)), "a renewal");
    assert!(stands(199) && !stands(200), "the later of the two ends");
    assert!(!store.sweep_blobs(199, 9).expect("a sweep"));
    assert_eq!(
        store.blob_usage(ALICE, 200).expect("its usage"),
        BlobUsage::default(),
        "what ended is not charged, swept or not"
    );
    swept(&store, 200);
    assert_empty(&store);
}

/// D4 and D8: a client that names a blob has its lease begun again, by whoever serves it, and who the
/// blob was uploaded for stays said. Red if a renewal writes nobody over them, shortens what stands,
/// gives an end to a grant that has none, or leaves out a client that has no grant yet.
pub fn a_lease_moves_the_end_of_a_grant_and_nothing_else(harness: &impl BlobHarness) {
    let store = harness.handle();
    let by = Actor {
        instance: "phone/alice",
        issuer: "https://id.example",
        subject: "alice",
        proved_ms: 50,
        method: "pwd",
    };
    let lease = |address, holder, handle, until_ms| {
        store
            .change_grants(&[GrantChange::Lease {
                address,
                holder,
                handle,
                until_ms,
                sealed: b"lease",
            }])
            .expect("a lease")
    };
    let row = |holder: Holder<'_>, handle: &str| {
        let place = GrantPlace {
            kind: holder.kind,
            holder: holder.id.to_string(),
            handle: handle.to_string(),
        };
        let row = harness.handle().blob_grant(&place).expect("a read")?;
        Some((row.address, row.until_ms, row.by, row.sealed))
    };
    let upload = staged(&store, ALICE, 7, 0);
    let uploaded = Grant {
        until_ms: Some(100),
        by: Some(by),
        sealed: b"upload",
        ..grant(ALICE, "h")
    };
    assert!(finished(&store, upload, &A, &form(7), uploaded, 0));
    for (until_ms, ends) in [(200, 200), (150, 200), (300, 300)] {
        assert!(lease(&A, ALICE, "h", until_ms));
        let held = Some((A, Some(ends), Some(by.to_name()), b"upload".to_vec()));
        assert_eq!(row(ALICE, "h"), held, "the later end, and nothing else");
    }

    let bob = Holder {
        id: "phone/bob",
        ..ALICE
    };
    assert!(lease(&A, bob, "b", 250));
    let given = Some((A, Some(250), None, b"lease".to_vec()));
    assert_eq!(row(bob, "b"), given, "one that had none");

    assert!(store
        .change_grants(&[GrantChange::Give {
            address: &A,
            grant: grant(ROOM, "r"),
        }])
        .expect("a grant"));
    assert!(lease(&A, ROOM, "r", 250));
    assert_eq!(row(ROOM, "r"), Some((A, None, None, Vec::new())));

    assert!(!lease(&B, ALICE, "other", 250), "of a blob nobody keeps");
    assert_eq!(row(ALICE, "other"), None);
    for holder in [ALICE, bob, ROOM] {
        assert!(store
            .change_grants(&[GrantChange::EndAll { holder }])
            .expect("the end of its grants"));
    }
    swept(&store, 0);
    assert_empty(&store);
}

/// D7: a holder is charged for what it holds, and learns from it nothing of anybody else.
pub fn a_holder_is_charged_whole_for_what_it_holds(harness: &impl BlobHarness) {
    let store = harness.handle();
    kept(&store, &A, 7, ALICE, "a");
    kept(&store, &A, 7, ROOM, "r");
    kept(&store, &B, 8, ROOM, "s");
    // Twice the same is once.
    kept(&store, &B, 8, ROOM, "s");
    let of = |holder, now_ms| store.blob_usage(holder, now_ms).expect("a usage");
    let holds = |blobs| BlobUsage {
        blobs,
        bytes: blobs * 8,
        ..BlobUsage::default()
    };
    assert_eq!(of(ALICE, 0), holds(1));
    assert_eq!(of(ROOM, 0), holds(2));
    let other_kind = Holder {
        kind: HolderKind::Client,
        id: ROOM.id,
    };
    assert_eq!(of(other_kind, 0), BlobUsage::default());
    store.stage_blob(ALICE, 1_000, 50).expect("an upload");
    store.stage_blob(ALICE, 1, 60).expect("an upload");
    assert_eq!(
        of(ALICE, 49),
        BlobUsage {
            uploads: 2,
            staged: 1_001,
            ..holds(1)
        }
    );
    assert_eq!(
        of(ALICE, 50),
        BlobUsage {
            uploads: 1,
            staged: 1,
            ..holds(1)
        }
    );
}

/// ADR 0109, D8: a re-seal pass lists every row and replaces it only over what it read.
pub fn a_row_is_sealed_again_only_from_what_it_holds(harness: &impl BlobHarness) {
    let store = harness.handle();
    let blob = kept(&store, &A, 7, ALICE, "h");
    let by = Actor {
        instance: "phone/alice",
        issuer: "https://id.example",
        subject: "alice",
        proved_ms: 50,
        method: "pwd",
    };
    assert!(store
        .change_grants(&[GrantChange::Give {
            address: &A,
            grant: Grant {
                by: Some(by),
                sealed: b"beside",
                until_ms: Some(900),
                ..grant(ROOM, "r")
            },
        }])
        .expect("a grant"));
    let second = kept(&store, &B, 8, ROOM, "s");
    // The blobs.
    let rows = store.blobs_after(None, 9).expect("the blobs");
    assert_eq!(rows.len(), 2);
    let mut after = None;
    for row in &rows {
        assert_eq!(
            store.blobs_after(after, 1).expect("a page"),
            std::slice::from_ref(row)
        );
        after = Some(row.blob);
    }
    assert_eq!(store.blobs_after(after, 1).expect("a page"), []);
    let of_a = rows.iter().find(|row| row.address == A).expect("the blob");
    assert_eq!(
        (of_a.size, of_a.chunks, &of_a.form),
        (8, blob.chunks, &form(7))
    );
    let sealed = BlobForm::Sealed(b"record".to_vec());
    for (held, written) in [(&form(9), false), (&form(7), true), (&form(7), false)] {
        assert_eq!(
            store
                .reseal_blob(of_a.blob, held, &sealed)
                .expect("a reseal"),
            written
        );
    }
    assert!(store
        .reseal_blob(of_a.blob, &sealed, &sealed)
        .expect("a reseal"));
    assert_eq!(held(&store, ALICE, "h").expect("the blob").form, sealed);
    // The chunks.
    let mut places = Vec::new();
    while let Some(place) = store
        .chunks_after(places.last().copied(), 1)
        .expect("a page")
        .first()
    {
        places.push(*place);
    }
    let expected: Vec<ChunkPlace> = [blob.chunks, second.chunks]
        .into_iter()
        .flat_map(|chunks| (0..2).map(move |index| ChunkPlace { chunks, index }))
        .collect();
    assert_eq!(places, expected);
    let again = Chunk {
        last: false,
        digest: b"sealed digest".to_vec(),
        bytes: b"sealed bytes".to_vec(),
    };
    let first = piece(0, 2, 7);
    for other in [
        Chunk {
            bytes: b"other".to_vec(),
            ..first.clone()
        },
        Chunk {
            digest: b"other".to_vec(),
            ..first.clone()
        },
        Chunk {
            last: true,
            ..first.clone()
        },
    ] {
        assert!(!store
            .reseal_chunk(places[0], &other, &again)
            .expect("a reseal"));
    }
    assert!(store
        .reseal_chunk(places[0], &first, &again)
        .expect("a reseal"));
    assert_eq!(
        store.chunk(places[0]).expect("reading"),
        Some(again),
        "the whole chunk is replaced"
    );
    // The grants.
    let grants = store.blob_grants_after(None, 9).expect("the grants");
    let mut after: Option<GrantPlace> = None;
    for row in &grants {
        assert_eq!(
            store.blob_grants_after(after.as_ref(), 1).expect("a page"),
            std::slice::from_ref(row)
        );
        let found = store.blob_grant(&row.place).expect("a read");
        assert_eq!(found.as_ref(), Some(row));
        after = Some(row.place.clone());
    }
    let none = GrantPlace {
        kind: ALICE.kind,
        holder: ROOM.id.to_string(),
        handle: "r".to_string(),
    };
    assert_eq!(store.blob_grant(&none).expect("a read"), None);
    assert_eq!(grants.len(), 3);
    let of_room = grants
        .iter()
        .find(|row| row.place.handle == "r")
        .expect("the room's grant");
    assert_eq!(of_room.address, A);
    assert_eq!(of_room.until_ms, Some(900));
    assert_eq!(of_room.by, Some(by.to_name()));
    for (held, written) in [
        (&b"other"[..], false),
        (b"beside", true),
        (b"beside", false),
    ] {
        assert_eq!(
            store
                .reseal_blob_grant(&of_room.place, held, b"again")
                .expect("a reseal"),
            written
        );
    }
    let grants = store.blob_grants_after(None, 9).expect("the grants");
    assert!(grants
        .iter()
        .any(|row| row.sealed == b"again" && row.until_ms == Some(900)));
}

/// D2: whatever write is the last before a stop, no grant names a blob whose chunks are not there.
pub fn every_step_is_kept_by_another_handle(harness: &impl BlobHarness) {
    let whole = |at: &str| {
        let store = harness.handle();
        let blobs = store.blobs_after(None, 99).expect("the blobs");
        for row in store.blob_grants_after(None, 99).expect("the grants") {
            let holder = Holder {
                kind: row.place.kind,
                id: &row.place.holder,
            };
            let named = held(&store, holder, &row.place.handle)
                .unwrap_or_else(|| panic!("a grant of no blob {at}"));
            assert!(
                blobs.iter().any(|blob| blob.chunks == named.chunks),
                "a blob that is not listed {at}"
            );
            let digests = store.chunk_digests(named.chunks).expect("the digests");
            assert!(
                digests.len() == 2 && digests[1].last,
                "a blob without its chunks {at}"
            );
        }
    };
    let first = staged(&harness.handle(), ALICE, 7, 0);
    whole("before the finish");
    assert!(finished(
        &harness.handle(),
        first,
        &A,
        &form(7),
        grant(ALICE, "h"),
        0
    ));
    whole("after the finish");
    assert!(harness.handle().mark_corrupt(first).expect("a mark"));
    let second = staged(&harness.handle(), ROOM, 8, 0);
    assert!(finished(
        &harness.handle(),
        second,
        &A,
        &form(8),
        grant(ROOM, "r"),
        0
    ));
    whole("after the repair");
    while harness.handle().sweep_blobs(0, 1).expect("a sweep") {
        whole("while the damaged chunks are swept");
    }
    assert!(harness
        .handle()
        .change_grants(&[end(ALICE, "h"), end(ROOM, "r")])
        .expect("the ends"));
    let third = staged(&harness.handle(), ROOM, 9, 0);
    assert!(harness.handle().sweep_blobs(0, 1).expect("a sweep"));
    assert!(finished(
        &harness.handle(),
        third,
        &A,
        &form(9),
        grant(ROOM, "r"),
        0
    ));
    whole("after an upload of what is being swept");
    while harness.handle().sweep_blobs(0, 1).expect("a sweep") {
        whole("while the first blob is swept");
    }
    assert_eq!(fills(&harness.handle(), third), [9, 9]);
}
