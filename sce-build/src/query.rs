// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The facts a generation computes about its documents, each computed once from the inputs it
//! read and given again only while those inputs hold (docs/adr/0189).
//!
//! **Inputs.** The inputs of a generation that are not fixed for the process are read through
//! accessors that record each read ([`Read`]) in every recording open on the thread: a file
//! through `crate::confine` (its text, its bytes, whether it is there, or the one spelling of its
//! path), a named bound through `crate::limits::resolve`, and the arguments the command line gives
//! the root document through `crate::forge::type_param`. What is fixed for the process (the
//! generator, its schemas and its registry) is read freely, as it cannot change between two asks.
//!
//! **Recordings.** [`reads_of`] opens a recording for the length of a body and answers what the
//! body read beside what it returned. Recordings nest, one stack per thread, and a read is made in
//! every recording open when it is made, so the reads of a body include those of every body inside
//! it: the recording is flat, and a read made twice is kept once.
//!
//! **Queries.** [`get`] answers a value of one kind of fact for one key. The first ask computes it
//! inside a recording and keeps the value with its reads; a later ask gives the kept value only
//! when [`Reads::hold`] (every file has the digest it had, every limit resolves to the number it
//! got, the root arguments are the ones read) and computes it again otherwise, replacing what was
//! kept. A value given again makes its reads again ([`Reads::replay`]): into the recordings open
//! around the ask, so the query that asked this one keeps them as its own, and into the thread's
//! own records of what it read (the names `crate::limits::declared` and `crate::limits::unused`
//! report), so a run that reuses a fact reports what a run that computed it would. A query asked
//! inside another is therefore not a read of its own: its reads are made in the outer recording,
//! by the computation's own reads when it is computed and by the replay when it is reused, and the
//! outer query is verified by those reads. A run's depfile names the documents of the root's import
//! closure (`crate::import_closure`), not the reads recorded here, so a file read given again has
//! no list of the run's to be made in beside the recordings.
//!
//! A computation that ends in a refusal keeps nothing: the refusal ends the run that meets it, and
//! its diagnostics are made by the computation that reports them. Its reads are still made in the
//! recordings around it, as they were read.
//!
//! The facts are kept per thread, as the inputs they are verified against are, for the life of the
//! thread, one table per kind of fact, and a table is cleared when it holds [`ENTRIES`] values.
//! `crate::timings` counts each kind's computations and reuses for a run that asks.

use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::path::PathBuf;
use std::time::Instant;

use sha2::{Digest as _, Sha256};

/// The SHA-256 of the bytes a file held when it was read.
pub type Digest = [u8; 32];

/// The digest of `bytes`, as a file read is recorded by.
pub(crate) fn digest(bytes: &[u8]) -> Digest {
    Sha256::digest(bytes).into()
}

/// One read of an input of the generation (docs/adr/0189, D1).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Read {
    /// A named bound (`crate::limits::resolve`): the name, the number the element wrote, and the
    /// number it got.
    Limit {
        name: String,
        written: u32,
        value: u32,
    },
    /// The text or the bytes of a file a document names (`crate::confine::read_to_string`,
    /// `crate::confine::read`), by the path it was asked under: the digest of the bytes held there,
    /// or `None` when there were none to read (not there, not permitted, not readable).
    File {
        path: PathBuf,
        digest: Option<Digest>,
    },
    /// Whether the file a document names is there (`crate::confine::exists`), by the path it was
    /// asked under.
    Exists { path: PathBuf, there: bool },
    /// The one spelling of a path (`crate::confine::canonicalize`), by the path it was asked
    /// under: the spelling it got, or `None` when it got none. It reads the disk (whether the file
    /// is there, the links on the way to it) and the working directory.
    Canonical {
        path: PathBuf,
        canonical: Option<PathBuf>,
    },
    /// The arguments the command line gives the root document
    /// (`crate::forge::type_param::root_arguments`), written out field by field.
    RootArguments { arguments: String },
}

impl Read {
    /// Whether the input answers now what it answered when it was read. Asks without reading
    /// through the accessors, so nothing is recorded.
    fn holds(&self) -> bool {
        match self {
            Read::Limit {
                name,
                written,
                value,
            } => crate::limits::value_of(name, *written) == *value,
            Read::File { path, digest } => crate::confine::digest_now(path) == *digest,
            Read::Exists { path, there } => crate::confine::exists_now(path) == *there,
            Read::Canonical { path, canonical } => {
                crate::confine::canonical_now(path).ok() == *canonical
            }
            Read::RootArguments { arguments } => {
                crate::forge::type_param::root_arguments_text() == *arguments
            }
        }
    }

    /// Make the read again, as reading the input again would.
    fn replay(&self) {
        match self {
            // Resolving the name again records it in the recordings open and in what the limits
            // report as declared and taken.
            Read::Limit { name, written, .. } => {
                crate::limits::resolve(name, *written);
            }
            Read::File { .. }
            | Read::Exists { .. }
            | Read::Canonical { .. }
            | Read::RootArguments { .. } => {
                record(self.clone());
            }
        }
    }
}

/// The reads one open recording has kept, each once, in the order first made.
#[derive(Default)]
struct Recording {
    reads: Vec<Read>,
    seen: HashSet<Read>,
}

impl Recording {
    fn keep(&mut self, read: &Read) {
        if self.seen.insert(read.clone()) {
            self.reads.push(read.clone());
        }
    }
}

thread_local! {
    /// The recordings open on this thread, innermost last.
    static OPEN: RefCell<Vec<Recording>> = const { RefCell::new(Vec::new()) };
}

/// Whether a recording is open on this thread: a read made with none open is recorded nowhere.
fn recording() -> bool {
    OPEN.with(|open| !open.borrow().is_empty())
}

/// Make `read` in every recording open on this thread.
pub(crate) fn record(read: Read) {
    OPEN.with(|open| {
        for recording in open.borrow_mut().iter_mut() {
            recording.keep(&read);
        }
    });
}

/// Make the read `read` describes, building it only when a recording is open: an accessor whose
/// record costs a digest pays it only when something keeps the record.
pub(crate) fn record_with(read: impl FnOnce() -> Read) {
    if recording() {
        record(read());
    }
}

/// What `body` read of the generation's inputs, beside what it returned: each read it made, those
/// of the bodies and queries inside it included, each once, in the order first made.
pub fn reads_of<T>(body: impl FnOnce() -> T) -> (T, Reads) {
    struct Open;
    impl Drop for Open {
        fn drop(&mut self) {
            OPEN.with(|open| {
                open.borrow_mut().pop();
            });
        }
    }
    OPEN.with(|open| open.borrow_mut().push(Recording::default()));
    let open = Open;
    let value = body();
    let reads = OPEN.with(|open| {
        open.borrow_mut()
            .last_mut()
            .map(|recording| std::mem::take(&mut recording.reads))
            .unwrap_or_default()
    });
    drop(open);
    (value, Reads(reads))
}

/// The reads one computation made ([`reads_of`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reads(Vec<Read>);

impl Reads {
    /// Whether every input read answers now what it answered then, so a value computed under these
    /// reads is the value computing it now would give. A file is read again as `crate::confine`
    /// answers it, a document held in memory before the disk; nothing is recorded.
    pub fn hold(&self) -> bool {
        self.0.iter().all(Read::holds)
    }

    /// Make the same reads again, in the recordings open and in the thread's own records: what a
    /// caller does when it gives a value it kept instead of computing it.
    pub fn replay(&self) {
        for read in &self.0 {
            read.replay();
        }
    }

    /// The reads, in the order first made.
    pub fn as_slice(&self) -> &[Read] {
        &self.0
    }
}

/// The most values one kind of fact keeps per thread: far more than the documents of any
/// statechart's imports, so one generation never clears a table.
pub const ENTRIES: usize = 16_384;

/// A value kept with the reads computing it made.
struct Kept<V> {
    value: V,
    reads: Reads,
}

/// The values one kind of fact keeps, by key.
type Table<K, V> = HashMap<K, Kept<V>>;

/// Where a kind's table is found: its name, and the type of its keys and values.
type Slot = (&'static str, TypeId);

thread_local! {
    /// Every kind's table on this thread.
    static TABLES: RefCell<HashMap<Slot, Box<dyn Any>>> = RefCell::new(HashMap::new());
}

/// The value of the fact of kind `kind` for `key`: the value kept for it while the reads that
/// computed it hold, replayed (docs/adr/0189, D2), or else what `compute` gives, kept with its reads
/// when it is a value. A refusal is answered as `compute` made it and is not kept.
///
/// `compute` is the fact's whole definition: it reads its inputs only through the accessors
/// that record them, and it may ask other facts, whose reads it makes its own.
pub fn get<K, V, E>(
    kind: &'static str,
    key: K,
    compute: impl FnOnce() -> Result<V, E>,
) -> Result<V, E>
where
    K: Hash + Eq + 'static,
    V: Clone + 'static,
{
    let slot: Slot = (kind, TypeId::of::<Table<K, V>>());
    let kept = TABLES.with(|tables| {
        tables
            .borrow()
            .get(&slot)
            .and_then(|table| table.downcast_ref::<Table<K, V>>())
            .and_then(|table| table.get(&key))
            .map(|kept| (kept.value.clone(), kept.reads.clone()))
    });
    if let Some((value, reads)) = kept {
        if reads.hold() {
            reads.replay();
            crate::timings::reused(kind);
            return Ok(value);
        }
    }
    let started = crate::timings::is_recording().then(Instant::now);
    let (computed, reads) = reads_of(compute);
    if let Some(started) = started {
        crate::timings::computed(kind, started.elapsed());
    }
    let value = computed?;
    TABLES.with(|tables| {
        let mut tables = tables.borrow_mut();
        let table = tables
            .entry(slot)
            .or_insert_with(|| Box::new(Table::<K, V>::new()));
        if let Some(table) = table.downcast_mut::<Table<K, V>>() {
            if table.len() >= ENTRIES {
                table.clear();
            }
            table.insert(
                key,
                Kept {
                    value: value.clone(),
                    reads,
                },
            );
        }
    });
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::confine;
    use crate::forge::type_param::{self, Arguments, BoundArgument};
    use crate::forge::value_type::Bound;
    use crate::limits::{self, Limits};
    use std::cell::Cell;
    use std::convert::Infallible;
    use std::path::Path;

    /// The fact of `kind` for `key`, of a computation that is never refused.
    fn ask<K, V>(kind: &'static str, key: K, compute: impl FnOnce() -> V) -> V
    where
        K: Hash + Eq + 'static,
        V: Clone + 'static,
    {
        get(kind, key, || Ok::<V, Infallible>(compute())).unwrap_or_else(|never| match never {})
    }

    /// The text of `path`, as a fact, counting each computation in `computed`.
    fn text_of(kind: &'static str, path: &Path, computed: &Cell<u32>) -> String {
        ask(kind, path.to_path_buf(), || {
            computed.set(computed.get() + 1);
            confine::read_to_string(path).unwrap_or_default()
        })
    }

    /// Turns red if a fact read from a file is given again after the file changed.
    #[test]
    fn a_file_changed_between_asks_is_computed_again() {
        let folder = tempfile::tempdir().expect("a temporary directory");
        let path = folder.path().join("a.txt");
        std::fs::write(&path, "one").expect("written");
        let computed = Cell::new(0);

        assert_eq!(text_of("test-file", &path, &computed), "one");
        assert_eq!(text_of("test-file", &path, &computed), "one");
        assert_eq!(computed.get(), 1, "the file did not change");

        std::fs::write(&path, "two").expect("written");
        assert_eq!(text_of("test-file", &path, &computed), "two");
        assert_eq!(computed.get(), 2);

        std::fs::remove_file(&path).expect("removed");
        assert_eq!(text_of("test-file", &path, &computed), "");
        assert_eq!(computed.get(), 3, "a file gone is a file changed");
    }

    /// Turns red if a document held in memory is verified against the disk, where it is not:
    /// it would then never be given again, or be given after the held text changed.
    #[test]
    fn a_held_document_is_verified_by_its_held_text() {
        let path = PathBuf::from("/held/query/a.scxml");
        let computed = Cell::new(0);

        confine::with_documents([(path.clone(), "one".to_string())], || {
            assert_eq!(text_of("test-held", &path, &computed), "one");
            assert_eq!(text_of("test-held", &path, &computed), "one");
        });
        assert_eq!(computed.get(), 1, "the held text did not change");

        confine::with_documents([(path.clone(), "two".to_string())], || {
            assert_eq!(text_of("test-held", &path, &computed), "two");
        });
        assert_eq!(computed.get(), 2);
    }

    /// Turns red if whether a file is there stops being an input of the fact that asked.
    #[test]
    fn a_file_that_appears_is_seen_by_a_fact_that_found_it_missing() {
        let folder = tempfile::tempdir().expect("a temporary directory");
        let path = folder.path().join("b.txt");
        let computed = Cell::new(0);
        let there = || {
            ask("test-exists", path.clone(), || {
                computed.set(computed.get() + 1);
                confine::exists(&path)
            })
        };

        assert!(!there());
        assert!(!there());
        assert_eq!(computed.get(), 1);
        std::fs::write(&path, "now").expect("written");
        assert!(there());
        assert_eq!(computed.get(), 2);
    }

    /// Turns red if the spelling of a path stops being an input of the fact that asked for it: a
    /// fact that keys a document by its spelling would keep the answer it got before the file was
    /// written.
    #[test]
    fn a_path_spelled_once_the_file_is_written_is_seen_by_a_fact_that_got_no_spelling() {
        let folder = tempfile::tempdir().expect("a temporary directory");
        let path = folder.path().join("c.txt");
        let computed = Cell::new(0);
        let spelled = || {
            ask("test-canonical", path.clone(), || {
                computed.set(computed.get() + 1);
                confine::canonicalize(&path).ok()
            })
        };

        assert_eq!(spelled(), None);
        assert_eq!(spelled(), None);
        assert_eq!(computed.get(), 1);
        std::fs::write(&path, "now").expect("written");
        assert_eq!(
            spelled(),
            Some(std::fs::canonicalize(&path).expect("resolves"))
        );
        assert_eq!(computed.get(), 2);
    }

    /// Turns red if a fact is given again under limits that resolve a name it read to another
    /// number (the build script of docs/adr/0189, Context, given the parse of the smaller
    /// document for the larger one).
    #[test]
    fn a_limit_that_resolves_to_another_number_computes_again() {
        let computed = Cell::new(0);
        let room = || {
            ask("test-limit", 0u8, || {
                computed.set(computed.get() + 1);
                limits::resolve("room", 1)
            })
        };
        let _scope = limits::scope(&Limits::parse(["room=9"]).unwrap());
        assert_eq!(room(), 9);
        {
            let _other = limits::scope(&Limits::parse(["room=9", "hall=3"]).unwrap());
            assert_eq!(room(), 9, "a name it did not read does not matter");
        }
        assert_eq!(computed.get(), 1);
        {
            let _larger = limits::scope(&Limits::parse(["room=10"]).unwrap());
            assert_eq!(room(), 10);
        }
        assert_eq!(computed.get(), 2);
    }

    /// Turns red if a fact given again stops reporting the limits it read: a deployment's name
    /// would then read as one no element takes.
    #[test]
    fn a_reuse_replays_the_limits_it_read() {
        let limits = Limits::parse(["room=9"]).unwrap();
        let computed = Cell::new(0);
        let room = || {
            ask("test-replay", 0u8, || {
                computed.set(computed.get() + 1);
                limits::resolve("room", 1)
            })
        };
        {
            let _first = limits::scope(&limits);
            assert_eq!(room(), 9);
        }
        let _again = limits::scope(&limits);
        assert_eq!(limits::unused(), ["room"]);
        assert!(limits::declared().is_empty());

        assert_eq!(room(), 9);
        assert_eq!(computed.get(), 1, "given again, not computed");
        assert!(limits::unused().is_empty());
        assert_eq!(limits::declared(), ["room"]);
    }

    /// Turns red if a query asked inside another stops making its reads the outer one's, computed
    /// or given again: the outer fact would then be given again after an input of the inner
    /// one changed.
    #[test]
    fn the_reads_of_a_query_inside_another_are_the_outer_ones() {
        let _scope = limits::scope(&Limits::none());
        let room = Read::Limit {
            name: "room".to_string(),
            written: 1,
            value: 1,
        };
        let inner = || ask("test-inner", 0u8, || limits::resolve("room", 1));

        let (value, computed) =
            reads_of(|| ask("test-outer", 0u8, || inner() + limits::resolve("room", 1)));
        assert_eq!(value, 2);
        assert_eq!(
            computed.as_slice(),
            std::slice::from_ref(&room),
            "a read made twice is kept once"
        );

        let (_, reused) = reads_of(|| ask("test-outer-again", 0u8, inner));
        assert_eq!(reused.as_slice(), [room], "the inner fact was given again");

        let outer_computations = Cell::new(0);
        let outer = || {
            ask("test-outer-verified", 0u8, || {
                outer_computations.set(outer_computations.get() + 1);
                inner()
            })
        };
        assert_eq!(outer(), 1);
        {
            let _larger = limits::scope(&Limits::parse(["room=5"]).unwrap());
            assert_eq!(outer(), 5, "the inner fact's read is the outer fact's");
        }
        assert_eq!(outer_computations.get(), 2);
    }

    /// Turns red if a refusal is kept and given again: it would be answered without the
    /// computation that reports it.
    #[test]
    fn a_refusal_is_not_kept() {
        let computed = Cell::new(0);
        let refused = || {
            get("test-refusal", 0u8, || {
                computed.set(computed.get() + 1);
                Err::<u8, &str>("refused")
            })
        };
        assert_eq!(refused(), Err("refused"));
        assert_eq!(refused(), Err("refused"));
        assert_eq!(computed.get(), 2);
    }

    /// Turns red if the arguments the command line gives the root document stop being an input
    /// of a fact that read them.
    #[test]
    fn other_root_arguments_compute_again() {
        let bound = |max| Arguments {
            bounds: vec![BoundArgument {
                name: "N".to_string(),
                bound: Bound::of(max),
                line: None,
            }],
            ..Arguments::default()
        };
        let computed = Cell::new(0);
        let read = || {
            ask("test-arguments", 0u8, || {
                computed.set(computed.get() + 1);
                type_param::root_arguments().bounds.len()
            })
        };
        {
            let _four = type_param::scope(&bound(4));
            assert_eq!(read(), 1);
            assert_eq!(read(), 1);
        }
        assert_eq!(computed.get(), 1);
        {
            let _eight = type_param::scope(&bound(8));
            assert_eq!(read(), 1);
        }
        assert_eq!(computed.get(), 2);
    }

    /// Turns red if a table is not cleared at its bound, or a kind's table answers another
    /// kind's key.
    #[test]
    fn a_kind_keeps_its_own_values_and_is_cleared_at_its_bound() {
        assert_eq!(ask("test-one", 0u8, || 1u32), 1);
        assert_eq!(ask("test-two", 0u8, || 2u32), 2);
        assert_eq!(ask("test-one", 0u8, || 3u32), 1, "kept");

        for key in 0..ENTRIES {
            ask("test-bound", key, || key);
        }
        let computed = Cell::new(0);
        ask("test-bound", 0usize, || {
            computed.set(1);
            0usize
        });
        assert_eq!(
            computed.get(),
            0,
            "the table held every key until it was full"
        );
        ask("test-bound", ENTRIES, || ENTRIES);
        ask("test-bound", 0usize, || {
            computed.set(2);
            0usize
        });
        assert_eq!(
            computed.get(),
            2,
            "a full table is cleared when the next value is kept"
        );
    }
}
