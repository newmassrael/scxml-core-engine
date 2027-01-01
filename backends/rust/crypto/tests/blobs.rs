// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Blobs as a host writes and reads them (ADR 0153): each claim of the record's third step, over the
//! stores a server keeps blobs in. Every store is given through [`Watched`], the medium under it,
//! where a test changes what is kept as somebody with the file could.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;

use sce_rust_crypto::blobs::{
    BlobError, BlobReader, Blobs, Declared, HandleKey, Leases, Reference, HANDLE_KEY_ID,
};
use sce_rust_crypto::keyring::Keyring;
use sce_rust_crypto::random::{ScriptedRandom, SystemRandom};
use sce_rust_crypto::sealed::{Resealed, Sealed, SealingKey, SealingKeys};
use sce_rust_crypto::wrap::KeyEncryptionKey;
use sce_rust_session_store::blob::{
    BlobHandles, Chunk, ChunkDigest, ChunkPlace, Finishing, Grant, GrantChange, GrantPlace,
    GrantRow, Holder, HolderKind, CHUNK_BYTES, MAX_BYTES,
};
use sce_rust_session_store::{
    Actor, Address, BlobForm, BlobRow, BlobStore, BlobUsage, Failure, HeldBlob, MemoryKeys,
    MemoryStore, SqliteStore,
};
use sha2::{Digest as _, Sha256};

const ALICE: Holder<'static> = Holder {
    kind: HolderKind::Session,
    id: "alice",
};
const BOB: Holder<'static> = Holder {
    kind: HolderKind::Session,
    id: "bob",
};
const LEASES: Leases = Leases {
    upload_ms: 100,
    grant_ms: 50,
};

/// A directory of its own for a test's database, removed when the test ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static MADE: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "sce-crypto-blobs-{}-{}",
            std::process::id(),
            MADE.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch directory");
        Self(dir)
    }

    fn database(&self) -> PathBuf {
        self.0.join("blobs.db")
    }

    /// Every byte of every file in the directory: the database, its log and its index.
    fn every_byte(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        for entry in std::fs::read_dir(&self.0).expect("the scratch directory") {
            bytes.extend(std::fs::read(entry.expect("an entry").path()).expect("a file"));
        }
        bytes
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// What keeps the rows: every [`Watched`] of one medium is a handle of its own on them.
enum Medium {
    Memory(MemoryStore),
    File(Scratch),
}

impl Medium {
    fn in_memory() -> Self {
        Self::Memory(MemoryStore::new())
    }

    fn in_a_file() -> Self {
        Self::File(Scratch::new())
    }

    fn open(&self) -> Watched {
        let inner: Box<dyn BlobStore> = match self {
            Self::Memory(store) => Box::new(store.clone()),
            Self::File(scratch) => {
                Box::new(SqliteStore::open(scratch.database()).expect("opening the store"))
            }
        };
        Watched {
            inner,
            gone: Mutex::new(BTreeSet::new()),
            largest: AtomicUsize::new(0),
        }
    }
}

/// A store whose medium can lose a chunk, and which knows the largest buffer it was given.
struct Watched {
    inner: Box<dyn BlobStore>,
    gone: Mutex<BTreeSet<ChunkPlace>>,
    largest: AtomicUsize,
}

impl Watched {
    /// Lose the chunk at `place`, as a medium that drops it would.
    fn lose(&self, place: ChunkPlace) {
        self.gone.lock().expect("the lost chunks").insert(place);
    }

    fn lost(&self, place: ChunkPlace) -> bool {
        self.gone.lock().expect("the lost chunks").contains(&place)
    }

    /// Every place a chunk is kept at.
    fn places(&self) -> Vec<ChunkPlace> {
        self.chunks_after(None, usize::MAX).expect("the chunks")
    }

    /// The places of the chunks kept under `chunks`.
    fn chunks_of(&self, chunks: u64) -> Vec<ChunkPlace> {
        let mut places = self.places();
        places.retain(|place| place.chunks == chunks);
        places
    }

    /// Put `change` of what is kept at `place` there, past every check.
    fn change(&self, place: ChunkPlace, change: impl FnOnce(&mut Chunk)) {
        let held = self.chunk(place).expect("a read").expect("a chunk");
        let mut changed = held.clone();
        change(&mut changed);
        assert!(self
            .reseal_chunk(place, &held, &changed)
            .expect("the change"));
    }
}

impl BlobStore for Watched {
    fn stage_blob(&self, holder: Holder<'_>, bound: u64, until_ms: u64) -> Result<u64, Failure> {
        self.inner.stage_blob(holder, bound, until_ms)
    }

    fn keep_chunk(
        &self,
        place: ChunkPlace,
        chunk: &Chunk,
        now_ms: u64,
        until_ms: u64,
    ) -> Result<bool, Failure> {
        self.largest
            .fetch_max(chunk.bytes.capacity(), Ordering::Relaxed);
        self.inner.keep_chunk(place, chunk, now_ms, until_ms)
    }

    fn finish_blob(&self, finishing: &Finishing<'_>) -> Result<bool, Failure> {
        self.inner.finish_blob(finishing)
    }

    fn change_grants(&self, changes: &[GrantChange<'_>]) -> Result<bool, Failure> {
        self.inner.change_grants(changes)
    }

    fn held_blob(
        &self,
        holder: Holder<'_>,
        handle: &str,
        now_ms: u64,
    ) -> Result<Option<HeldBlob>, Failure> {
        self.inner.held_blob(holder, handle, now_ms)
    }

    fn blob_usage(&self, holder: Holder<'_>, now_ms: u64) -> Result<BlobUsage, Failure> {
        self.inner.blob_usage(holder, now_ms)
    }

    fn chunk_digests(&self, chunks: u64) -> Result<Vec<ChunkDigest>, Failure> {
        let mut digests = self.inner.chunk_digests(chunks)?;
        digests.retain(|kept| {
            !self.lost(ChunkPlace {
                chunks,
                index: kept.index,
            })
        });
        Ok(digests)
    }

    fn chunk(&self, place: ChunkPlace) -> Result<Option<Chunk>, Failure> {
        if self.lost(place) {
            return Ok(None);
        }
        self.inner.chunk(place)
    }

    fn mark_corrupt(&self, chunks: u64) -> Result<bool, Failure> {
        self.inner.mark_corrupt(chunks)
    }

    fn sweep_blobs(&self, now_ms: u64, limit: usize) -> Result<bool, Failure> {
        self.inner.sweep_blobs(now_ms, limit)
    }

    fn blobs_after(&self, after: Option<u64>, limit: usize) -> Result<Vec<BlobRow>, Failure> {
        self.inner.blobs_after(after, limit)
    }

    fn reseal_blob(&self, blob: u64, held: &BlobForm, sealed: &BlobForm) -> Result<bool, Failure> {
        self.inner.reseal_blob(blob, held, sealed)
    }

    fn chunks_after(
        &self,
        after: Option<ChunkPlace>,
        limit: usize,
    ) -> Result<Vec<ChunkPlace>, Failure> {
        self.inner.chunks_after(after, limit)
    }

    fn reseal_chunk(
        &self,
        place: ChunkPlace,
        held: &Chunk,
        sealed: &Chunk,
    ) -> Result<bool, Failure> {
        self.inner.reseal_chunk(place, held, sealed)
    }

    fn blob_grants_after(
        &self,
        after: Option<&GrantPlace>,
        limit: usize,
    ) -> Result<Vec<GrantRow>, Failure> {
        self.inner.blob_grants_after(after, limit)
    }

    fn blob_grant(&self, place: &GrantPlace) -> Result<Option<GrantRow>, Failure> {
        self.inner.blob_grant(place)
    }

    fn blob_grants_of(&self, holder: Holder<'_>) -> Result<Vec<GrantRow>, Failure> {
        self.inner.blob_grants_of(holder)
    }

    fn reseal_blob_grant(
        &self,
        place: &GrantPlace,
        held: &[u8],
        sealed: &[u8],
    ) -> Result<bool, Failure> {
        self.inner.reseal_blob_grant(place, held, sealed)
    }
}

/// A kind of store a server keeps blobs in.
trait Bench {
    type Store: BlobStore;

    /// Another handle on the one store, as a process started again has.
    fn blobs(&self) -> Blobs<Self::Store>;

    /// The medium under the store of `blobs`.
    fn medium(blobs: &Blobs<Self::Store>) -> &Watched;
}

/// Blobs in the clear.
struct Plain(Medium);

impl Bench for Plain {
    type Store = Watched;

    fn blobs(&self) -> Blobs<Watched> {
        Blobs::new(self.0.open(), HandleKey::new([1; 32]), LEASES)
    }

    fn medium(blobs: &Blobs<Watched>) -> &Watched {
        blobs.store()
    }
}

/// The id and the key of the sealing key every sealed store begins with.
const SEALING: (&str, [u8; 32]) = ("sealing:01", [0x31; 32]);

/// The keys of a store that seals under the first of `held`, each with a digest key of its own.
fn sealing_keys(held: &[(&str, [u8; 32])]) -> SealingKeys {
    SealingKeys::new(
        [0x30; 32],
        held[0].0,
        held.iter()
            .map(|(id, key)| (id.to_string(), SealingKey::new(*key, key.map(|byte| !byte)))),
    )
    .expect("the active key is one of the keys held")
}

/// Blobs in a store that seals what it keeps: the medium is under the seal, and what a test changes
/// there is the records.
struct UnderSeal(Medium);

impl UnderSeal {
    /// The store as a process given `keys` has it.
    fn given(&self, keys: SealingKeys) -> Blobs<Sealed<Watched>> {
        let sealed = Sealed::new(self.0.open(), keys);
        Blobs::new(sealed, HandleKey::new([1; 32]), LEASES)
    }
}

impl Bench for UnderSeal {
    type Store = Sealed<Watched>;

    fn blobs(&self) -> Blobs<Sealed<Watched>> {
        self.given(sealing_keys(&[SEALING]))
    }

    fn medium(blobs: &Blobs<Sealed<Watched>>) -> &Watched {
        blobs.store().inner()
    }
}

/// Run each of the tests over every kind of store.
macro_rules! on_each_store {
    ($($test:ident),+ $(,)?) => {
        $(
            mod $test {
                use super::{Medium, Plain, UnderSeal};

                #[test]
                fn in_memory() {
                    super::$test(&Plain(Medium::in_memory()));
                }

                #[test]
                fn in_a_file() {
                    super::$test(&Plain(Medium::in_a_file()));
                }

                #[test]
                fn sealed_in_memory() {
                    super::$test(&UnderSeal(Medium::in_memory()));
                }

                #[test]
                fn sealed_in_a_file() {
                    super::$test(&UnderSeal(Medium::in_a_file()));
                }
            }
        )+
    };
}

on_each_store!(
    a_torn_upload_leaves_nothing,
    an_upload_is_held_to_its_bound_and_to_what_was_declared,
    a_changed_byte_is_never_handed_on,
    a_blob_that_lost_a_chunk_is_corrupt,
    a_corrupt_blob_is_repaired_by_an_upload_of_its_bytes,
    a_reader_goes_on_in_a_blob_repaired_under_it,
    collection_removes_only_what_nothing_references,
    a_put_while_the_same_bytes_are_swept_is_another_blob,
    a_duplicate_is_answered_and_charged_as_a_new_blob,
    a_range_is_the_bytes_asked_for,
    a_handle_is_its_holders_alone,
);

/// `length` bytes of the stream `seed` names, the same each time.
fn stream(seed: u64, length: usize) -> Vec<u8> {
    let mut source = Source(seed);
    let mut bytes = vec![0; length];
    source.fill(&mut bytes);
    bytes
}

/// A stream of bytes made of its seed (xorshift64).
struct Source(u64);

impl Source {
    fn fill(&mut self, out: &mut [u8]) {
        for piece in out.chunks_mut(8) {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            piece.copy_from_slice(&self.0.to_le_bytes()[..piece.len()]);
        }
    }
}

/// Two full chunks and a short one.
const THREE_CHUNKS: usize = 2 * CHUNK_BYTES + 5;

fn digest(bytes: &[u8]) -> Address {
    Sha256::digest(bytes).into()
}

/// Upload `bytes` for `holder` in pieces that end at no chunk's end.
fn put<S: BlobStore>(blobs: &Blobs<S>, holder: Holder<'_>, bytes: &[u8], now_ms: u64) -> Reference {
    let mut upload = blobs.upload(holder, MAX_BYTES, now_ms).expect("an upload");
    for piece in bytes.chunks(300_007) {
        upload.write(piece, now_ms).expect("a write");
    }
    upload
        .finish(Declared::default(), None, now_ms)
        .expect("the finish")
}

/// What is left of `reader`, and how it ended.
fn drain<S: BlobStore>(reader: &mut BlobReader<'_, S>) -> (Vec<u8>, Result<(), BlobError>) {
    let mut bytes = Vec::new();
    loop {
        match reader.next_chunk() {
            Ok(Some(piece)) => bytes.extend_from_slice(&piece),
            Ok(None) => return (bytes, Ok(())),
            Err(error) => return (bytes, Err(error)),
        }
    }
}

/// Every byte `holder` has under `handle`.
fn read<S: BlobStore>(
    blobs: &Blobs<S>,
    holder: Holder<'_>,
    handle: &str,
) -> Result<Vec<u8>, BlobError> {
    let (bytes, ended) = drain(&mut blobs.open(holder, handle, 0)?);
    ended.map(|()| bytes)
}

fn sweep<S: BlobStore>(blobs: &Blobs<S>, now_ms: u64) {
    while blobs.sweep(now_ms, 2).expect("a sweep") {}
}

/// The number the chunks of the one blob of `medium` are kept under.
fn only_chunks(medium: &Watched) -> u64 {
    let rows = medium.blobs_after(None, 9).expect("the blobs");
    assert_eq!(rows.len(), 1);
    rows[0].chunks
}

fn place(chunks: u64, index: u32) -> ChunkPlace {
    ChunkPlace { chunks, index }
}

/// D2: an upload dropped at a chunk's end, inside one, or before its first byte is no blob to
/// anybody, in this process or the next, and once its lease ended and the store was swept nothing of
/// it is left. Red if a chunk is readable before the finish, or outlives the lease.
fn a_torn_upload_leaves_nothing<B: Bench>(bench: &B) {
    let bytes = stream(1, THREE_CHUNKS);
    let blobs = bench.blobs();
    let cuts = [
        0,
        1,
        CHUNK_BYTES,
        CHUNK_BYTES + 1,
        2 * CHUNK_BYTES,
        THREE_CHUNKS,
    ];
    for cut in cuts {
        let mut upload = blobs.upload(ALICE, MAX_BYTES, 0).expect("an upload");
        upload.write(&bytes[..cut], 0).expect("a write");
        drop(upload);
        let handle = blobs.handle(ALICE, &digest(&bytes[..cut]));
        let asked = blobs.open(ALICE, &handle, 0);
        assert!(matches!(asked, Err(BlobError::Unknown)), "{cut}");
    }
    drop(blobs);
    let blobs = bench.blobs();
    let medium = B::medium(&blobs);
    // A chunk is kept once a byte after it came.
    assert_eq!(medium.places().len(), 1 + 1 + 2);
    assert_eq!(blobs.usage(ALICE, 0).expect("the usage").uploads, 6);
    sweep(&blobs, LEASES.upload_ms - 1);
    assert_eq!(medium.places().len(), 4, "the lease stands");
    sweep(&blobs, LEASES.upload_ms);
    assert_eq!(medium.places(), []);
    assert_eq!(
        blobs.usage(ALICE, 0).expect("the usage"),
        BlobUsage::default()
    );
}

/// D2, D6: the byte past the bound ends the upload, and so does a size or a digest that is not the
/// one declared, or a lease that ended; none of them is a blob. An empty blob is one. Red if a bound
/// is judged at the finish alone, or a declaration is not read.
fn an_upload_is_held_to_its_bound_and_to_what_was_declared<B: Bench>(bench: &B) {
    let blobs = bench.blobs();
    let mut upload = blobs.upload(ALICE, 5, 0).expect("an upload");
    upload.write(b"12345", 0).expect("as many as it may hold");
    let past = upload.write(b"6", 0);
    assert!(matches!(past, Err(BlobError::PastBound { bound: 5 })));
    assert!(matches!(upload.write(b"", 0), Err(BlobError::Ended)));
    let finished = upload.finish(Declared::default(), None, 0);
    assert!(matches!(finished, Err(BlobError::Ended)));

    let ended = |declared, now_ms| {
        let mut upload = blobs.upload(ALICE, 5, 0).expect("an upload");
        upload.write(b"12345", 0).expect("a write");
        upload.finish(declared, None, now_ms)
    };
    let size = |size| Declared {
        size: Some(size),
        sha256: None,
    };
    let sha256 = |bytes| Declared {
        size: Some(5),
        sha256: Some(digest(bytes)),
    };
    assert!(matches!(ended(size(4), 0), Err(BlobError::NotDeclared)));
    assert!(matches!(
        ended(sha256(b"12346"), 0),
        Err(BlobError::NotDeclared)
    ));
    assert!(matches!(
        ended(sha256(b"12345"), LEASES.upload_ms),
        Err(BlobError::Ended)
    ));
    assert_eq!(B::medium(&blobs).blobs_after(None, 1).expect("a read"), []);
    let kept = ended(sha256(b"12345"), LEASES.upload_ms - 1).expect("what was declared");
    assert_eq!((kept.size, kept.sha256), (5, digest(b"12345")));

    let empty = put(&blobs, BOB, b"", 0);
    assert_eq!((empty.size, empty.sha256), (0, digest(b"")));
    assert_eq!(read(&blobs, BOB, &empty.handle).expect("a read"), b"");
}

/// D5: the chunks before a changed one are handed on, then the read ends, and no later one begins.
/// One changed with its digest is found before any byte, by the root, and one changed while the blob
/// is read by what was read of the digests. Red if a chunk is handed on by its own digest alone, or
/// unread.
fn a_changed_byte_is_never_handed_on<B: Bench>(bench: &B) {
    let blobs = bench.blobs();
    let medium = B::medium(&blobs);
    for index in 0..3 {
        let bytes = stream(10 + u64::from(index), THREE_CHUNKS);
        let handle = put(&blobs, ALICE, &bytes, 0).handle;
        let rows = medium.blobs_after(None, 99).expect("the blobs");
        let chunks = rows.last().expect("the blob").chunks;
        medium.change(place(chunks, index), |chunk| chunk.bytes[3] ^= 1);
        let mut reader = blobs.open(ALICE, &handle, 0).expect("the digests hold");
        let (handed, ended) = drain(&mut reader);
        assert!(matches!(ended, Err(BlobError::Corrupt)));
        assert_eq!(handed, bytes[..index as usize * CHUNK_BYTES]);
        assert!(matches!(reader.next_chunk(), Err(BlobError::Corrupt)));
        assert!(matches!(
            blobs.open(ALICE, &handle, 0),
            Err(BlobError::Corrupt)
        ));
    }

    let bytes = stream(20, THREE_CHUNKS);
    let handle = put(&blobs, ALICE, &bytes, 0).handle;
    let rows = medium.blobs_after(None, 99).expect("the blobs");
    let changed = place(rows.last().expect("the blob").chunks, 1);
    let opened = || blobs.open(ALICE, &handle, 0).expect("the blob");
    let mut whole = opened();
    let mut range = opened()
        .range(CHUNK_BYTES as u64, 9)
        .expect("bytes of the blob");
    medium.change(changed, |chunk| {
        chunk.bytes[3] ^= 1;
        chunk.digest = digest(&chunk.bytes).to_vec();
    });
    assert!(matches!(range.next_chunk(), Err(BlobError::Corrupt)));
    let (handed, ended) = drain(&mut whole);
    assert!(matches!(ended, Err(BlobError::Corrupt)));
    assert_eq!(handed, bytes[..CHUNK_BYTES]);
}

/// D5: a blob whose last chunk is gone, or whose chunks are in another order, is corrupt and not a
/// shorter or another blob, found as it is opened or, where it went while the blob is read, at the
/// chunk. Red if the last mark and the count of the chunks are not asked.
fn a_blob_that_lost_a_chunk_is_corrupt<B: Bench>(bench: &B) {
    let blobs = bench.blobs();
    let medium = B::medium(&blobs);
    let damages: [fn(&Watched, u64); 6] = [
        |medium, chunks| medium.lose(place(chunks, 2)),
        |medium, chunks| medium.lose(place(chunks, 0)),
        // Cut short at a chunk that says it is the last.
        |medium, chunks| {
            medium.lose(place(chunks, 2));
            medium.change(place(chunks, 1), |chunk| chunk.last = true);
        },
        // The first in the place of the second too.
        |medium, chunks| {
            let first = medium.chunk(place(chunks, 0)).expect("a read");
            medium.change(place(chunks, 1), |chunk| *chunk = first.expect("a chunk"));
        },
        // The last of another blob in the place of its own.
        |medium, chunks| {
            let other = medium.places()[2];
            let last = medium.chunk(other).expect("a read").expect("a chunk");
            medium.change(place(chunks, 2), |chunk| *chunk = last);
        },
        // The first two in each other's places.
        |medium, chunks| {
            let [first, second] = [0, 1].map(|index| {
                let chunk = medium.chunk(place(chunks, index)).expect("a read");
                chunk.expect("a chunk")
            });
            medium.change(place(chunks, 0), |chunk| *chunk = second);
            medium.change(place(chunks, 1), |chunk| *chunk = first);
        },
    ];
    put(&blobs, BOB, &stream(29, THREE_CHUNKS), 0);
    for (seed, damage) in (30..).zip(damages) {
        let bytes = stream(seed, THREE_CHUNKS);
        let handle = put(&blobs, ALICE, &bytes, 0).handle;
        let rows = medium.blobs_after(None, 99).expect("the blobs");
        let chunks = rows.last().expect("the blob").chunks;
        let mut opened = blobs.open(ALICE, &handle, 0).expect("the blob");
        damage(medium, chunks);
        let (handed, ended) = drain(&mut opened);
        assert!(matches!(ended, Err(BlobError::Corrupt)), "{seed}");
        assert_eq!(handed, bytes[..handed.len()], "{seed}");
        assert!(matches!(
            bench.blobs().open(ALICE, &handle, 0),
            Err(BlobError::Corrupt)
        ));
    }
    let handle = put(&blobs, ALICE, &stream(40, THREE_CHUNKS), 0).handle;
    let rows = medium.blobs_after(None, 99).expect("the blobs");
    medium.lose(place(rows.last().expect("the blob").chunks, 2));
    assert!(matches!(
        blobs.open(ALICE, &handle, 0),
        Err(BlobError::Corrupt)
    ));
}

/// D2: an upload of the bytes of a corrupt blob is answered as any is and mends it for everybody who
/// has it, by the handle they had; the damaged chunks are swept. Red if the duplicate is answered
/// with the damaged blob, or its chunks stay.
fn a_corrupt_blob_is_repaired_by_an_upload_of_its_bytes<B: Bench>(bench: &B) {
    let blobs = bench.blobs();
    let medium = B::medium(&blobs);
    let bytes = stream(2, THREE_CHUNKS);
    let alice = put(&blobs, ALICE, &bytes, 0);
    let chunks = only_chunks(medium);
    medium.change(place(chunks, 1), |chunk| chunk.bytes[0] ^= 1);
    assert!(matches!(
        read(&blobs, ALICE, &alice.handle),
        Err(BlobError::Corrupt)
    ));
    assert_eq!(
        blobs.reference(ALICE, &alice.handle, 0).expect("its name"),
        alice,
        "what a corrupt blob is called stands"
    );
    let bob = put(&blobs, BOB, &bytes, 0);
    assert_eq!((bob.size, bob.sha256), (alice.size, alice.sha256));
    for (holder, handle) in [(ALICE, &alice.handle), (BOB, &bob.handle)] {
        assert_eq!(read(&blobs, holder, handle).expect("a read"), bytes);
    }
    sweep(&blobs, 0);
    assert_eq!(medium.chunks_of(chunks), []);
    assert_eq!(medium.places().len(), 3);
    assert_eq!(read(&blobs, ALICE, &alice.handle).expect("a read"), bytes);
}

/// D5: a reader whose chunks were exchanged for an upload's while it read reads on to the end. Red
/// if it marks the mended blob corrupt again, or begins at another byte.
fn a_reader_goes_on_in_a_blob_repaired_under_it<B: Bench>(bench: &B) {
    let blobs = bench.blobs();
    let medium = B::medium(&blobs);
    let bytes = stream(3, THREE_CHUNKS);
    let handle = put(&blobs, ALICE, &bytes, 0).handle;
    let chunks = only_chunks(medium);
    let mut reader = blobs.open(ALICE, &handle, 0).expect("the blob");
    let first = reader.next_chunk().expect("a read").expect("a chunk");
    medium.change(place(chunks, 1), |chunk| chunk.bytes[0] ^= 1);
    read(&blobs, ALICE, &handle).expect_err("a changed chunk");
    put(&blobs, BOB, &bytes, 0);
    sweep(&blobs, 0);
    let (rest, ended) = drain(&mut reader);
    ended.expect("the rest");
    assert_eq!([first, rest].concat(), bytes);
    assert_eq!(read(&blobs, ALICE, &handle).expect("a read"), bytes);
}

/// D4: a blob is there while any holder, of any kind a caller gives grants to, has it, and gone once the last is ended and the
/// store swept. Red if a kind of holder is not counted, or the last release leaves the bytes.
fn collection_removes_only_what_nothing_references<B: Bench>(bench: &B) {
    let blobs = bench.blobs();
    let medium = B::medium(&blobs);
    let bytes = stream(4, CHUNK_BYTES + 1);
    let put = put(&blobs, ALICE, &bytes, 0);
    let passed: Vec<_> = HolderKind::ALL
        .into_iter()
        .filter(|kind| !kind.is_the_stores())
        .map(|kind| {
            let holder = Holder { kind, id: "h" };
            let reference = blobs
                .pass(ALICE, &put.handle, holder, None, 0)
                .expect("a pass");
            (holder, reference.handle)
        })
        .collect();
    blobs.release(ALICE, &put.handle).expect("a release");
    for (holder, handle) in &passed {
        sweep(&blobs, 0);
        assert_eq!(read(&blobs, *holder, handle).expect("a read"), bytes);
        blobs.release(*holder, handle).expect("a release");
        let gone = blobs.reference(*holder, handle, 0);
        assert!(matches!(gone, Err(BlobError::Unknown)));
    }
    sweep(&blobs, 0);
    assert_eq!(medium.places(), []);
    assert_eq!(medium.blobs_after(None, 1).expect("the blobs"), []);
}

/// D4: an upload of bytes whose blob is being swept is a blob of its own, which the rest of the sweep
/// leaves. Red if the finish takes the swept one back.
fn a_put_while_the_same_bytes_are_swept_is_another_blob<B: Bench>(bench: &B) {
    let blobs = bench.blobs();
    let bytes = stream(5, THREE_CHUNKS);
    let first = put(&blobs, ALICE, &bytes, 0);
    blobs.release_all(ALICE).expect("a release");
    assert!(blobs.sweep(0, 1).expect("a part of a sweep"));
    assert_eq!(B::medium(&blobs).places().len(), 2);
    let second = put(&blobs, ALICE, &bytes, 0);
    assert_eq!(second, first);
    sweep(&blobs, 0);
    assert_eq!(read(&blobs, ALICE, &second.handle).expect("a read"), bytes);
    assert_eq!(B::medium(&blobs).places().len(), 3);
}

/// D2, D7: who uploads bytes the store has is answered as who uploads new ones, by a handle of their
/// own, and charged for them whole; the chunks are kept once. Red if the second is charged less.
fn a_duplicate_is_answered_and_charged_as_a_new_blob<B: Bench>(bench: &B) {
    let blobs = bench.blobs();
    let bytes = stream(6, CHUNK_BYTES + 1);
    let alice = put(&blobs, ALICE, &bytes, 0);
    let bob = put(&blobs, BOB, &bytes, 0);
    assert_eq!((alice.size, alice.sha256), (bob.size, bob.sha256));
    assert_ne!(alice.handle, bob.handle);
    let whole = BlobUsage {
        blobs: 1,
        bytes: bytes.len() as u64,
        ..BlobUsage::default()
    };
    for holder in [ALICE, BOB] {
        assert_eq!(blobs.usage(holder, 0).expect("the usage"), whole);
    }
    sweep(&blobs, 0);
    assert_eq!(B::medium(&blobs).places().len(), 2);
    assert_eq!(read(&blobs, BOB, &bob.handle).expect("a read"), bytes);
}

/// D5, D6: a range is the bytes from its first on, whatever chunks they are in, and as many as there
/// are. Red if a chunk's end is a range's, or a range past the end is an empty answer.
fn a_range_is_the_bytes_asked_for<B: Bench>(bench: &B) {
    let blobs = bench.blobs();
    let bytes = stream(7, THREE_CHUNKS);
    let handle = put(&blobs, ALICE, &bytes, 0).handle;
    let range = |offset, length| {
        let reader = blobs.open(ALICE, &handle, 0).expect("the blob");
        reader.range(offset, length).map(|mut reader| {
            let (bytes, ended) = drain(&mut reader);
            ended.expect("the range");
            bytes
        })
    };
    let (chunk, size) = (CHUNK_BYTES as u64, THREE_CHUNKS as u64);
    for (offset, length) in [
        (0, 1),
        (0, size),
        (chunk - 1, 2),
        (chunk, chunk),
        (5, 2 * chunk),
        (size - 1, 1),
    ] {
        let (from, to) = (offset as usize, (offset + length) as usize);
        assert_eq!(
            range(offset, length).expect("bytes of the blob"),
            bytes[from..to]
        );
    }
    assert_eq!(
        range(size - 2, u64::MAX).expect("the last two"),
        bytes[THREE_CHUNKS - 2..]
    );
    assert_eq!(range(size, 1), None);
    assert_eq!(range(0, 0), None);
}

/// D3: a handle is resolved under the holder that asks and nobody else, and the digest is no handle;
/// what one holder passes another has under its own; a client's stands for its lease, and from when it
/// is given again. Red if a handle of another holder names the blob.
fn a_handle_is_its_holders_alone<B: Bench>(bench: &B) {
    let blobs = bench.blobs();
    let bytes = b"a file";
    let alice = put(&blobs, ALICE, bytes, 0);
    let unknown = |holder, handle: &str| {
        let asked = blobs.reference(holder, handle, 0);
        assert!(matches!(asked, Err(BlobError::Unknown)), "{handle}");
    };
    unknown(BOB, &alice.handle);
    unknown(BOB, &blobs.handle(BOB, &alice.sha256));
    unknown(ALICE, &sce_rust_crypto::hex(&alice.sha256));
    let refused = blobs.pass(BOB, &alice.handle, BOB, None, 0);
    assert!(matches!(refused, Err(BlobError::Unknown)));

    let client = Holder {
        kind: HolderKind::Client,
        id: ALICE.id,
    };
    let given = blobs
        .pass(ALICE, &alice.handle, client, None, 0)
        .expect("a pass");
    assert_eq!(given.handle, blobs.handle(client, &alice.sha256));
    assert_ne!(given.handle, alice.handle);
    let stands = |now_ms| blobs.reference(client, &given.handle, now_ms).is_ok();
    assert!(stands(49) && !stands(50));
    blobs
        .pass(client, &given.handle, client, None, 49)
        .expect("a renewal");
    assert!(stands(98) && !stands(99));
    sweep(&blobs, 99);
    assert!(blobs.reference(ALICE, &alice.handle, 99).is_ok());
}

/// D6, D7: 2^30 bytes, the most a blob is, go in and out of the reference store through buffers of
/// one chunk, and a write of one byte more is refused before a byte of it is read. Red if an upload
/// or a reader holds more than a chunk, or the ceiling is another.
#[test]
fn a_gibibyte_passes_through_one_chunk() {
    let bench = Plain(Medium::in_a_file());
    let blobs = bench.blobs();
    let mut past = blobs.upload(ALICE, u64::MAX, 0).expect("an upload");
    assert!(matches!(
        past.write(&vec![0; MAX_BYTES as usize + 1], 0),
        Err(BlobError::PastBound { bound: MAX_BYTES })
    ));
    let mut upload = blobs.upload(ALICE, MAX_BYTES, 0).expect("an upload");
    let mut piece = vec![0; 192 * 1024];
    let mut source = Source(8);
    let mut left = MAX_BYTES as usize;
    while left > 0 {
        let now = left.min(piece.len());
        source.fill(&mut piece[..now]);
        upload.write(&piece[..now], 0).expect("a write");
        left -= now;
    }
    let reference = upload
        .finish(Declared::default(), None, 0)
        .expect("the finish");
    assert_eq!(reference.size, MAX_BYTES);
    assert_eq!(blobs.store().largest.load(Ordering::Relaxed), CHUNK_BYTES);

    let mut reader = blobs.open(ALICE, &reference.handle, 0).expect("the blob");
    let mut source = Source(8);
    let mut handed = 0;
    let mut expected = vec![0; CHUNK_BYTES];
    while let Some(bytes) = reader.next_chunk().expect("a read") {
        assert!(bytes.capacity() <= CHUNK_BYTES);
        source.fill(&mut expected[..bytes.len()]);
        assert!(bytes == expected[..bytes.len()], "the bytes from {handed}");
        handed += bytes.len() as u64;
    }
    assert_eq!(handed, MAX_BYTES);
}

/// D3: one holder and one address give one handle for the life of the store: in a process started
/// again over its key store, after the sealing keys are rotated, and though the operator retires the
/// key. Red if the key is drawn again, or read as one that makes something new.
#[test]
fn a_handle_is_the_same_after_a_restart_and_a_rotation() {
    let keys = MemoryKeys::new();
    let kek = || KeyEncryptionKey::new([9; 32]);
    let ring = || Keyring::new(Box::new(keys.clone()), Box::new(kek()));
    let handle = |keyring: &Keyring| {
        HandleKey::from_keyring(keyring, 0, &mut SystemRandom)
            .expect("the handle key")
            .handle(ALICE, &digest(b"a file"))
    };
    let mut drawn = ScriptedRandom::new();
    drawn.set(&[7; 32]);
    HandleKey::from_keyring(&ring(), 0, &mut drawn).expect("the key's first use");
    let first = handle(&ring());
    assert_eq!(
        first,
        HandleKey::new([7; 32]).handle(ALICE, &digest(b"a file"))
    );
    let sealing = |keyring: &Keyring| {
        SealingKeys::from_keyring(keyring, 0, &mut SystemRandom).expect("the sealing keys")
    };
    let before = sealing(&ring());
    SealingKeys::rotate(&ring(), 1, &mut SystemRandom).expect("a rotation");
    assert_ne!(sealing(&ring()).active(), before.active());
    assert_eq!(handle(&ring()), first);
    assert!(ring().retire(HANDLE_KEY_ID).expect("a retirement"));
    assert_eq!(handle(&ring()), first);
}

/// D3: a grant a writer of the medium makes name another blob is none, since its handle was made for
/// the one it was given of. Red if a reader follows the grant alone.
#[test]
fn a_grant_changed_to_name_another_blob_is_none() {
    let blobs = Plain(Medium::in_memory()).blobs();
    let mine = put(&blobs, ALICE, b"mine", 0);
    let other = put(&blobs, BOB, b"another's", 0);
    assert!(blobs
        .store()
        .change_grants(&[GrantChange::Give {
            address: &other.sha256,
            grant: Grant {
                holder: ALICE,
                handle: &mine.handle,
                until_ms: None,
                by: None,
                sealed: &[],
            },
        }])
        .expect("the change"));
    for asked in [
        blobs.reference(ALICE, &mine.handle, 0).err(),
        blobs.open(ALICE, &mine.handle, 0).err(),
    ] {
        assert!(matches!(asked, Some(BlobError::Unknown)));
    }
}

/// D8: a file read without the keys holds neither a blob's address, a chunk's digest or the root in
/// the clear, in bytes or in text, nor any of the bytes, nor who holds it by what handle or for whom
/// it was given. Red if a column is given as it came. The same search of a file
/// in the clear finds each of them as it is kept there.
#[test]
fn a_sealed_store_shows_no_digest() {
    let bytes = stream(50, THREE_CHUNKS);
    let holder = Holder {
        kind: HolderKind::Client,
        id: "phone/of-a-person",
    };
    let by = Actor {
        instance: "the-instance-of-a-person",
        issuer: "https://id.example/issuer",
        subject: "the-subject-of-a-person",
        proved_ms: 5,
        method: "the-method-of-a-proof",
    };
    let shown = |medium: &Medium, blobs: &dyn Fn() -> String| {
        let handle = blobs();
        let Medium::File(scratch) = medium else {
            panic!("a store in a file");
        };
        let kept = scratch.every_byte();
        let digests = [
            digest(&bytes),
            digest(&bytes[..CHUNK_BYTES]),
            digest(&bytes[2 * CHUNK_BYTES..]),
        ];
        let mut secrets: Vec<Vec<u8>> = Vec::new();
        for digest in digests {
            secrets.push(digest.to_vec());
            secrets.push(sce_rust_crypto::hex(&digest).into_bytes());
        }
        secrets.push(bytes[100..132].to_vec());
        for text in [
            holder.id,
            &handle,
            by.instance,
            by.issuer,
            by.subject,
            by.method,
        ] {
            secrets.push(text.as_bytes().to_vec());
        }
        secrets
            .iter()
            .map(|secret| kept.windows(secret.len()).any(|at| at == secret.as_slice()))
            .collect::<Vec<bool>>()
    };
    fn given<S: BlobStore>(
        blobs: &Blobs<S>,
        holder: Holder<'_>,
        by: Actor<'_>,
        bytes: &[u8],
    ) -> String {
        let mut upload = blobs.upload(holder, MAX_BYTES, 0).expect("an upload");
        upload.write(bytes, 0).expect("a write");
        let finished = upload.finish(Declared::default(), Some(by), 0);
        finished.expect("the finish").handle
    }
    let sealed = UnderSeal(Medium::in_a_file());
    assert_eq!(
        shown(&sealed.0, &|| given(&sealed.blobs(), holder, by, &bytes)),
        [false; 13]
    );
    let clear = Plain(Medium::in_a_file());
    // The three digests are kept as bytes and not as text.
    let mut found = [true; 13];
    for text in [1, 3, 5] {
        found[text] = false;
    }
    assert_eq!(
        shown(&clear.0, &|| given(&clear.blobs(), holder, by, &bytes)),
        found
    );
}

/// D8: a re-seal pass writes the blob's row, both records of each chunk and the grants again under
/// the active key, an upload's in progress among them, after which the key before opens nothing and
/// is not needed; what does not open is counted and left. A store that does not hold a row's key
/// fails and takes nothing for corrupt. Red if a record is left out of the pass.
#[test]
fn a_reseal_pass_moves_every_blob_to_the_active_key() {
    const NEXT: (&str, [u8; 32]) = ("sealing:02", [0x32; 32]);
    for medium in [Medium::in_memory(), Medium::in_a_file()] {
        let bench = UnderSeal(medium);
        let bytes = stream(51, THREE_CHUNKS);
        let first = bench.blobs();
        let handle = put(&first, ALICE, &bytes, 0).handle;
        let mut staged = first.upload(BOB, MAX_BYTES, 0).expect("an upload");
        staged.write(&bytes, 0).expect("a write");

        let after = || bench.given(sealing_keys(&[NEXT]));
        for asked in [
            after().open(ALICE, &handle, 0).err(),
            after().reference(ALICE, &handle, 0).err(),
        ] {
            assert!(matches!(asked, Some(BlobError::Store(_))), "{asked:?}");
        }
        let both = bench.given(sealing_keys(&[NEXT, SEALING]));
        assert_eq!(read(&both, ALICE, &handle).expect("a read"), bytes);
        let pass = || both.store().reseal_blobs().expect("a pass");
        let resealed = Resealed {
            // The blob, its three chunks, the two of the upload, and the grant.
            resealed: 7,
            ..Resealed::default()
        };
        assert_eq!(pass(), resealed);
        assert_eq!(pass(), Resealed::default());
        assert_eq!(read(&after(), ALICE, &handle).expect("a read"), bytes);

        let chunks = only_chunks(UnderSeal::medium(&both));
        UnderSeal::medium(&both).change(place(chunks, 0), |chunk| chunk.bytes[90] ^= 1);
        assert_eq!(
            pass(),
            Resealed::default(),
            "a current record is not opened"
        );
        let back = bench.given(sealing_keys(&[SEALING, NEXT]));
        assert_eq!(
            back.store().reseal_blobs().expect("a pass back"),
            Resealed {
                resealed: 6,
                left: 0,
                refused: 1,
            }
        );
    }
}

/// D5, D8: a blob whose own row does not open is corrupt, by every way it is asked for, and an upload
/// of its bytes writes the row again. Red if it is answered as a failure of the store, which nothing
/// repairs.
#[test]
fn a_sealed_row_that_was_changed_is_repaired_as_a_chunk_is() {
    let bench = UnderSeal(Medium::in_memory());
    let blobs = bench.blobs();
    let medium = UnderSeal::medium(&blobs);
    let bytes = stream(52, CHUNK_BYTES + 1);
    let handle = put(&blobs, ALICE, &bytes, 0).handle;
    let row = medium.blobs_after(None, 1).expect("the blobs").remove(0);
    let root = BlobForm::Clear {
        chunk_bytes: CHUNK_BYTES as u32,
        root: [0; 32],
    };
    for changed in [BlobForm::Sealed(b"no record".to_vec()), root] {
        let row = medium.blobs_after(None, 1).expect("the blobs").remove(0);
        assert!(medium
            .reseal_blob(row.blob, &row.form, &changed)
            .expect("the change"));
        let asked = blobs.reference(ALICE, &handle, 0);
        assert!(matches!(asked, Err(BlobError::Corrupt)));
        let opened = blobs.open(ALICE, &handle, 0);
        assert!(matches!(opened, Err(BlobError::Corrupt)));
        put(&blobs, BOB, &bytes, 0);
        assert_eq!(read(&blobs, ALICE, &handle).expect("a read"), bytes);
    }
    let now = medium.blobs_after(None, 1).expect("the blobs").remove(0);
    assert_eq!(now.blob, row.blob, "the blob it was, by its number");
}
