//! Queue kind: parse, the selection table, the parse-time refusals, and the
//! Rust emit.
//!
//! Per SCE Protocol-Synthesis RFC §synth-5-P: a `sce:kind="queue"` document
//! states a contract (element type, producer and consumer cardinality, the
//! progress it relies on, one storage mode) and names no algorithm. The
//! generator picks the algorithm from the selection table and refuses a
//! contract the table cannot keep:
//!
//! 1. `queue/storage-not-exactly-one`
//! 2. `queue/allocator-progress-missing`
//! 3. `queue/progress-unreachable`
//! 4. `queue/participants-unresolved`
//! 5. `queue/intrusive-link-field-removed`: the queue links nodes its runtime
//!    defines and the element carries no link (ADR 0088)
//!
//! It also refuses, at emit, a valid document whose storage mode the Rust
//! runtime does not have yet (`queue/storage-runtime-missing`).
//!
//! The emit tests follow `c6_bounded_collection_rust_emit.rs`: the emitted
//! module is parsed through `syn`, then checked for the shape that matters,
//! which here is the runtime type the table chose and the ring it sized.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use tempfile::tempdir;

use sce_build::compile_scxml_with_imports;
use sce_build::forge::diagnostic::{DiagnosticCode, Fix, Stage, ToDiagnostics};
use sce_build::forge::error::{ForgeError, GenerateError, Located, ValidationError};
use sce_build::forge::generator::{QUEUE_SCQ_GO_ARCHITECTURES, QUEUE_SCQ_JVM_ARCHITECTURES};
use sce_build::forge::model::{
    CapacitySource, ForgeDocument, QueueAlgorithm, QueueCardinality, QueueFullness, QueueModel,
    QueueOnFull, QueueProgress, QueueSharing, QueueStorage,
};
use sce_build::forge::parser::parse_forge;
use sce_build::generator::Language;
use sce_build::DocumentLabel;
use sce_build::ForgeCompileOptions;

fn label(name: &'static str) -> DocumentLabel<'static> {
    DocumentLabel {
        identifier: name,
        diagnostic_label: ".scxml-fixture",
    }
}

fn parse(content: &str, name: &'static str) -> Result<QueueModel, Located<ForgeError>> {
    match parse_forge(content, label(name))? {
        Some(ForgeDocument::Queue(q)) => Ok(q),
        Some(other) => panic!("expected ForgeDocument::Queue, got {:?}", other.kind()),
        None => panic!("statechart routed through forge entry — fixture mis-tagged?"),
    }
}

/// A queue document with the storage and participants lines the test needs.
fn queue_doc(name: &str, producers: &str, consumers: &str, progress: &str, body: &str) -> String {
    format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="queue" name="{name}" version="1.0">
  <sce:element-type>rx_event</sce:element-type>
  <sce:producers>{producers}</sce:producers>
  <sce:consumers>{consumers}</sce:consumers>
  <sce:progress>{progress}</sce:progress>
  {body}
</scxml>"##
    )
}

fn resource(name: &str) -> String {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("tests/forge/resources")
        .join(name);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

fn validation(err: Located<ForgeError>) -> (ValidationError, Vec<DiagnosticCode>) {
    let codes = err.error.to_diagnostics().iter().map(|d| d.code).collect();
    match err.error {
        ForgeError::Validation(boxed) => (*boxed, codes),
        other => panic!("expected a validation error, got {other:?}"),
    }
}

// ─── Parse: the three storage modes, from the checked-in fixtures ───

#[test]
fn bounded_one_one_fixture_parses_and_selects_the_lamport_ring() {
    let q = parse(
        &resource("queue_ast_export_min.scxml"),
        "queue_ast_export_min",
    )
    .expect("minimal queue parses");
    assert_eq!(q.element_type, "rx_event");
    assert_eq!(q.producers, QueueCardinality::One);
    assert_eq!(q.consumers, QueueCardinality::One);
    assert_eq!(q.progress, QueueProgress::WaitFree);
    assert!(matches!(
        &q.storage,
        QueueStorage::Bounded {
            capacity: CapacitySource::CompileConst { value: 8 }
        }
    ));
    assert!(q.participants.is_none());

    let s = q.selection().expect("the table has a row");
    assert_eq!(s.algorithm, QueueAlgorithm::LamportRing);
    assert_eq!(
        (s.push, s.pop),
        (QueueProgress::WaitFree, QueueProgress::WaitFree)
    );
}

#[test]
fn segmented_fixture_parses_and_selects_lscq_bounded_by_its_allocator() {
    let q = parse(
        &resource("queue_segmented_lscq.scxml"),
        "queue_segmented_lscq",
    )
    .expect("segmented queue parses");
    assert_eq!(
        q.storage,
        QueueStorage::Segmented {
            segment: 64,
            allocator_progress: QueueProgress::LockFree,
        }
    );
    let s = q.selection().expect("the table has a row");
    assert_eq!(s.algorithm, QueueAlgorithm::Lscq);
    assert_eq!(
        (s.push, s.pop),
        (QueueProgress::LockFree, QueueProgress::LockFree)
    );
}

#[test]
fn intrusive_fixture_parses_and_selects_the_vyukov_mpsc_list() {
    let q = parse(
        &resource("queue_intrusive_mpsc.scxml"),
        "queue_intrusive_mpsc",
    )
    .expect("intrusive queue parses");
    assert_eq!(q.storage, QueueStorage::Intrusive);
    let s = q.selection().expect("the table has a row");
    assert_eq!(s.algorithm, QueueAlgorithm::VyukovMpsc);
    assert_eq!(
        (s.push, s.pop),
        (QueueProgress::WaitFree, QueueProgress::Blocking)
    );
}

// ─── The selection table: every bounded row, and a segmented allocator ───

#[test]
fn bounded_other_cardinalities_select_scq_and_need_participants() {
    for (producers, consumers) in [("many", "one"), ("one", "many"), ("many", "many")] {
        let xml = queue_doc(
            "q",
            producers,
            consumers,
            "lock-free",
            r#"<sce:bounded capacity="8"/><sce:participants const="3"/>"#,
        );
        let q =
            parse(&xml, "q").unwrap_or_else(|e| panic!("{producers}/{consumers}: {:?}", e.error));
        let s = q.selection().expect("the table has a row");
        assert_eq!(s.algorithm, QueueAlgorithm::Scq, "{producers}/{consumers}");
        assert_eq!(
            (s.push, s.pop),
            (QueueProgress::LockFree, QueueProgress::LockFree)
        );
        assert!(matches!(
            q.participants,
            Some(CapacitySource::CompileConst { value: 3 })
        ));
    }
}

#[test]
fn a_segmented_push_is_no_stronger_than_its_allocator() {
    let xml = queue_doc(
        "q",
        "one",
        "one",
        "blocking",
        r#"<sce:segmented segment="16" allocator-progress="blocking"/>"#,
    );
    let q = parse(&xml, "q").expect("segmented one/one parses");
    let s = q.selection().expect("the table has a row");
    assert_eq!(s.algorithm, QueueAlgorithm::LinkedLamportRings);
    assert_eq!(s.push, QueueProgress::Blocking);
    assert_eq!(s.pop, QueueProgress::WaitFree);
}

// ─── Refusals the document alone decides ───

#[test]
fn two_storage_elements_are_refused() {
    let xml = queue_doc(
        "rx_events",
        "one",
        "one",
        "blocking",
        r#"<sce:bounded capacity="8"/><sce:intrusive/>"#,
    );
    let (error, codes) = validation(parse(&xml, "rx_events").expect_err("two storages refuse"));
    match error {
        ValidationError::QueueStorageNotExactlyOne {
            queue_name,
            written,
        } => {
            assert_eq!(queue_name, "rx_events");
            assert_eq!(written, ["<sce:bounded>", "<sce:intrusive>"]);
        }
        other => panic!("expected QueueStorageNotExactlyOne, got {other:?}"),
    }
    assert!(matches!(
        codes.as_slice(),
        [DiagnosticCode::QueueStorageNotExactlyOne]
    ));
}

#[test]
fn no_storage_element_is_refused() {
    let xml = queue_doc("rx_events", "one", "one", "blocking", "");
    let (error, _) = validation(parse(&xml, "rx_events").expect_err("no storage refuses"));
    assert!(matches!(
        error,
        ValidationError::QueueStorageNotExactlyOne { ref written, .. } if written.is_empty()
    ));
}

#[test]
fn a_segmented_queue_must_state_its_allocator_progress() {
    let xml = queue_doc(
        "rx_events",
        "one",
        "one",
        "blocking",
        r#"<sce:segmented segment="16"/>"#,
    );
    let (error, codes) = validation(parse(&xml, "rx_events").expect_err("no allocator progress"));
    assert!(matches!(
        error,
        ValidationError::QueueAllocatorProgressMissing { .. }
    ));
    assert!(matches!(
        codes.as_slice(),
        [DiagnosticCode::QueueAllocatorProgressMissing]
    ));
}

#[test]
fn a_declared_progress_the_algorithm_cannot_keep_is_refused_not_weakened() {
    // Bounded many/one is SCQ, which is lock-free; wait-free is not reachable.
    let xml = queue_doc(
        "rx_events",
        "many",
        "one",
        "wait-free",
        r#"<sce:bounded capacity="8"/><sce:participants const="3"/>"#,
    );
    let (error, codes) = validation(parse(&xml, "rx_events").expect_err("unreachable progress"));
    match error {
        ValidationError::QueueProgressUnreachable {
            declared,
            reachable,
            storage,
            ..
        } => {
            assert_eq!(declared, "wait-free");
            assert_eq!(reachable, "lock-free");
            assert_eq!(storage, "bounded");
        }
        other => panic!("expected QueueProgressUnreachable, got {other:?}"),
    }
    assert!(matches!(
        codes.as_slice(),
        [DiagnosticCode::QueueProgressUnreachable]
    ));
}

#[test]
fn an_intrusive_many_one_queue_cannot_declare_a_non_blocking_pop() {
    let xml = queue_doc(
        "rx_events",
        "many",
        "one",
        "lock-free",
        r#"<sce:intrusive/>"#,
    );
    let (error, _) = validation(parse(&xml, "rx_events").expect_err("pop blocks"));
    assert!(matches!(
        error,
        ValidationError::QueueProgressUnreachable { ref reachable, .. } if reachable == "blocking"
    ));
}

#[test]
fn an_scq_queue_without_participants_is_refused() {
    let xml = queue_doc(
        "rx_events",
        "many",
        "many",
        "lock-free",
        r#"<sce:bounded capacity="8"/>"#,
    );
    let (error, codes) = validation(parse(&xml, "rx_events").expect_err("no participants"));
    assert!(matches!(
        error,
        ValidationError::QueueParticipantsUnresolved { .. }
    ));
    assert!(matches!(
        codes.as_slice(),
        [DiagnosticCode::QueueParticipantsUnresolved]
    ));
}

/// ADR 0088: the queue links nodes its runtime defines, so `<sce:intrusive>`
/// takes no attribute. A document that still names a link field is refused on
/// the storage row, at validation, with the removal of exactly that attribute
/// as its fix, and the message says the field can leave the element codec.
#[test]
fn a_link_field_on_an_intrusive_queue_is_refused_with_its_removal() {
    let xml = queue_doc(
        "rx_events",
        "many",
        "one",
        "blocking",
        r#"<sce:intrusive link-field="next"/>"#,
    );
    let located = parse(&xml, "rx_events").expect_err("link-field is removed");
    assert!(
        row_text(&located, &xml).contains("<sce:intrusive link-field=\"next\"/>"),
        "the refusal is placed on the storage row"
    );
    let diagnostics = located.error.to_diagnostics();
    match diagnostics.as_slice() {
        [d] => {
            assert!(
                matches!(d.code, DiagnosticCode::QueueIntrusiveLinkFieldRemoved),
                "{:?}",
                d.code
            );
            assert!(matches!(d.stage, Stage::Validation), "{:?}", d.stage);
            match &d.fix {
                Some(Fix::RemoveFields { location, fields }) => {
                    assert_eq!(location, "sce:intrusive");
                    assert_eq!(fields, &["link-field".to_string()]);
                }
                other => panic!("expected a remove_fields fix, got {other:?}"),
            }
            assert_eq!(d.actual.as_deref(), Some("link-field=\"next\""));
            assert!(
                d.message.contains("no longer carries the link")
                    && d.message
                        .contains("the field 'next' can leave the element's codec"),
                "{}",
                d.message
            );
        }
        other => panic!("expected one diagnostic, got {other:?}"),
    }
    match located.error {
        ForgeError::Validation(boxed) => match *boxed {
            ValidationError::QueueIntrusiveLinkFieldRemoved {
                queue_name,
                link_field,
                element_type,
            } => {
                assert_eq!(queue_name, "rx_events");
                assert_eq!(link_field, "next");
                assert_eq!(element_type, "rx_event");
            }
            other => panic!("expected QueueIntrusiveLinkFieldRemoved, got {other:?}"),
        },
        other => panic!("expected a validation error, got {other:?}"),
    }

    // Whatever it names, an empty name included: the attribute is what is removed.
    let empty = queue_doc(
        "rx_events",
        "many",
        "one",
        "blocking",
        r#"<sce:intrusive link-field=" "/>"#,
    );
    let (error, codes) = validation(parse(&empty, "rx_events").expect_err("link-field is removed"));
    assert!(
        matches!(
            error,
            ValidationError::QueueIntrusiveLinkFieldRemoved { ref link_field, .. } if link_field.is_empty()
        ),
        "{error:?}"
    );
    assert!(matches!(
        codes.as_slice(),
        [DiagnosticCode::QueueIntrusiveLinkFieldRemoved]
    ));
}

#[test]
fn a_zero_segment_is_refused() {
    let xml = queue_doc(
        "rx_events",
        "one",
        "one",
        "blocking",
        r#"<sce:segmented segment="0" allocator-progress="blocking"/>"#,
    );
    let (error, _) = validation(parse(&xml, "rx_events").expect_err("zero segment"));
    assert!(matches!(
        error,
        ValidationError::AttributeRuleViolated { ref attr, .. } if attr == "segment"
    ));
}

#[test]
fn an_unknown_cardinality_word_is_refused() {
    let xml = queue_doc(
        "rx_events",
        "several",
        "one",
        "blocking",
        r#"<sce:bounded capacity="8"/>"#,
    );
    let (error, _) = validation(parse(&xml, "rx_events").expect_err("unknown word"));
    assert!(matches!(error, ValidationError::InvalidAttribute { .. }));
}

// ─── ADR 0157 D2: the full policy, the fullness, the close and the sharing ───

/// The row of a `bounded` queue for each policy, close, fullness and sharing:
/// the published rows keep a queue that refuses and does not close, and every
/// other `shared` one takes the locked ring whatever its cardinality.
#[test]
fn a_bounded_queue_that_drops_evicts_or_closes_takes_the_locked_ring() {
    for (producers, consumers, extra, algorithm) in [
        ("one", "one", "", QueueAlgorithm::LamportRing),
        (
            "one",
            "one",
            "<sce:on-full>drop-newest</sce:on-full>",
            QueueAlgorithm::LockedRing,
        ),
        (
            "one",
            "one",
            "<sce:on-full>evict-oldest</sce:on-full>",
            QueueAlgorithm::LockedRing,
        ),
        ("one", "one", "<sce:closable/>", QueueAlgorithm::LockedRing),
        (
            "many",
            "many",
            "<sce:on-full>evict-oldest</sce:on-full>",
            QueueAlgorithm::LockedRing,
        ),
        ("many", "one", "<sce:closable/>", QueueAlgorithm::LockedRing),
        // An explicit `refuse` is the default, and changes nothing.
        (
            "one",
            "one",
            "<sce:on-full>refuse</sce:on-full>",
            QueueAlgorithm::LamportRing,
        ),
    ] {
        let xml = queue_doc(
            "q",
            producers,
            consumers,
            "blocking",
            &format!(r#"<sce:bounded capacity="8"/><sce:participants const="3"/>{extra}"#),
        );
        let q = parse(&xml, "q").unwrap_or_else(|e| panic!("{extra}: {:?}", e.error));
        let s = q.selection().expect("the table has a row");
        assert_eq!(s.algorithm, algorithm, "{producers}/{consumers} {extra}");
        if algorithm == QueueAlgorithm::LockedRing {
            assert_eq!(
                (s.push, s.pop),
                (QueueProgress::Blocking, QueueProgress::Blocking),
                "{extra}"
            );
        }
    }
}

/// The words are read into the model, and the defaults are what an absent
/// element means.
#[test]
fn the_policy_the_fullness_the_close_and_the_sharing_are_read() {
    let xml = queue_doc(
        "q",
        "one",
        "one",
        "wait-free",
        r#"<sce:bounded capacity="4"/><sce:on-full fullness="exact">evict-oldest</sce:on-full><sce:closable/><sce:sharing>owner</sce:sharing>"#,
    );
    let q = parse(&xml, "q").expect("parses");
    assert_eq!(q.on_full, QueueOnFull::EvictOldest);
    assert_eq!(q.fullness, Some(QueueFullness::Exact));
    assert!(q.closable);
    assert_eq!(q.sharing, QueueSharing::Owner);
    assert_eq!(q.on_full_line, Some(9));

    let plain = parse(
        &queue_doc(
            "q",
            "one",
            "one",
            "wait-free",
            r#"<sce:bounded capacity="4"/>"#,
        ),
        "q",
    )
    .expect("parses");
    assert_eq!(plain.on_full, QueueOnFull::Refuse);
    assert_eq!(plain.fullness, None);
    assert!(!plain.closable);
    assert_eq!(plain.sharing, QueueSharing::Shared);
}

/// An `owner` queue of one producer and one consumer is the sequential ring,
/// whatever its policy and close, and gives `wait-free` on both sides.
#[test]
fn an_owner_queue_takes_the_sequential_ring() {
    for extra in [
        "",
        "<sce:on-full>evict-oldest</sce:on-full><sce:closable/>",
        "<sce:on-full fullness=\"exact\">drop-newest</sce:on-full>",
    ] {
        let xml = queue_doc(
            "q",
            "one",
            "one",
            "wait-free",
            &format!(r#"<sce:bounded capacity="8"/><sce:sharing>owner</sce:sharing>{extra}"#),
        );
        let q = parse(&xml, "q").unwrap_or_else(|e| panic!("{extra}: {:?}", e.error));
        let s = q.selection().expect("the table has a row");
        assert_eq!(s.algorithm, QueueAlgorithm::SequentialRing, "{extra}");
        assert_eq!(
            (s.push, s.pop),
            (QueueProgress::WaitFree, QueueProgress::WaitFree)
        );
    }
}

/// SCQ refuses while other participants hold slots, so an exact fullness for
/// several producers takes the locked ring, and a `lock-free` declaration of
/// it is refused with the two repairs that keep the declaration.
#[test]
fn an_exact_fullness_for_several_producers_is_not_scq() {
    let body = r#"<sce:bounded capacity="8"/><sce:participants const="3"/><sce:on-full fullness="exact">refuse</sce:on-full>"#;
    let q = parse(&queue_doc("q", "many", "one", "blocking", body), "q").expect("parses");
    assert_eq!(
        q.selection().expect("the table has a row").algorithm,
        QueueAlgorithm::LockedRing
    );
    let (error, codes) = validation(
        parse(&queue_doc("q", "many", "one", "lock-free", body), "q")
            .expect_err("the locked ring blocks"),
    );
    match error {
        ValidationError::QueueProgressUnreachable {
            reachable,
            algorithm,
            otherwise,
            ..
        } => {
            assert_eq!(reachable, "blocking");
            assert_eq!(algorithm, "locked ring");
            assert!(
                otherwise.contains("<sce:sharing>owner</sce:sharing>"),
                "{otherwise}"
            );
            assert!(otherwise.contains("fullness=\"exact\""), "{otherwise}");
        }
        other => panic!("expected QueueProgressUnreachable, got {other:?}"),
    }
    assert!(matches!(
        codes.as_slice(),
        [DiagnosticCode::QueueProgressUnreachable]
    ));
}

/// A queue that evicts and declares `lock-free` is refused: until a candidate
/// is promoted the locked ring is the row that evicts, and the repair names
/// owner sharing and a queue that refuses with no close.
#[test]
fn an_evicting_queue_declared_lock_free_is_refused_until_a_candidate_is_promoted() {
    let xml = queue_doc(
        "rx_events",
        "one",
        "one",
        "lock-free",
        r#"<sce:bounded capacity="8"/><sce:on-full>evict-oldest</sce:on-full>"#,
    );
    let (error, _) = validation(parse(&xml, "rx_events").expect_err("the locked ring blocks"));
    match error {
        ValidationError::QueueProgressUnreachable { otherwise, .. } => {
            assert!(
                otherwise.contains("<sce:sharing>owner</sce:sharing>"),
                "{otherwise}"
            );
            assert!(otherwise.contains("refuse with no close"), "{otherwise}");
        }
        other => panic!("expected QueueProgressUnreachable, got {other:?}"),
    }
}

/// Every refusal by name of ADR 0157 D2, each placed on the element that asks
/// for what no row serves (row 9, where the document's body is), and each
/// naming what the document wrote that no row serves.
#[test]
fn what_no_row_serves_is_refused_by_name_on_the_element_that_asks_for_it() {
    // (producers, consumers, body, code, what the refusal names)
    for (producers, consumers, body, code, names) in [
        (
            "many",
            "one",
            r#"<sce:intrusive/><sce:on-full>drop-newest</sce:on-full>"#,
            DiagnosticCode::QueueFullPolicyNotForStorage,
            "<sce:on-full>drop-newest</sce:on-full>",
        ),
        (
            "many",
            "one",
            r#"<sce:intrusive/><sce:on-full fullness="exact">refuse</sce:on-full>"#,
            DiagnosticCode::QueueFullPolicyNotForStorage,
            "fullness=\"exact\"",
        ),
        (
            "one",
            "one",
            r#"<sce:segmented segment="8" allocator-progress="blocking"/><sce:on-full>evict-oldest</sce:on-full>"#,
            DiagnosticCode::QueueFullPolicyNotForStorage,
            "<sce:on-full>evict-oldest</sce:on-full>",
        ),
        (
            "one",
            "one",
            r#"<sce:segmented segment="8" allocator-progress="blocking"/><sce:on-full>drop-newest</sce:on-full>"#,
            DiagnosticCode::QueueFullPolicyNotForStorage,
            "<sce:on-full>drop-newest</sce:on-full>",
        ),
        (
            "many",
            "many",
            r#"<sce:segmented segment="8" allocator-progress="blocking"/><sce:participants const="2"/><sce:on-full fullness="exact">refuse</sce:on-full>"#,
            DiagnosticCode::QueueFullPolicyNotForStorage,
            "fullness=\"exact\"",
        ),
        (
            "many",
            "one",
            r#"<sce:intrusive/><sce:closable/>"#,
            DiagnosticCode::QueueCloseNotForStorage,
            "intrusive",
        ),
        (
            "one",
            "one",
            r#"<sce:segmented segment="8" allocator-progress="blocking"/><sce:closable/>"#,
            DiagnosticCode::QueueCloseNotForStorage,
            "segmented",
        ),
        (
            "many",
            "one",
            r#"<sce:bounded capacity="8"/><sce:participants const="2"/><sce:sharing>owner</sce:sharing>"#,
            DiagnosticCode::QueueOwnerQueueInTwoContexts,
            "<sce:producers>many</sce:producers>",
        ),
        (
            "one",
            "many",
            r#"<sce:bounded capacity="8"/><sce:participants const="2"/><sce:sharing>owner</sce:sharing>"#,
            DiagnosticCode::QueueOwnerQueueInTwoContexts,
            "<sce:consumers>many</sce:consumers>",
        ),
    ] {
        let located = parse(
            &queue_doc("rx_events", producers, consumers, "blocking", body),
            "rx_events",
        )
        .expect_err(body);
        assert_eq!(located.location.line, Some(9), "{body}");
        let (error, codes) = validation(located);
        let written: Vec<&str> = codes.iter().map(|c| c.as_str()).collect();
        assert_eq!(written, [code.as_str()], "{body}: {error:?}");
        let named = match error {
            ValidationError::QueueFullPolicyNotForStorage { written, .. } => written,
            ValidationError::QueueCloseNotForStorage { storage, .. } => storage,
            ValidationError::QueueOwnerQueueInTwoContexts { contexts, .. } => contexts,
            other => panic!("{body}: {other:?}"),
        };
        assert_eq!(named, names, "{body}");
    }
}

/// An `owner` queue of another storage mode takes that mode's row: no
/// sequential row of it exists, and a row correct for several contexts is
/// correct for one.
#[test]
fn an_owner_queue_of_segments_takes_the_segmented_row() {
    let xml = queue_doc(
        "q",
        "one",
        "one",
        "blocking",
        r#"<sce:segmented segment="8" allocator-progress="blocking"/><sce:sharing>owner</sce:sharing>"#,
    );
    let q = parse(&xml, "q").expect("parses");
    assert_eq!(
        q.selection().expect("the table has a row").algorithm,
        QueueAlgorithm::LinkedLamportRings
    );
}

/// A word outside each closed set is refused and the set is named.
#[test]
fn an_unknown_policy_fullness_or_sharing_word_is_refused_with_the_words_there_are() {
    for (body, attr, value) in [
        (
            r#"<sce:on-full>overwrite</sce:on-full>"#,
            "body text",
            "overwrite",
        ),
        (
            r#"<sce:on-full fullness="loose">refuse</sce:on-full>"#,
            "fullness",
            "loose",
        ),
        (
            r#"<sce:sharing>private</sce:sharing>"#,
            "body text",
            "private",
        ),
    ] {
        let xml = queue_doc(
            "q",
            "one",
            "one",
            "blocking",
            &format!(r#"<sce:bounded capacity="8"/>{body}"#),
        );
        let (error, _) = validation(parse(&xml, "q").expect_err(body));
        match error {
            ValidationError::InvalidAttribute {
                attr: got_attr,
                value: got_value,
                allowed,
                ..
            } => {
                assert_eq!((got_attr.as_str(), got_value.as_str()), (attr, value));
                assert!(allowed.len() >= 2, "{allowed:?}");
            }
            other => panic!("{body}: expected InvalidAttribute, got {other:?}"),
        }
    }
}

/// A language whose runtime does not have the rings refuses a queue that
/// selects one by name, and one that has them lowers it.
#[test]
fn a_ring_row_is_lowered_where_the_runtime_has_it_and_refused_by_name_elsewhere() {
    let xml = queue_doc(
        "frame_queue",
        "one",
        "one",
        "blocking",
        r#"<sce:bounded capacity="8"/><sce:on-full>evict-oldest</sce:on-full>"#,
    );
    for &language in Language::ALL {
        let result = compile_files(language, &go_options(), &xml, "frame_queue.scxml");
        if sce_build::forge::codegen_matrix::queue_ring_rows_in_runtime(language) {
            result.unwrap_or_else(|e| panic!("{language:?}: {:?}", e.error));
        } else {
            match generate_error(result.expect_err("refused by name")) {
                GenerateError::QueueStorageRuntimeMissing { status, .. } => {
                    assert!(status.contains("locked ring"), "{language:?}: {status}");
                }
                other => panic!("{language:?}: expected QueueStorageRuntimeMissing, got {other:?}"),
            }
        }
    }
}

/// The page of a queue names its policy, fullness, close and sharing only where
/// the document departs from the default, so a page of a queue that refuses
/// reads as it did.
#[test]
fn the_page_of_a_queue_names_what_departs_from_the_default() {
    let render = |body: &str| {
        let xml = queue_doc("q", "one", "one", "wait-free", body);
        let doc = parse_forge(&xml, label("q"))
            .expect("parses")
            .expect("a forge document");
        sce_build::forge::pseudo::render(&doc).unwrap_or_else(|e| panic!("{e}"))
    };
    let plain = render(r#"<sce:bounded capacity="4"/>"#);
    assert!(
        plain.contains("queue q of rx_event producers one consumers one progress wait-free bounded capacity const 4\n")
            || plain.trim_end().ends_with("bounded capacity const 4"),
        "{plain}"
    );
    for word in ["on-full", "fullness", "closable", "sharing"] {
        assert!(!plain.contains(word), "{word}: {plain}");
    }
    let page = render(
        r#"<sce:bounded capacity="4"/><sce:on-full fullness="exact">evict-oldest</sce:on-full><sce:closable/><sce:sharing>owner</sce:sharing>"#,
    );
    assert!(
        page.contains(
            "bounded capacity const 4 on-full evict-oldest fullness exact closable sharing owner"
        ),
        "{page}"
    );
}

// ─── Rust emit ───

fn template_dir(language: Language) -> PathBuf {
    sce_build::find_template_dir_for(language)
}

/// The element document: two `uint32` fields, `sensor` and `next`.
fn codec_doc(name: &str) -> String {
    format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}" version="1.0">
  <datamodel>
    <sce:field id="sensor" sce:type="uint32" sce:byte="0" sce:bit-size="32"/>
    <sce:field id="next" sce:type="uint32" sce:byte="4" sce:bit-size="32"/>
  </datamodel>
</scxml>"##
    )
}

/// Compile the queue with its element codec for Rust; the queue's single file
/// body.
fn compile(queue_xml: &str, queue_basename: &str) -> Result<String, Located<ForgeError>> {
    compile_for(Language::Rust, queue_xml, queue_basename)
}

/// The same for `language`.
fn compile_for(
    language: Language,
    queue_xml: &str,
    queue_basename: &str,
) -> Result<String, Located<ForgeError>> {
    let files = compile_files(
        language,
        &ForgeCompileOptions::default(),
        queue_xml,
        queue_basename,
    )?;
    Ok(files
        .into_iter()
        .map(|(_, content)| content)
        .collect::<Vec<_>>()
        .join("\n\n"))
}

/// Every file the queue's compile writes for `language`, by name.
fn compile_files(
    language: Language,
    options: &ForgeCompileOptions,
    queue_xml: &str,
    queue_basename: &str,
) -> Result<Vec<(String, String)>, Located<ForgeError>> {
    compile_files_over(
        language,
        options,
        &codec_doc("rx_event"),
        queue_xml,
        queue_basename,
    )
}

/// The same over an element document the test writes.
fn compile_files_over(
    language: Language,
    options: &ForgeCompileOptions,
    element_xml: &str,
    queue_xml: &str,
    queue_basename: &str,
) -> Result<Vec<(String, String)>, Located<ForgeError>> {
    let dir = tempdir().expect("tempdir");
    let codec_path = dir.path().join("rx_event.scxml");
    fs::write(&codec_path, element_xml).expect("write codec");
    let queue_path = dir.path().join(queue_basename);
    fs::write(&queue_path, queue_xml).expect("write queue");
    let outputs = compile_scxml_with_imports(
        &[],
        &[codec_path.as_path(), queue_path.as_path()],
        &template_dir(language),
        language,
        options,
        None,
    )?;
    let output = outputs
        .iter()
        .find(|(name, _)| name == queue_basename)
        .unwrap_or_else(|| panic!("no output for {queue_basename}"));
    Ok(output.1.files.clone())
}

fn assert_parses(label: &str, code: &str) {
    if let Err(e) = syn::parse_file(code) {
        panic!("{label}: emit does not parse as Rust: {e}\n--- code ---\n{code}");
    }
}

#[test]
fn a_lamport_ring_emits_the_spsc_runtime_type_and_no_ring_constants() {
    let xml = queue_doc(
        "frame_queue",
        "one",
        "one",
        "wait-free",
        r#"<sce:bounded capacity="8"/>"#,
    );
    let code = compile(&xml, "frame_queue.scxml").expect("spsc queue emits");
    assert_parses("lamport", &code);
    assert!(code.contains("pub const CAPACITY: usize = 8;"), "{code}");
    assert!(
        code.contains("pub type FrameQueue = Spsc<RxEvent, CAPACITY>;"),
        "{code}"
    );
    assert!(
        code.contains("use sce_forge_runtime::queue::spsc::Spsc;"),
        "{code}"
    );
    assert!(
        code.contains(r#"pub const DECLARED_PROGRESS: &str = "wait-free";"#),
        "{code}"
    );
    assert!(
        !code.contains("RING_SLOTS"),
        "a Lamport ring has no index rings:\n{code}"
    );
}

#[test]
fn an_scq_ring_is_sized_by_the_larger_of_capacity_and_participants() {
    // capacity 6 rounds to 8; participants 9 forces 16.
    for (capacity, participants, ring) in [(6, 5, 8), (4, 9, 16)] {
        let xml = queue_doc(
            "work_queue",
            "many",
            "many",
            "lock-free",
            &format!(
                r#"<sce:bounded capacity="{capacity}"/><sce:participants const="{participants}"/>"#
            ),
        );
        let code = compile(&xml, "work_queue.scxml").expect("scq queue emits");
        assert_parses("scq", &code);
        assert!(
            code.contains(&format!("pub const RING_SLOTS: usize = {ring};")),
            "capacity {capacity}, participants {participants}:\n{code}"
        );
        assert!(
            code.contains(&format!("pub const PARTICIPANTS: usize = {participants};")),
            "{code}"
        );
        assert!(
            code.contains("pub type WorkQueue = Scq<RxEvent, CAPACITY, RING_SLOTS>;"),
            "{code}"
        );
        assert!(code.contains("target_has_atomic = \"64\""), "{code}");
    }
}

/// A `shared` queue that evicts and closes emits the locked ring, typed by its
/// policy and its close, with the form over slots its caller lends and the
/// operations only its type has.
#[test]
fn an_evicting_closable_queue_emits_the_locked_ring_typed_by_its_policy_and_close() {
    let xml = queue_doc(
        "frame_queue",
        "many",
        "one",
        "blocking",
        r#"<sce:bounded capacity="4"/><sce:on-full>evict-oldest</sce:on-full><sce:closable/>"#,
    );
    let code = compile(&xml, "frame_queue.scxml").expect("a locked ring emits on Rust");
    assert_parses("locked", &code);
    for line in [
        "use sce_forge_runtime::queue::locked::LockedRing;",
        "use sce_forge_runtime::queue::locked::LockedOver;",
        "use sce_forge_runtime::queue::ring::EvictOldest;",
        "use sce_forge_runtime::queue::ring::Closable;",
        "pub type FrameQueue = LockedRing<RxEvent, CAPACITY, EvictOldest, Closable>;",
        "pub type FrameQueueOver<'s> = LockedOver<'s, RxEvent, EvictOldest, Closable>;",
        r#"pub const ON_FULL: &str = "evict-oldest";"#,
        "pub const CLOSABLE: bool = true;",
        r#"pub const PUSH_PROGRESS: &str = "blocking";"#,
        r#"pub const ALGORITHM: &str = "locked ring";"#,
        "//   close()",
        "//   lost()",
    ] {
        assert!(code.contains(line), "{line}\n{code}");
    }
}

/// An `owner` queue emits the sequential ring, wait-free on both sides, and a
/// queue with no close and no loss names neither operation.
#[test]
fn an_owner_queue_emits_the_sequential_ring_with_no_lock() {
    let xml = queue_doc(
        "frame_queue",
        "one",
        "one",
        "wait-free",
        r#"<sce:bounded capacity="8"/><sce:sharing>owner</sce:sharing>"#,
    );
    let code = compile(&xml, "frame_queue.scxml").expect("a sequential ring emits on Rust");
    assert_parses("sequential", &code);
    for line in [
        "use sce_forge_runtime::queue::sequential::SequentialRing;",
        "use sce_forge_runtime::queue::sequential::SequentialOver;",
        "use sce_forge_runtime::queue::ring::Refuse;",
        "use sce_forge_runtime::queue::ring::Open;",
        "pub type FrameQueue = SequentialRing<RxEvent, CAPACITY, Refuse, Open>;",
        "pub type FrameQueueOver<'s> = SequentialOver<'s, RxEvent, Refuse, Open>;",
        r#"pub const ON_FULL: &str = "refuse";"#,
        "pub const CLOSABLE: bool = false;",
        r#"pub const PUSH_PROGRESS: &str = "wait-free";"#,
        r#"pub const POP_PROGRESS: &str = "wait-free";"#,
        "it is no `static`",
    ] {
        assert!(code.contains(line), "{line}\n{code}");
    }
    for absent in ["//   close()", "//   lost()", "critical-section"] {
        assert!(!code.contains(absent), "{absent}\n{code}");
    }
}

fn segmented_doc(
    name: &str,
    producers: &str,
    consumers: &str,
    progress: &str,
    allocator_progress: &str,
    extra: &str,
) -> String {
    queue_doc(
        name,
        producers,
        consumers,
        progress,
        &format!(
            r#"<sce:segmented segment="6" allocator-progress="{allocator_progress}"/>{extra}"#
        ),
    )
}

#[test]
fn one_producer_and_one_consumer_over_segments_emit_linked_lamport_rings() {
    let xml = segmented_doc("frame_queue", "one", "one", "lock-free", "lock-free", "");
    let code = compile(&xml, "frame_queue.scxml").expect("a segmented queue emits on Rust");
    assert_parses("linked", &code);
    assert!(
        code.contains("use sce_forge_runtime::queue::linked::LinkedLamport;"),
        "{code}"
    );
    assert!(code.contains("pub const SEGMENT: usize = 6;"), "{code}");
    assert!(
        code.contains(
            "pub type FrameQueue<'d, A> = LinkedLamport<'d, RxEvent, SEGMENT, A, ALLOCATOR_PROGRESS_RANK>;"
        ),
        "{code}"
    );
    // The allocator's progress is the document's own and is held to by a rank the
    // runtime compares at compile time, so a weaker allocator does not build.
    assert!(
        code.contains("pub const ALLOCATOR_PROGRESS_RANK: u8 = 1;")
            && code.contains("pub const ALLOCATOR_PROGRESS: &str = \"lock-free\";"),
        "{code}"
    );
    // A push is no stronger than its allocator; the Lamport rings add nothing.
    assert!(
        code.contains("PUSH_PROGRESS: &str = \"lock-free\"")
            && code.contains("POP_PROGRESS: &str = \"wait-free\""),
        "{code}"
    );
    // No reclamation domain for one producer and one consumer, and no ring.
    assert!(
        !code.contains("HazardDomain") && !code.contains("RING_SLOTS"),
        "{code}"
    );
}

/// docs/adr/0086, section 16.3: the class a build names for the machine it
/// generates the queue for, where no deployment places it, holds a segmented
/// queue as a deployment's class does: refused on `mcu`, which has no
/// allocator to take segments from, and lowered on `ap` and with no class. A
/// class the queue's resolution states is the one read where both are given.
#[test]
fn a_segmented_queue_is_refused_on_the_class_a_build_names_for_its_machine() {
    use sce_build::mesh::deploy::PlatformClass;

    let xml = segmented_doc("frame_queue", "one", "one", "lock-free", "lock-free", "");
    let named = |class: Option<PlatformClass>| ForgeCompileOptions {
        platform_class: class,
        ..ForgeCompileOptions::default()
    };
    let located = compile_files(
        Language::Rust,
        &named(Some(PlatformClass::Mcu)),
        &xml,
        "frame_queue.scxml",
    )
    .expect_err("a machine of mcu has no allocator to bound the queue");
    match generate_error(located) {
        GenerateError::QueueSegmentedNeedsAlloc {
            queue_name,
            platform_class,
        } => {
            assert_eq!(queue_name, "frame_queue");
            assert_eq!(platform_class, "mcu");
        }
        other => panic!("expected QueueSegmentedNeedsAlloc, got {other:?}"),
    }
    for class in [Some(PlatformClass::Ap), None] {
        compile_files(Language::Rust, &named(class), &xml, "frame_queue.scxml")
            .unwrap_or_else(|e| panic!("a segmented queue emits for {class:?}: {e:?}"));
    }

    // A resolution that states `ap` for the machine is read before the class
    // the build names.
    let resolved = ForgeCompileOptions {
        queue_resolutions: Some(std::collections::HashMap::from([(
            "frame_queue".to_string(),
            sce_build::QueueResolution {
                platform_class: Some(PlatformClass::Ap),
                ..sce_build::QueueResolution::default()
            },
        )])),
        ..named(Some(PlatformClass::Mcu))
    };
    compile_files(Language::Rust, &resolved, &xml, "frame_queue.scxml")
        .unwrap_or_else(|e| panic!("the resolution's class is the one read: {e:?}"));
}

#[test]
fn a_wait_free_allocator_gives_the_linked_rings_a_wait_free_push() {
    let xml = segmented_doc("frame_queue", "one", "one", "wait-free", "wait-free", "");
    let code = compile(&xml, "frame_queue.scxml").expect("a wait-free segmented queue emits");
    assert!(
        code.contains("PUSH_PROGRESS: &str = \"wait-free\"")
            && code.contains("pub const ALLOCATOR_PROGRESS_RANK: u8 = 2;"),
        "{code}"
    );
}

#[test]
fn many_producers_over_segments_emit_lscq_with_a_hazard_domain_sized_by_participants() {
    for (producers, consumers) in [("many", "many"), ("many", "one"), ("one", "many")] {
        let xml = segmented_doc(
            "frame_queue",
            producers,
            consumers,
            "lock-free",
            "lock-free",
            r#"<sce:participants const="3"/>"#,
        );
        let code = compile(&xml, "frame_queue.scxml")
            .unwrap_or_else(|e| panic!("{producers}/{consumers} segmented queue emits: {e:?}"));
        assert_parses("lscq", &code);
        assert!(
            code.contains("use sce_forge_runtime::queue::lscq::Lscq;")
                && code.contains("use sce_forge_runtime::queue::hazard::HazardDomain;"),
            "{code}"
        );
        // Segments of six and three participants: the ring is the next power of
        // two at or above both, and the domain has a slot for every handle on
        // either side.
        assert!(
            code.contains("pub const RING_SLOTS: usize = 8;")
                && code.contains("pub const PARTICIPANTS: usize = 3;")
                && code.contains("pub const HAZARD_SLOTS: usize = 6;"),
            "{code}"
        );
        assert!(
            code.contains(
                "Lscq<'d, RxEvent, SEGMENT, RING_SLOTS, HAZARD_SLOTS, A, ALLOCATOR_PROGRESS_RANK>;"
            ),
            "{code}"
        );
        assert!(
            code.contains("pub type FrameQueueDomain = HazardDomain<HAZARD_SLOTS>;"),
            "{code}"
        );
        assert!(code.contains("target_has_atomic = \"64\""), "{code}");
    }
}

#[test]
fn a_blocking_allocator_makes_the_segmented_push_blocking_and_a_stronger_declaration_is_refused() {
    // The document says what it declares for the push and what the allocator
    // gives; a push cannot be stronger than the allocator.
    let xml = segmented_doc(
        "frame_queue",
        "many",
        "many",
        "blocking",
        "blocking",
        r#"<sce:participants const="2"/>"#,
    );
    let code = compile(&xml, "frame_queue.scxml").expect("a blocking segmented queue emits");
    assert!(
        code.contains("PUSH_PROGRESS: &str = \"blocking\"")
            && code.contains("POP_PROGRESS: &str = \"lock-free\""),
        "{code}"
    );
    let too_strong = segmented_doc(
        "frame_queue",
        "many",
        "many",
        "lock-free",
        "blocking",
        r#"<sce:participants const="2"/>"#,
    );
    let located = compile(&too_strong, "frame_queue.scxml")
        .expect_err("lock-free over a blocking allocator is refused");
    let codes: Vec<_> = located
        .error
        .to_diagnostics()
        .iter()
        .map(|d| d.code)
        .collect();
    assert!(
        matches!(codes.as_slice(), [DiagnosticCode::QueueProgressUnreachable]),
        "{codes:?}"
    );
}

#[test]
fn a_deploy_key_capacity_is_not_lowered_as_if_it_were_a_constant() {
    let xml = queue_doc(
        "frame_queue",
        "one",
        "one",
        "wait-free",
        r#"<sce:bounded source="deploy" key="machines.m.limits.frames"/>"#,
    );
    let err = compile(&xml, "frame_queue.scxml").expect_err("deploy capacity is not resolved");
    assert!(
        err.error.to_string().contains("machines.m.limits.frames"),
        "the refusal names the key: {err}"
    );
}

// ─── C++ emit ───

#[test]
fn a_lamport_ring_emits_the_cpp_runtime_type_and_no_ring_constants() {
    let xml = queue_doc(
        "frame_queue",
        "one",
        "one",
        "wait-free",
        r#"<sce:bounded capacity="8"/>"#,
    );
    let code = compile_for(Language::Cpp, &xml, "frame_queue.scxml").expect("spsc queue emits");
    assert!(
        code.contains("namespace SCE::Generated::FrameQueue {"),
        "{code}"
    );
    assert!(code.contains("#include \"sce/forge/queue.h\""), "{code}");
    assert!(code.contains("#include \"rx_event.h\""), "{code}");
    assert!(
        code.contains("inline constexpr std::size_t CAPACITY = 8;"),
        "{code}"
    );
    assert!(
        code.contains("using FrameQueue = ::SCE::Forge::Queue::Spsc<RxEventType, CAPACITY>;"),
        "{code}"
    );
    assert!(
        code.contains("DECLARED_PROGRESS = \"wait-free\";"),
        "{code}"
    );
    assert!(
        !code.contains("RING_SLOTS") && !code.contains("<atomic>"),
        "a Lamport ring has no index rings:\n{code}"
    );
}

#[test]
fn an_scq_ring_is_sized_the_same_way_in_cpp() {
    // Capacity 6 and 5 participants: the next power of two at or above both.
    let xml = queue_doc(
        "work_queue",
        "many",
        "many",
        "lock-free",
        r#"<sce:bounded capacity="6"/><sce:participants const="5"/>"#,
    );
    let code = compile_for(Language::Cpp, &xml, "work_queue.scxml").expect("scq queue emits");
    assert!(
        code.contains("inline constexpr std::size_t RING_SLOTS = 8;"),
        "{code}"
    );
    assert!(
        code.contains("inline constexpr std::size_t PARTICIPANTS = 5;"),
        "{code}"
    );
    assert!(
        code.contains(
            "using WorkQueue = ::SCE::Forge::Queue::Scq<RxEventType, CAPACITY, RING_SLOTS>;"
        ),
        "{code}"
    );
    assert!(
        code.contains("std::atomic<std::uint64_t>::is_always_lock_free"),
        "the row asserts the atomics it needs:\n{code}"
    );
    assert!(
        code.contains("WRAP_BOUND_OPS = ::SCE::Forge::Queue::kWrapBoundOps;"),
        "{code}"
    );
}

#[test]
fn one_producer_and_one_consumer_over_segments_emit_linked_lamport_rings_in_cpp() {
    let xml = segmented_doc("frame_queue", "one", "one", "lock-free", "lock-free", "");
    let code = compile_for(Language::Cpp, &xml, "frame_queue.scxml")
        .expect("a segmented queue emits on C++");
    assert!(
        code.contains("#include \"sce/forge/queue_segmented.h\""),
        "{code}"
    );
    assert!(
        code.contains("inline constexpr std::size_t SEGMENT = 6;"),
        "{code}"
    );
    assert!(
        code.contains("template <typename A>\nusing FrameQueue = ::SCE::Forge::Queue::LinkedLamport<RxEventType, SEGMENT, A, ALLOCATOR_PROGRESS>;"),
        "{code}"
    );
    // The allocator's progress is the document's own and is held to by an
    // enumerator the runtime compares at compile time, so a weaker allocator does
    // not build.
    assert!(
        code.contains("ALLOCATOR_PROGRESS = ::SCE::Forge::Queue::Progress::LockFree;")
            && code.contains("ALLOCATOR_PROGRESS_WORD = \"lock-free\";"),
        "{code}"
    );
    assert!(
        code.contains("PUSH_PROGRESS = \"lock-free\"")
            && code.contains("POP_PROGRESS = \"wait-free\""),
        "{code}"
    );
    // No reclamation domain for one producer and one consumer, and no ring.
    assert!(
        !code.contains("HazardDomain") && !code.contains("RING_SLOTS"),
        "{code}"
    );
}

#[test]
fn many_producers_over_segments_emit_lscq_with_a_hazard_domain_in_cpp() {
    for (producers, consumers) in [("many", "many"), ("many", "one"), ("one", "many")] {
        let xml = segmented_doc(
            "frame_queue",
            producers,
            consumers,
            "lock-free",
            "lock-free",
            r#"<sce:participants const="3"/>"#,
        );
        let code = compile_for(Language::Cpp, &xml, "frame_queue.scxml")
            .unwrap_or_else(|e| panic!("{producers}/{consumers} segmented queue emits: {e:?}"));
        assert!(
            code.contains("inline constexpr std::size_t RING_SLOTS = 8;")
                && code.contains("inline constexpr std::size_t PARTICIPANTS = 3;")
                && code.contains("inline constexpr std::size_t HAZARD_SLOTS = 6;"),
            "{code}"
        );
        assert!(
            code.contains(
                "::SCE::Forge::Queue::Lscq<RxEventType, SEGMENT, RING_SLOTS, HAZARD_SLOTS, A, ALLOCATOR_PROGRESS>;"
            ),
            "{code}"
        );
        assert!(
            code.contains(
                "using FrameQueueDomain = ::SCE::Forge::Queue::HazardDomain<HAZARD_SLOTS>;"
            ),
            "{code}"
        );
        assert!(
            code.contains("std::atomic<std::uint64_t>::is_always_lock_free"),
            "{code}"
        );
    }
}

// ─── Go emit ───

const GO_PREFIX: &str = "github.com/acme/project/generated";

fn go_options() -> ForgeCompileOptions {
    ForgeCompileOptions {
        go_module_prefix: Some(GO_PREFIX.to_string()),
        ..ForgeCompileOptions::default()
    }
}

#[test]
fn a_lamport_ring_emits_a_go_package_over_the_spsc_runtime_and_no_companion() {
    let xml = queue_doc(
        "frame_queue",
        "one",
        "one",
        "wait-free",
        r#"<sce:bounded capacity="8"/>"#,
    );
    let files = compile_files(Language::Go, &go_options(), &xml, "frame_queue.scxml")
        .expect("spsc queue emits");
    let names: Vec<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["frame_queue.go"], "a Lamport row has no companion");
    let code = &files[0].1;
    assert!(code.contains("package frame_queue\n"), "{code}");
    assert!(
        code.contains("\t\"github.com/newmassrael/sce-forge-runtime/queue\"\n"),
        "{code}"
    );
    assert!(
        code.contains(&format!("\t\"{GO_PREFIX}/rx_event\"\n")),
        "{code}"
    );
    assert!(code.contains("const Capacity = 8\n"), "{code}");
    assert!(
        code.contains("type FrameQueue = queue.Spsc[rx_event.RxEvent]\n"),
        "{code}"
    );
    assert!(
        code.contains("queue.NewSpsc[rx_event.RxEvent](Capacity)"),
        "{code}"
    );
    assert!(
        !code.contains("//go:build") && !code.contains("RingSlots"),
        "a Lamport ring has no build constraint and no index rings:\n{code}"
    );
}

#[test]
fn an_scq_row_is_constrained_to_the_architectures_the_runtime_lists_and_has_a_companion() {
    let xml = queue_doc(
        "work_queue",
        "many",
        "many",
        "lock-free",
        r#"<sce:bounded capacity="6"/><sce:participants const="5"/>"#,
    );
    let files = compile_files(Language::Go, &go_options(), &xml, "work_queue.scxml")
        .expect("scq queue emits");
    let names: Vec<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["work_queue.go", "work_queue_unsupported.go"]);

    let constraint = QUEUE_SCQ_GO_ARCHITECTURES.join(" || ");
    let (code, companion) = (&files[0].1, &files[1].1);
    assert!(
        code.contains(&format!(
            "\n//go:build {constraint}\n\npackage work_queue\n"
        )),
        "the SCQ file names the architectures it can be built on:\n{code}"
    );
    assert!(code.contains("const RingSlots = 8\n"), "{code}");
    assert!(code.contains("const Participants = 5\n"), "{code}");
    assert!(
        code.contains("type WorkQueue = queue.Scq[rx_event.RxEvent]\n"),
        "{code}"
    );
    assert!(
        code.contains("queue.NewScq[rx_event.RxEvent](Capacity, RingSlots)"),
        "{code}"
    );
    assert!(
        companion.contains(&format!(
            "\n//go:build !({constraint})\n\npackage work_queue\n"
        )),
        "the companion holds the negated constraint:\n{companion}"
    );
    assert!(
        companion.contains(
            "var _ = THE_SCQ_QUEUE_NEEDS_NATIVE_64_BIT_ATOMICS_WHICH_THIS_GOARCH_DOES_NOT_HAVE"
        ),
        "the companion fails to compile and names the reason:\n{companion}"
    );
}

/// The generator and the runtime state the architectures an SCQ row can be
/// built on in two places, and this holds them equal: a row the generator
/// writes for an architecture the runtime has no SCQ for would fail to compile
/// with a missing type, the failure the companion exists to prevent.
#[test]
fn the_generators_scq_architectures_are_the_runtimes() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("backends/go/forge-runtime/queue/scq.go");
    let source =
        fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let constraint: Vec<&str> = source
        .lines()
        .filter_map(|line| line.strip_prefix("//go:build "))
        .collect();
    assert_eq!(
        constraint,
        [QUEUE_SCQ_GO_ARCHITECTURES.join(" || ")],
        "scq.go carries one build constraint, the generator's list"
    );
}

#[test]
fn a_go_queue_without_a_module_prefix_is_refused_not_guessed() {
    let xml = queue_doc(
        "frame_queue",
        "one",
        "one",
        "wait-free",
        r#"<sce:bounded capacity="8"/>"#,
    );
    let located = compile_for(Language::Go, &xml, "frame_queue.scxml")
        .expect_err("the element's package cannot be imported without a prefix");
    match located.error {
        ForgeError::Generate(boxed) => match *boxed {
            GenerateError::InvalidConfig(message) => {
                assert!(
                    message.contains("queue 'frame_queue'") && message.contains("go_module_prefix"),
                    "{message}"
                );
            }
            other => panic!("expected InvalidConfig, got {other:?}"),
        },
        other => panic!("expected a generate error, got {other:?}"),
    }
}

/// ADR 0157 D3 on Go: a `shared` queue that evicts and closes wraps the
/// runtime's locked ring in a type of the package's own, whose push and pop
/// answer only the arms its policy and close can produce, over its own slots and
/// over lent ones; an `owner` queue that refuses wraps the sequential ring with
/// no close and no loss count.
#[test]
fn a_go_ring_row_wraps_the_runtimes_ring_and_answers_only_its_own_arms() {
    let xml = queue_doc(
        "frame_queue",
        "many",
        "one",
        "blocking",
        r#"<sce:bounded capacity="4"/><sce:on-full>evict-oldest</sce:on-full><sce:closable/>"#,
    );
    let files = compile_files(Language::Go, &go_options(), &xml, "frame_queue.scxml")
        .expect("a locked ring emits on Go");
    let names: Vec<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["frame_queue.go"], "a ring row has no companion");
    let code = &files[0].1;
    for line in [
        "const Capacity = 4\n",
        "const OnFull = queue.EvictOldest\n",
        "const OnFullWord = \"evict-oldest\"\n",
        "const Closable = true\n",
        "const Pushed = Push(queue.RingPushed)\n",
        "const Evicted = Push(queue.RingEvicted)\n",
        "const PushClosed = Push(queue.RingClosed)\n",
        "const PopClosed = Pop(queue.RingPopClosed)\n",
        "\tring *queue.LockedRing[rx_event.RxEvent]\n",
        "queue.NewLockedRing[rx_event.RxEvent](Capacity, OnFull)",
        "queue.NewLockedRingOver(slots, capacity, OnFull)",
        "func (q *FrameQueue) TryPush(value rx_event.RxEvent) (Push, rx_event.RxEvent) {",
        "func (q *FrameQueue) TryPop() (rx_event.RxEvent, Pop) {",
        "func (q *FrameQueue) Close() { q.ring.Close() }",
        "func (q *FrameQueue) Lost() uint64 { return q.ring.Lost() }",
        "func (q *FrameQueue) Drain(into func(rx_event.RxEvent)) { q.ring.Drain(into) }",
    ] {
        assert!(code.contains(line), "{line}\n{code}");
    }
    for absent in ["const Full =", "const Dropped =", "//go:build", "RingSlots"] {
        assert!(!code.contains(absent), "{absent}\n{code}");
    }

    let xml = queue_doc(
        "frame_queue",
        "one",
        "one",
        "wait-free",
        r#"<sce:bounded capacity="8"/><sce:sharing>owner</sce:sharing>"#,
    );
    let files = compile_files(Language::Go, &go_options(), &xml, "frame_queue.scxml")
        .expect("a sequential ring emits on Go");
    let code = &files[0].1;
    for line in [
        "const OnFull = queue.Refuse\n",
        "const Closable = false\n",
        "const Full = Push(queue.RingFull)\n",
        "\tring *queue.SequentialRing[rx_event.RxEvent]\n",
        "queue.NewSequentialRing[rx_event.RxEvent](Capacity, OnFull)",
        "func (q *FrameQueue) TryPop() (rx_event.RxEvent, bool) {",
        "return value, answer == queue.RingPopped",
    ] {
        assert!(code.contains(line), "{line}\n{code}");
    }
    for absent in [
        "PushClosed",
        "func (q *FrameQueue) Close()",
        "Lost()",
        "type Pop ",
    ] {
        assert!(!code.contains(absent), "{absent}\n{code}");
    }
}

#[test]
fn a_storage_the_go_runtime_lacks_is_refused_by_name() {
    let located = compile_files(
        Language::Go,
        &go_options(),
        &resource("queue_intrusive_mpsc.scxml"),
        "queue_intrusive_mpsc.scxml",
    )
    .expect_err("a storage without a runtime is refused");
    match located.error {
        ForgeError::Generate(boxed) => match *boxed {
            GenerateError::QueueStorageRuntimeMissing {
                language, storage, ..
            } => {
                assert_eq!(language, "go");
                assert_eq!(storage, "intrusive");
            }
            other => panic!("expected QueueStorageRuntimeMissing, got {other:?}"),
        },
        other => panic!("expected a generate error, got {other:?}"),
    }
}

#[test]
fn one_producer_and_one_consumer_over_segments_emit_linked_lamport_rings_in_go() {
    let xml = segmented_doc("frame_queue", "one", "one", "lock-free", "lock-free", "");
    let files = compile_files(Language::Go, &go_options(), &xml, "frame_queue.scxml")
        .expect("a segmented queue emits on Go");
    let names: Vec<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["frame_queue.go"], "linked rings have no companion");
    let code = &files[0].1;
    assert!(code.contains("const Segment = 6\n"), "{code}");
    assert!(
        code.contains("type FrameQueue = queue.LinkedLamport[rx_event.RxEvent]\n"),
        "{code}"
    );
    assert!(
        code.contains("const AllocatorProgress = queue.LockFree\n")
            && code.contains("AllocatorProgressWord = \"lock-free\""),
        "{code}"
    );
    assert!(
        code.contains("func NewFrameQueue(allocator queue.SegmentAllocator) (*FrameQueue, bool)")
            && code.contains(
                "queue.NewLinkedLamport[rx_event.RxEvent](Segment, allocator, AllocatorProgress)"
            ),
        "{code}"
    );
    // No ring, no architecture constraint and no capacity.
    assert!(
        !code.contains("RingSlots")
            && !code.contains("//go:build")
            && !code.contains("const Capacity"),
        "{code}"
    );
}

#[test]
fn many_producers_over_segments_emit_lscq_under_the_scq_architectures_in_go() {
    let xml = segmented_doc(
        "frame_queue",
        "many",
        "many",
        "lock-free",
        "lock-free",
        r#"<sce:participants const="3"/>"#,
    );
    let files = compile_files(Language::Go, &go_options(), &xml, "frame_queue.scxml")
        .expect("a segmented queue emits on Go");
    let names: Vec<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        ["frame_queue.go", "frame_queue_unsupported.go"],
        "a list of SCQ rings has the SCQ row's companion"
    );
    let code = &files[0].1;
    assert!(
        code.contains("const RingSlots = 8\n") && code.contains("const Participants = 3\n"),
        "{code}"
    );
    assert!(
        code.contains("type FrameQueue = queue.Lscq[rx_event.RxEvent]\n"),
        "{code}"
    );
    assert!(
        code.contains(
            "queue.NewLscq[rx_event.RxEvent](Segment, RingSlots, allocator, AllocatorProgress)"
        ),
        "{code}"
    );
    assert!(code.contains("//go:build "), "{code}");
}

/// ADR 0157 D3 on Python: a ring row is the runtime's `LockedRing` or
/// `SequentialRing` with the document's policy and no handles, and an `owner`
/// queue's sequential ring takes no lock, so it is `wait-free` on Python too.
#[test]
fn a_python_ring_row_names_the_runtimes_ring_and_an_owner_queue_is_wait_free() {
    let xml = queue_doc(
        "frame_queue",
        "many",
        "one",
        "blocking",
        r#"<sce:bounded capacity="4"/><sce:on-full>evict-oldest</sce:on-full><sce:closable/>"#,
    );
    let code = compile_for(Language::Python, &xml, "frame_queue.scxml")
        .expect("a locked ring emits on Python");
    for line in [
        "from sce_forge_runtime.queue import LockedRing, OnFull\n",
        "CAPACITY: Final[int] = 4\n",
        "ON_FULL: Final[OnFull] = OnFull.EVICT_OLDEST\n",
        "ON_FULL_WORD: Final[str] = \"evict-oldest\"\n",
        "CLOSABLE: Final[bool] = True\n",
        "FrameQueue = LockedRing[RxEvent]\n",
        "    return LockedRing(CAPACITY, ON_FULL)\n",
        "    return LockedRing(capacity, ON_FULL, slots=slots)\n",
    ] {
        assert!(code.contains(line), "{line}\n{code}");
    }
    for absent in [
        "PRODUCER_PLACES",
        "PARTICIPANTS",
        "from sce_forge_runtime.queue import Queue",
    ] {
        assert!(!code.contains(absent), "{absent}\n{code}");
    }

    let xml = queue_doc(
        "frame_queue",
        "one",
        "one",
        "wait-free",
        r#"<sce:bounded capacity="8"/><sce:on-full>drop-newest</sce:on-full><sce:sharing>owner</sce:sharing>"#,
    );
    let code = compile_for(Language::Python, &xml, "frame_queue.scxml")
        .expect("an owner queue is wait-free on Python: the sequential ring takes no lock");
    for line in [
        "FrameQueue = SequentialRing[RxEvent]\n",
        "PUSH_PROGRESS: Final[str] = \"wait-free\"\n",
        "POP_PROGRESS: Final[str] = \"wait-free\"\n",
        "ON_FULL: Final[OnFull] = OnFull.DROP_NEWEST\n",
        "CLOSABLE: Final[bool] = False\n",
    ] {
        assert!(code.contains(line), "{line}\n{code}");
    }
    assert!(!code.contains("compare-and-swap"), "{code}");
}

// ─── Swift emit of a ring ───

/// A Swift ring row names the runtime's ring, builds it with the document's
/// policy, and offers lent slots only for the sequential ring.
#[test]
fn a_swift_ring_row_names_the_runtimes_ring_and_lends_slots_only_to_the_sequential_one() {
    let xml = queue_doc(
        "frame_queue",
        "many",
        "one",
        "blocking",
        r#"<sce:bounded capacity="4"/><sce:on-full>evict-oldest</sce:on-full><sce:closable/>"#,
    );
    let code = compile_for(Language::Swift, &xml, "frame_queue.scxml")
        .expect("a locked ring emits on Swift");
    for line in [
        "    public static let capacity: Int = 4\n",
        "    public static let onFull: QueueOnFull = .evictOldest\n",
        "    public static let onFullWord: String = \"evict-oldest\"\n",
        "    public static let closable: Bool = true\n",
        "public typealias FrameQueue = LockedRing<RxEvent>\n",
        "    LockedRing<RxEvent>(capacity: FrameQueueContract.capacity, onFull: FrameQueueContract.onFull)\n",
    ] {
        assert!(code.contains(line), "{line}\n{code}");
    }
    for absent in ["(over slots:", "producer()", "ringSlots"] {
        assert!(!code.contains(absent), "{absent}\n{code}");
    }

    let xml = queue_doc(
        "frame_queue",
        "one",
        "one",
        "wait-free",
        r#"<sce:bounded capacity="8"/><sce:on-full>drop-newest</sce:on-full><sce:sharing>owner</sce:sharing>"#,
    );
    let code = compile_for(Language::Swift, &xml, "frame_queue.scxml")
        .expect("an owner queue emits on Swift");
    for line in [
        "public typealias FrameQueue = SequentialRing<RxEvent>\n",
        "    public static let onFull: QueueOnFull = .dropNewest\n",
        "    public static let closable: Bool = false\n",
        "    public static let pushProgress: String = \"wait-free\"\n",
        "public func makeFrameQueue(over slots: UnsafeMutableBufferPointer<RxEvent?>, capacity: Int) -> FrameQueue? {\n",
    ] {
        assert!(code.contains(line), "{line}\n{code}");
    }
    assert!(
        !code.contains("close()"),
        "a queue with no close names none: {code}"
    );
}

// ─── C++ emit of a ring ───

/// A C++ ring row names the runtime's ring with the document's policy and
/// close as its template arguments, and includes the rings' header.
#[test]
fn a_cpp_ring_row_names_the_runtimes_ring_with_the_documents_policy_and_close() {
    let xml = queue_doc(
        "frame_queue",
        "many",
        "one",
        "blocking",
        r#"<sce:bounded capacity="4"/><sce:on-full>evict-oldest</sce:on-full><sce:closable/>"#,
    );
    let code =
        compile_for(Language::Cpp, &xml, "frame_queue.scxml").expect("a locked ring emits on C++");
    for line in [
        "#include \"sce/forge/queue_rings.h\"\n",
        "inline constexpr std::size_t CAPACITY = 4;\n",
        "inline constexpr ::SCE::Forge::Queue::OnFull ON_FULL = ::SCE::Forge::Queue::OnFull::EvictOldest;\n",
        "inline constexpr std::string_view ON_FULL_WORD = \"evict-oldest\";\n",
        "inline constexpr bool CLOSABLE = true;\n",
        "#include <mutex>\n",
        "using FrameQueue = ::SCE::Forge::Queue::LockedRing<RxEventType, CAPACITY, ON_FULL, CLOSABLE, std::mutex>;\n",
        "inline constexpr std::size_t STORAGE_BYTES = sizeof(FrameQueue);\n",
        "using FrameQueueSlot = ::SCE::Forge::Queue::RingSlot<RxEventType>;\n",
        "using FrameQueueOver = ::SCE::Forge::Queue::LockedRingOver<RxEventType, ON_FULL, CLOSABLE, std::mutex>;\n",
    ] {
        assert!(code.contains(line), "{line}\n{code}");
    }
    for absent in ["RING_SLOTS", "producer()", "#include <atomic>"] {
        assert!(!code.contains(absent), "{absent}\n{code}");
    }

    let xml = queue_doc(
        "frame_queue",
        "one",
        "one",
        "wait-free",
        r#"<sce:bounded capacity="8"/><sce:on-full>drop-newest</sce:on-full><sce:sharing>owner</sce:sharing>"#,
    );
    let code =
        compile_for(Language::Cpp, &xml, "frame_queue.scxml").expect("an owner queue emits on C++");
    for line in [
        "using FrameQueue = ::SCE::Forge::Queue::SequentialRing<RxEventType, CAPACITY, ON_FULL, CLOSABLE>;\n",
        "using FrameQueueOver = ::SCE::Forge::Queue::SequentialRingOver<RxEventType, ON_FULL, CLOSABLE>;\n",
        "inline constexpr ::SCE::Forge::Queue::OnFull ON_FULL = ::SCE::Forge::Queue::OnFull::DropNewest;\n",
        "inline constexpr bool CLOSABLE = false;\n",
        "inline constexpr std::string_view PUSH_PROGRESS = \"wait-free\";\n",
    ] {
        assert!(code.contains(line), "{line}\n{code}");
    }
    assert!(
        !code.contains("close()"),
        "a queue with no close names none: {code}"
    );
    assert!(
        !code.contains("#include <mutex>"),
        "a queue one context owns takes no lock: {code}"
    );
}

// ─── Python emit of a segmented queue ───

#[test]
fn a_segmented_queue_emits_a_python_module_over_the_single_lock_segment_list() {
    for (producers, consumers, extra, places) in [
        ("one", "one", "", ("1", "1")),
        (
            "many",
            "many",
            r#"<sce:participants const="5"/>"#,
            ("PARTICIPANTS", "PARTICIPANTS"),
        ),
    ] {
        let xml = segmented_doc(
            "frame_queue",
            producers,
            consumers,
            "blocking",
            "blocking",
            extra,
        );
        let code = compile_for(Language::Python, &xml, "frame_queue.scxml")
            .unwrap_or_else(|e| panic!("{producers}/{consumers} segmented queue emits: {e:?}"));
        assert!(
            code.contains(
                "from sce_forge_runtime.queue import Progress, SegmentAllocator, SegmentedQueue"
            ),
            "{code}"
        );
        assert!(code.contains("SEGMENT: Final[int] = 6"), "{code}");
        assert!(
            code.contains("ALLOCATOR_PROGRESS: Final[Progress] = Progress.BLOCKING"),
            "{code}"
        );
        assert!(
            code.contains(&format!("PRODUCER_PLACES: Final[int] = {}", places.0))
                && code.contains(&format!("CONSUMER_PLACES: Final[int] = {}", places.1)),
            "{code}"
        );
        assert!(
            code.contains("FrameQueue = SegmentedQueue[RxEvent]")
                && code.contains("def new_frame_queue(allocator: SegmentAllocator) -> Optional[FrameQueue]:")
                && code.contains("SegmentedQueue.create(SEGMENT, allocator, ALLOCATOR_PROGRESS, PRODUCER_PLACES, CONSUMER_PLACES)"),
            "{code}"
        );
        assert!(
            code.contains("PUSH_PROGRESS: Final[str] = \"blocking\"") && !code.contains("CAPACITY"),
            "{code}"
        );
    }
}

// ─── Kotlin emit ───

/// ADR 0157 D3 on Kotlin: a ring row is the runtime's `LockedRing` or
/// `SequentialRing` over the element, built with the document's policy, over its
/// own slots and over lent ones.
#[test]
fn a_kotlin_ring_row_names_the_runtimes_ring_and_the_documents_policy() {
    let xml = queue_doc(
        "frame_queue",
        "many",
        "one",
        "blocking",
        r#"<sce:bounded capacity="4"/><sce:on-full>evict-oldest</sce:on-full><sce:closable/>"#,
    );
    let code = compile_for(Language::Kotlin, &xml, "frame_queue.scxml")
        .expect("a locked ring emits on Kotlin");
    for line in [
        "import com.sce.forge.runtime.queue.LockedRing\n",
        "import com.sce.forge.runtime.queue.OnFull\n",
        "const val CAPACITY: Int = 4\n",
        "val ON_FULL: OnFull = OnFull.EvictOldest\n",
        "const val ON_FULL_WORD: String = \"evict-oldest\"\n",
        "const val CLOSABLE: Boolean = true\n",
        "typealias FrameQueue = LockedRing<RxEvent>\n",
        "fun newFrameQueue(): FrameQueue = LockedRing(CAPACITY, ON_FULL)\n",
        "fun newFrameQueueOver(slots: Array<Any?>, capacity: Int): FrameQueue? =\n    LockedRing.over(slots, capacity, ON_FULL)\n",
    ] {
        assert!(code.contains(line), "{line}\n{code}");
    }
    let xml = queue_doc(
        "frame_queue",
        "one",
        "one",
        "wait-free",
        r#"<sce:bounded capacity="8"/><sce:on-full>drop-newest</sce:on-full><sce:sharing>owner</sce:sharing>"#,
    );
    let code = compile_for(Language::Kotlin, &xml, "frame_queue.scxml")
        .expect("a sequential ring emits on Kotlin");
    for line in [
        "typealias FrameQueue = SequentialRing<RxEvent>\n",
        "val ON_FULL: OnFull = OnFull.DropNewest\n",
        "const val CLOSABLE: Boolean = false\n",
        "const val PUSH_PROGRESS: String = \"wait-free\"\n",
    ] {
        assert!(code.contains(line), "{line}\n{code}");
    }
}

#[test]
fn a_lamport_ring_emits_a_kotlin_file_over_the_spsc_runtime_and_no_ring_constants() {
    let xml = queue_doc(
        "frame_queue",
        "one",
        "one",
        "wait-free",
        r#"<sce:bounded capacity="8"/>"#,
    );
    let code = compile_for(Language::Kotlin, &xml, "frame_queue.scxml").expect("spsc queue emits");
    assert!(
        code.contains("package com.sce.generated.frame_queue"),
        "{code}"
    );
    assert!(
        code.contains("import com.sce.forge.runtime.queue.Spsc"),
        "{code}"
    );
    assert!(
        code.contains("import com.sce.generated.rx_event.RxEvent"),
        "{code}"
    );
    assert!(code.contains("const val CAPACITY: Int = 8"), "{code}");
    assert!(
        code.contains("typealias FrameQueue = Spsc<RxEvent>"),
        "{code}"
    );
    assert!(code.contains("Spsc(CAPACITY)"), "{code}");
    assert!(
        !code.contains("os.arch") && !code.contains("SCQ_ARCHITECTURES"),
        "a Lamport ring has no 64-bit entries to check for:\n{code}"
    );
    assert!(
        code.contains("const val DECLARED_PROGRESS: String = \"wait-free\""),
        "{code}"
    );
    assert!(
        !code.contains("RING_SLOTS") && !code.contains("PARTICIPANTS"),
        "a Lamport ring has no index rings:\n{code}"
    );
}

#[test]
fn an_scq_ring_is_sized_the_same_way_in_kotlin() {
    // Capacity 6 and 5 participants: the next power of two at or above both.
    let xml = queue_doc(
        "work_queue",
        "many",
        "many",
        "lock-free",
        r#"<sce:bounded capacity="6"/><sce:participants const="5"/>"#,
    );
    let code = compile_for(Language::Kotlin, &xml, "work_queue.scxml").expect("scq queue emits");
    assert!(code.contains("const val RING_SLOTS: Int = 8"), "{code}");
    assert!(code.contains("const val PARTICIPANTS: Int = 5"), "{code}");
    assert!(
        code.contains("typealias WorkQueue = Scq<RxEvent>"),
        "{code}"
    );
    assert!(code.contains("Scq(CAPACITY, RING_SLOTS)"), "{code}");
    for architecture in QUEUE_SCQ_JVM_ARCHITECTURES {
        assert!(
            code.contains(&format!("\"{architecture}\",")),
            "SCQ_ARCHITECTURES lists {architecture}:\n{code}"
        );
    }
    let constructor = code
        .split("fun newWorkQueue()")
        .nth(1)
        .unwrap_or_else(|| panic!("the factory is emitted:\n{code}"));
    assert!(
        constructor.contains("requireLockFree64BitAtomics()")
            && constructor.find("requireLockFree64BitAtomics()")
                < constructor.find("Scq(CAPACITY, RING_SLOTS)"),
        "construction checks the processor before it builds the ring:\n{code}"
    );
    assert!(
        code.contains("const val WRAP_BOUND_OPS: Long = RUNTIME_WRAP_BOUND_OPS"),
        "{code}"
    );
}

#[test]
fn one_producer_and_one_consumer_over_segments_emit_linked_lamport_rings_in_kotlin() {
    let xml = segmented_doc("frame_queue", "one", "one", "lock-free", "lock-free", "");
    let code = compile_for(Language::Kotlin, &xml, "frame_queue.scxml")
        .expect("a segmented queue emits on Kotlin");
    assert!(code.contains("const val SEGMENT: Int = 6"), "{code}");
    assert!(
        code.contains("typealias FrameQueue = LinkedLamport<RxEvent>"),
        "{code}"
    );
    // The allocator's progress is the document's own and is held to when the
    // queue is built, so a weaker allocator does not build.
    assert!(
        code.contains("val ALLOCATOR_PROGRESS: Progress = Progress.LockFree")
            && code.contains("ALLOCATOR_PROGRESS_WORD: String = \"lock-free\""),
        "{code}"
    );
    assert!(
        code.contains("PUSH_PROGRESS: String = \"lock-free\"")
            && code.contains("POP_PROGRESS: String = \"wait-free\""),
        "{code}"
    );
    assert!(
        code.contains("fun newFrameQueue(allocator: SegmentAllocator): FrameQueue?")
            && code.contains("LinkedLamport.create(SEGMENT, allocator, ALLOCATOR_PROGRESS)"),
        "{code}"
    );
    // One producer and one consumer have no ring to size, no processor to check
    // and no capacity.
    assert!(
        !code.contains("RING_SLOTS")
            && !code.contains("requireLockFree64BitAtomics")
            && !code.contains("const val CAPACITY"),
        "{code}"
    );
}

#[test]
fn many_producers_over_segments_emit_lscq_in_kotlin() {
    for (producers, consumers) in [("many", "many"), ("many", "one"), ("one", "many")] {
        let xml = segmented_doc(
            "frame_queue",
            producers,
            consumers,
            "lock-free",
            "lock-free",
            r#"<sce:participants const="3"/>"#,
        );
        let code = compile_for(Language::Kotlin, &xml, "frame_queue.scxml")
            .unwrap_or_else(|e| panic!("{producers}/{consumers} segmented queue emits: {e:?}"));
        assert!(
            code.contains("const val RING_SLOTS: Int = 8")
                && code.contains("const val PARTICIPANTS: Int = 3"),
            "{code}"
        );
        assert!(
            code.contains("typealias FrameQueue = Lscq<RxEvent>"),
            "{code}"
        );
        // Each ring's entries are 64-bit atomics, so the processor is checked
        // before the first ring is built.
        let constructor = code
            .split("fun newFrameQueue(")
            .nth(1)
            .unwrap_or_else(|| panic!("the factory is emitted:\n{code}"));
        assert!(
            constructor.contains("requireLockFree64BitAtomics()")
                && constructor.find("requireLockFree64BitAtomics()")
                    < constructor
                        .find("Lscq.create(SEGMENT, RING_SLOTS, allocator, ALLOCATOR_PROGRESS)"),
            "construction checks the processor before it builds a ring:\n{code}"
        );
        // A collected runtime has no reclamation domain.
        assert!(!code.contains("HAZARD_SLOTS"), "{code}");
    }
}

#[test]
fn a_blocking_allocator_makes_the_segmented_push_blocking_in_kotlin() {
    let xml = segmented_doc("frame_queue", "one", "one", "blocking", "blocking", "");
    let code = compile_for(Language::Kotlin, &xml, "frame_queue.scxml")
        .expect("a blocking segmented queue emits on Kotlin");
    assert!(
        code.contains("val ALLOCATOR_PROGRESS: Progress = Progress.Blocking")
            && code.contains("PUSH_PROGRESS: String = \"blocking\""),
        "{code}"
    );
}

#[test]
fn a_storage_the_kotlin_runtime_lacks_is_refused_by_name() {
    let located = compile_for(
        Language::Kotlin,
        &resource("queue_intrusive_mpsc.scxml"),
        "queue_intrusive_mpsc.scxml",
    )
    .expect_err("a storage without a runtime is refused");
    match located.error {
        ForgeError::Generate(boxed) => match *boxed {
            GenerateError::QueueStorageRuntimeMissing {
                language, storage, ..
            } => {
                assert_eq!(language, "kotlin");
                assert_eq!(storage, "intrusive");
            }
            other => panic!("expected QueueStorageRuntimeMissing, got {other:?}"),
        },
        other => panic!("expected a generate error, got {other:?}"),
    }
}

// ─── Python emit ───

#[test]
fn a_blocking_queue_emits_a_python_module_over_the_single_lock_runtime_for_any_row() {
    for (producers, consumers, extra, places) in [
        ("one", "one", "", ("1", "1")),
        (
            "many",
            "many",
            r#"<sce:participants const="5"/>"#,
            ("PARTICIPANTS", "PARTICIPANTS"),
        ),
        (
            "many",
            "one",
            r#"<sce:participants const="3"/>"#,
            ("PARTICIPANTS", "1"),
        ),
    ] {
        let xml = queue_doc(
            "frame_queue",
            producers,
            consumers,
            "blocking",
            &format!(r#"<sce:bounded capacity="8"/>{extra}"#),
        );
        let code = compile_for(Language::Python, &xml, "frame_queue.scxml")
            .unwrap_or_else(|e| panic!("{producers}/{consumers} blocking queue emits: {e:?}"));
        assert!(
            code.contains("from sce_forge_runtime.queue import Queue"),
            "{code}"
        );
        assert!(code.contains("from .rx_event import RxEvent"), "{code}");
        assert!(code.contains("CAPACITY: Final[int] = 8"), "{code}");
        assert!(
            code.contains(&format!("PRODUCER_PLACES: Final[int] = {}", places.0)),
            "{code}"
        );
        assert!(
            code.contains(&format!("CONSUMER_PLACES: Final[int] = {}", places.1)),
            "{code}"
        );
        assert!(code.contains("FrameQueue = Queue[RxEvent]"), "{code}");
        assert!(
            code.contains("PUSH_PROGRESS: Final[str] = \"blocking\"")
                && code.contains("POP_PROGRESS: Final[str] = \"blocking\""),
            "one lock makes every row blocking:\n{code}"
        );
        assert!(!code.contains("RING_SLOTS"), "{code}");
    }
}

#[test]
fn a_progress_the_python_backend_cannot_give_is_refused_by_name_at_the_row_that_declares_it() {
    for (producers, consumers, progress, extra) in [
        ("one", "one", "wait-free", ""),
        (
            "many",
            "many",
            "lock-free",
            r#"<sce:participants const="3"/>"#,
        ),
    ] {
        let xml = queue_doc(
            "frame_queue",
            producers,
            consumers,
            progress,
            &format!(r#"<sce:bounded capacity="8"/>{extra}"#),
        );
        let located = compile_for(Language::Python, &xml, "frame_queue.scxml")
            .expect_err("a progress the backend cannot give is refused");
        let row = row_text(&located, &xml);
        assert!(
            row.contains("<sce:progress>"),
            "{progress}: the refusal is placed on the progress row, not {row}"
        );
        match located.error {
            ForgeError::Generate(boxed) => match *boxed {
                GenerateError::QueueProgressUnreachableOnBackend {
                    declared,
                    reachable,
                    language,
                    ..
                } => {
                    assert_eq!(declared, progress);
                    assert_eq!(reachable, "blocking");
                    assert_eq!(language, "python");
                }
                other => panic!("expected QueueProgressUnreachableOnBackend, got {other:?}"),
            },
            other => panic!("expected a generate error, got {other:?}"),
        }
        // The same document is valid for a backend that can give it.
        compile_for(Language::Rust, &xml, "frame_queue.scxml")
            .expect("the document is valid; only the Python backend refuses it");
    }
}

// ─── C11 emit ───

/// The options `compile_forge_with_deploy` builds from a deploy that states
/// these facts about the target machine, for the queue named `name`.
fn c_options(
    name: &str,
    atomic_rmw_width: Option<u32>,
    core_count: Option<u32>,
    min_wrap_ops: Option<u64>,
) -> ForgeCompileOptions {
    ForgeCompileOptions {
        queue_resolutions: Some(std::collections::HashMap::from([(
            name.to_string(),
            sce_build::QueueResolution {
                atomic_rmw_width,
                core_count,
                min_wrap_ops,
                ..sce_build::QueueResolution::default()
            },
        )])),
        ..ForgeCompileOptions::default()
    }
}

fn c_compile(
    options: &ForgeCompileOptions,
    xml: &str,
    basename: &str,
) -> Result<String, Located<ForgeError>> {
    compile_files(Language::C11, options, xml, basename).map(|files| {
        files
            .into_iter()
            .find(|(name, _)| name == &basename.replace(".scxml", ".h"))
            .unwrap_or_else(|| panic!("no header for {basename}"))
            .1
    })
}

fn generate_error(located: Located<ForgeError>) -> GenerateError {
    match located.error {
        ForgeError::Generate(boxed) => *boxed,
        other => panic!("expected a generate error, got {other:?}"),
    }
}

fn scq_doc(name: &str, progress: &str) -> String {
    queue_doc(
        name,
        "many",
        "many",
        progress,
        r#"<sce:bounded capacity="6"/><sce:participants const="5"/>"#,
    )
}

#[test]
fn a_lamport_ring_emits_a_c_header_over_the_spsc_runtime_with_no_deploy() {
    let xml = queue_doc(
        "frame_queue",
        "one",
        "one",
        "wait-free",
        r#"<sce:bounded capacity="8"/>"#,
    );
    let code = c_compile(&ForgeCompileOptions::default(), &xml, "frame_queue.scxml")
        .expect("a Lamport ring needs no statement about the target");
    assert!(code.contains("#include <sce/c/forge/queue.h>"), "{code}");
    assert!(code.contains("#include \"rx_event.h\""), "{code}");
    assert!(
        code.contains("#define FRAME_QUEUE_CAPACITY ((uint32_t)8)"),
        "{code}"
    );
    assert!(code.contains("sce_queue_spsc_t core;"), "{code}");
    assert!(
        code.contains("rx_event_t slots[FRAME_QUEUE_CAPACITY];"),
        "{code}"
    );
    assert!(
        code.contains("sce_queue_spsc_init(&q->core, FRAME_QUEUE_CAPACITY)"),
        "{code}"
    );
    assert!(
        code.contains("#define FRAME_QUEUE_PUSH_PROGRESS \"wait-free\""),
        "{code}"
    );
    assert!(
        !code.contains("RING_SLOTS") && !code.contains("queue_irq.h"),
        "{code}"
    );
}

#[test]
fn an_scq_row_on_c11_needs_the_target_to_state_its_atomic_width() {
    let xml = scq_doc("work_queue", "lock-free");
    let located = c_compile(&ForgeCompileOptions::default(), &xml, "work_queue.scxml")
        .expect_err("the generator does not guess what sce_atomic_* is");
    let row = row_text(&located, &xml).to_string();
    assert!(
        row.contains("<sce:bounded"),
        "placed on the storage row: {row}"
    );
    match generate_error(located) {
        GenerateError::QueueAtomicWidthUnstated {
            queue_name,
            algorithm,
        } => {
            assert_eq!(queue_name, "work_queue");
            assert!(algorithm.contains("SCQ"), "{algorithm}");
        }
        other => panic!("expected QueueAtomicWidthUnstated, got {other:?}"),
    }
    // The deploy naming a different queue states nothing about this one.
    let elsewhere = c_options("another_queue", Some(64), None, None);
    c_compile(&elsewhere, &xml, "work_queue.scxml")
        .expect_err("a statement about another queue is not one about this");
}

#[test]
fn a_64_bit_target_gets_scq_over_64_bit_entries_and_the_2_62_wrap_bound() {
    let xml = scq_doc("work_queue", "lock-free");
    let options = c_options("work_queue", Some(64), Some(4), None);
    let code = c_compile(&options, &xml, "work_queue.scxml").expect("64-bit atomics build SCQ");
    assert!(code.contains("sce_queue_scq64_t core;"), "{code}");
    assert!(
        code.contains("uint64_t allocated_entries[2u * WORK_QUEUE_RING_SLOTS];")
            && code.contains("uint64_t free_entries[2u * WORK_QUEUE_RING_SLOTS];"),
        "{code}"
    );
    assert!(
        code.contains("#define WORK_QUEUE_RING_SLOTS ((uint32_t)8)"),
        "capacity 6 and 5 participants: the next power of two at or above both:\n{code}"
    );
    assert!(
        code.contains("#define WORK_QUEUE_WRAP_BOUND_OPS ((uint64_t)4611686018427387904u)"),
        "2^62:\n{code}"
    );
    assert!(code.contains("sce_queue_scq64_init(&q->core"), "{code}");
    assert!(
        code.contains("#define WORK_QUEUE_PUSH_PROGRESS \"lock-free\""),
        "{code}"
    );
}

#[test]
fn a_32_bit_target_must_state_the_delay_the_design_relies_on() {
    let xml = scq_doc("work_queue", "lock-free");

    // Nothing stated: the 2^30 bound cannot be judged against anything.
    let located = c_compile(
        &c_options("work_queue", Some(32), None, None),
        &xml,
        "work_queue.scxml",
    )
    .expect_err("a 32-bit bound needs min_wrap_ops");
    match generate_error(located) {
        GenerateError::QueueWrapBoundUnstated { queue_name, bound } => {
            assert_eq!(queue_name, "work_queue");
            assert_eq!(bound, 1 << 30);
        }
        other => panic!("expected QueueWrapBoundUnstated, got {other:?}"),
    }

    // More than the ring can promise.
    let located = c_compile(
        &c_options("work_queue", Some(32), None, Some((1 << 30) + 1)),
        &xml,
        "work_queue.scxml",
    )
    .expect_err("a delay above 2^30 operations can mislead a participant");
    match generate_error(located) {
        GenerateError::QueueWrapBoundBelowDeployMinimum {
            bound,
            min_wrap_ops,
            ..
        } => {
            assert_eq!(bound, 1 << 30);
            assert_eq!(min_wrap_ops, (1 << 30) + 1);
        }
        other => panic!("expected QueueWrapBoundBelowDeployMinimum, got {other:?}"),
    }

    // Within the bound, and exactly at it.
    for min_wrap_ops in [1_000_000u64, 1 << 30] {
        let code = c_compile(
            &c_options("work_queue", Some(32), None, Some(min_wrap_ops)),
            &xml,
            "work_queue.scxml",
        )
        .expect("a delay within the bound is judged safe");
        assert!(code.contains("sce_queue_scq32_t core;"), "{code}");
        assert!(
            code.contains("uint32_t allocated_entries[2u * WORK_QUEUE_RING_SLOTS];"),
            "{code}"
        );
        assert!(
            code.contains("#define WORK_QUEUE_WRAP_BOUND_OPS ((uint64_t)1073741824u)"),
            "2^30:\n{code}"
        );
    }

    // A Lamport ring has no entries to wrap.
    let lamport = queue_doc(
        "frame_queue",
        "one",
        "one",
        "wait-free",
        r#"<sce:bounded capacity="8"/>"#,
    );
    let code = c_compile(
        &c_options("frame_queue", Some(32), None, None),
        &lamport,
        "frame_queue.scxml",
    )
    .expect("a Lamport ring is not an SCQ row");
    assert!(
        code.contains("sce_queue_spsc_t core;") && !code.contains("WRAP_BOUND"),
        "{code}"
    );
}

#[test]
fn a_target_with_no_read_modify_write_atomic_gets_the_interrupt_masked_ring() {
    for (producers, consumers, extra, places) in [
        ("one", "one", "", "1u, 1u"),
        (
            "many",
            "many",
            r#"<sce:participants const="5"/>"#,
            "WORK_QUEUE_PARTICIPANTS, WORK_QUEUE_PARTICIPANTS",
        ),
    ] {
        let xml = queue_doc(
            "work_queue",
            producers,
            consumers,
            "blocking",
            &format!(r#"<sce:bounded capacity="6"/>{extra}"#),
        );
        let options = c_options("work_queue", Some(0), Some(1), None);
        let code = c_compile(&options, &xml, "work_queue.scxml")
            .unwrap_or_else(|e| panic!("{producers}/{consumers} blocking queue emits: {e:?}"));
        assert!(
            code.contains("#include <sce/c/forge/queue_irq.h>"),
            "{code}"
        );
        assert!(code.contains("sce_queue_irq_t core;"), "{code}");
        let flat = code.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            flat.contains(&format!("WORK_QUEUE_CAPACITY, {places})")),
            "{places}:\n{code}"
        );
        assert!(
            code.contains("#define WORK_QUEUE_PUSH_PROGRESS \"blocking\"")
                && code.contains("#define WORK_QUEUE_POP_PROGRESS \"blocking\""),
            "{code}"
        );
        assert!(
            !code.contains("RING_SLOTS") && !code.contains("WRAP_BOUND"),
            "{code}"
        );
    }
}

#[test]
fn a_progress_the_interrupt_masked_ring_cannot_give_is_refused_for_the_target_not_the_backend() {
    let xml = queue_doc(
        "frame_queue",
        "one",
        "one",
        "wait-free",
        r#"<sce:bounded capacity="8"/>"#,
    );
    let located = c_compile(
        &c_options("frame_queue", Some(0), Some(1), None),
        &xml,
        "frame_queue.scxml",
    )
    .expect_err("every row is blocking on a target with no read-modify-write atomic");
    assert!(
        row_text(&located, &xml).contains("<sce:progress>"),
        "placed on the progress row"
    );
    match generate_error(located) {
        GenerateError::QueueProgressUnreachableOnBackend {
            declared,
            reachable,
            language,
            because,
            ..
        } => {
            assert_eq!(declared, "wait-free");
            assert_eq!(reachable, "blocking");
            assert_eq!(language, "c11");
            assert!(
                because.contains("platform.atomic_rmw_width is 0"),
                "{because}"
            );
        }
        other => panic!("expected QueueProgressUnreachableOnBackend, got {other:?}"),
    }
    // The same document is fine where the target has the atomics.
    c_compile(
        &c_options("frame_queue", Some(64), Some(1), None),
        &xml,
        "frame_queue.scxml",
    )
    .expect("a 64-bit target keeps wait-free");
}

#[test]
fn masking_interrupts_excludes_nothing_on_another_core() {
    let xml = queue_doc(
        "frame_queue",
        "one",
        "one",
        "blocking",
        r#"<sce:bounded capacity="8"/>"#,
    );
    for core_count in [2u32, 4] {
        let located = c_compile(
            &c_options("frame_queue", Some(0), Some(core_count), None),
            &xml,
            "frame_queue.scxml",
        )
        .expect_err("no atomics across cores");
        match generate_error(located) {
            GenerateError::QueueNoAtomicsAcrossCores {
                queue_name,
                core_count: got,
            } => {
                assert_eq!(queue_name, "frame_queue");
                assert_eq!(got, core_count);
            }
            other => panic!("expected QueueNoAtomicsAcrossCores, got {other:?}"),
        }
    }
    // One core, or none stated, is the supported case.
    for core_count in [Some(1u32), None] {
        c_compile(
            &c_options("frame_queue", Some(0), core_count, None),
            &xml,
            "frame_queue.scxml",
        )
        .expect("a single core is what the interrupt-masked ring is for");
    }
}

/// ADR 0157 D3: a C11 queue that evicts and closes is the locked ring, whose lock
/// is the deployment's critical section where the target is not known to lack a
/// read-modify-write atomic; its push names the evicted element's place, and its
/// push and pop answer the arms its policy and close can produce, on its own slots
/// and on lent ones.
#[test]
fn a_c11_queue_that_evicts_and_closes_runs_its_table_inside_the_deployments_section() {
    let xml = queue_doc(
        "frame_queue",
        "many",
        "one",
        "blocking",
        r#"<sce:bounded capacity="4"/><sce:on-full>evict-oldest</sce:on-full><sce:closable/>"#,
    );
    let code = c_compile(&ForgeCompileOptions::default(), &xml, "frame_queue.scxml")
        .expect("a locked ring emits on C11");
    let flat = code.split_whitespace().collect::<Vec<_>>().join(" ");
    for line in [
        "#include <sce/c/forge/queue_locked.h>",
        "#define FRAME_QUEUE_CAPACITY ((uint32_t)4)",
        "#define FRAME_QUEUE_ON_FULL SCE_QUEUE_ON_FULL_EVICT_OLDEST",
        "#define FRAME_QUEUE_ON_FULL_WORD \"evict-oldest\"",
        "#define FRAME_QUEUE_CLOSABLE 1",
        "#define FRAME_QUEUE_PUSH_PROGRESS \"blocking\"",
        "#define FRAME_QUEUE_ALGORITHM \"locked ring\"",
        "FRAME_QUEUE_PUSH_EVICTED = SCE_QUEUE_RING_PUSH_EVICTED,",
        "FRAME_QUEUE_PUSH_CLOSED = SCE_QUEUE_RING_PUSH_CLOSED,",
        "FRAME_QUEUE_POP_CLOSED = SCE_QUEUE_RING_POP_CLOSED,",
        "sce_queue_ring_t ring;",
        "rx_event_t slots[FRAME_QUEUE_CAPACITY];",
        "static inline frame_queue_push_t frame_queue_try_push(frame_queue_t *q, const rx_event_t *element, rx_event_t *evicted)",
        "static inline frame_queue_push_t frame_queue_over_try_push(frame_queue_over_t *q, const rx_event_t *element, rx_event_t *evicted)",
        "return (frame_queue_push_t)sce_queue_locked_push(&q->ring, (unsigned char *)q->slots, FRAME_QUEUE_CAPACITY,",
        "return (frame_queue_push_t)sce_queue_locked_push(&q->ring, (unsigned char *)q->slots, q->slot_count,",
        "FRAME_QUEUE_ON_FULL, element, evicted);",
        "static inline frame_queue_pop_t frame_queue_try_pop(frame_queue_t *q, rx_event_t *out)",
        "sce_queue_locked_close(&q->ring);",
        "return sce_queue_locked_lost(&q->ring);",
        "return sce_queue_ring_drain(&q->ring,",
        "static inline int frame_queue_init_over(frame_queue_over_t *q, rx_event_t *slots, uint32_t slot_count, uint32_t capacity)",
        "capacity > FRAME_QUEUE_CAPACITY || slot_count < frame_queue_slots_for(capacity)",
    ] {
        assert!(flat.contains(line), "{line}\n{code}");
    }
    for absent in [
        "sce_irq_save",
        "queue_irq.h",
        "FRAME_QUEUE_PUSH_FULL",
        "FRAME_QUEUE_PUSH_DROPPED",
        "_producer_acquire",
    ] {
        assert!(!code.contains(absent), "{absent}\n{code}");
    }
}

/// ADR 0157 D3: an `owner` queue is the sequential ring on C11 too, with no lock
/// and no atomic access, so it stays `wait-free` on a target with no
/// read-modify-write atomic, where every shared row is `blocking`.
#[test]
fn a_c11_owner_queue_drops_in_one_context_even_on_a_core_without_atomics() {
    let xml = queue_doc(
        "frame_queue",
        "one",
        "one",
        "wait-free",
        r#"<sce:bounded capacity="8"/><sce:on-full>drop-newest</sce:on-full><sce:sharing>owner</sce:sharing>"#,
    );
    for width in [Some(0), Some(64), None] {
        let code = c_compile(
            &c_options("frame_queue", width, Some(1), None),
            &xml,
            "frame_queue.scxml",
        )
        .unwrap_or_else(|e| panic!("{width:?}: a sequential ring emits: {e:?}"));
        let flat = code.split_whitespace().collect::<Vec<_>>().join(" ");
        for line in [
            "#include <sce/c/forge/queue_ring.h>",
            "#define FRAME_QUEUE_PUSH_PROGRESS \"wait-free\"",
            "#define FRAME_QUEUE_POP_PROGRESS \"wait-free\"",
            "#define FRAME_QUEUE_ALGORITHM \"sequential ring\"",
            "#define FRAME_QUEUE_CLOSABLE 0",
            "FRAME_QUEUE_PUSH_DROPPED = SCE_QUEUE_RING_PUSH_DROPPED,",
            "static inline frame_queue_push_t frame_queue_try_push(frame_queue_t *q, const rx_event_t *element)",
            "return (frame_queue_push_t)sce_queue_ring_push(",
            "FRAME_QUEUE_ON_FULL, element, NULL);",
            "static inline int frame_queue_try_pop(frame_queue_t *q, rx_event_t *out)",
            "return sce_queue_ring_lost(&q->ring);",
        ] {
            assert!(flat.contains(line), "{width:?}: {line}\n{code}");
        }
        for absent in [
            "sce_irq_save",
            "queue_irq.h",
            "_sce_critical_enter",
            "queue_locked.h",
            "frame_queue_close(",
            "FRAME_QUEUE_PUSH_CLOSED",
            "FRAME_QUEUE_PUSH_EVICTED",
        ] {
            assert!(!code.contains(absent), "{width:?}: {absent}\n{code}");
        }
    }
}

/// ADR 0157 D1: a ring that refuses and does not close answers the bounded
/// queue's own push status and pop, as every other bounded queue does; a close
/// gives it a push and a pop of its own, with the refusal kept.
#[test]
fn a_c11_ring_that_refuses_answers_the_bounded_queues_push_until_it_closes() {
    let owner = r#"<sce:bounded capacity="8"/><sce:sharing>owner</sce:sharing>"#;
    let open = queue_doc("frame_queue", "one", "one", "wait-free", owner);
    let code = c_compile(&ForgeCompileOptions::default(), &open, "frame_queue.scxml")
        .expect("a sequential ring that refuses emits");
    assert!(
        code.contains(
            "static inline sce_queue_push_status_t frame_queue_try_push(frame_queue_t *q, const rx_event_t *element)"
        ),
        "{code}"
    );
    for absent in [
        "frame_queue_push_t",
        "frame_queue_pop_t",
        "frame_queue_lost(",
        "frame_queue_close(",
    ] {
        assert!(!code.contains(absent), "{absent}\n{code}");
    }
    let closable = queue_doc(
        "frame_queue",
        "one",
        "one",
        "wait-free",
        &format!("{owner}<sce:closable/>"),
    );
    let code = c_compile(
        &ForgeCompileOptions::default(),
        &closable,
        "frame_queue.scxml",
    )
    .expect("a closable sequential ring emits");
    for line in [
        "FRAME_QUEUE_PUSH_FULL = SCE_QUEUE_RING_PUSH_FULL,",
        "FRAME_QUEUE_PUSH_CLOSED = SCE_QUEUE_RING_PUSH_CLOSED,",
        "static inline frame_queue_pop_t frame_queue_try_pop(frame_queue_t *q, rx_event_t *out)",
        "sce_queue_ring_close(&q->ring);",
    ] {
        assert!(code.contains(line), "{line}\n{code}");
    }
    assert!(!code.contains("frame_queue_lost("), "{code}");
}

#[test]
fn a_segmented_queue_on_c11_needs_the_target_to_state_its_atomic_width() {
    let located = c_compile(
        &ForgeCompileOptions::default(),
        &resource("queue_segmented_lscq.scxml"),
        "queue_segmented_lscq.scxml",
    )
    .expect_err("the links, places and hazard slots are the platform's atomics");
    match generate_error(located) {
        GenerateError::QueueAtomicWidthUnstated { algorithm, .. } => {
            assert!(algorithm.contains("LSCQ"), "{algorithm}");
        }
        other => panic!("expected QueueAtomicWidthUnstated, got {other:?}"),
    }
}

#[test]
fn one_producer_and_one_consumer_over_segments_emit_linked_lamport_rings_in_c() {
    let xml = segmented_doc("frame_queue", "one", "one", "lock-free", "lock-free", "");
    for width in [32, 64] {
        let code = c_compile(
            &c_options("frame_queue", Some(width), Some(2), None),
            &xml,
            "frame_queue.scxml",
        )
        .unwrap_or_else(|e| panic!("width {width}: a segmented queue emits on C11: {e:?}"));
        assert!(
            code.contains("#include <sce/c/forge/queue_segmented.h>"),
            "{code}"
        );
        assert!(
            code.contains("#define FRAME_QUEUE_SEGMENT ((uint32_t)6)"),
            "{code}"
        );
        assert!(code.contains("sce_queue_linked_t core;"), "{code}");
        // The allocator's progress is the document's own, and `_init` holds the
        // allocator to it when the queue is built.
        assert!(
            code.contains("#define FRAME_QUEUE_ALLOCATOR_PROGRESS SCE_QUEUE_PROGRESS_LOCK_FREE")
                && code.contains("#define FRAME_QUEUE_ALLOCATOR_PROGRESS_WORD \"lock-free\""),
            "{code}"
        );
        assert!(
            code.contains("#define FRAME_QUEUE_PUSH_PROGRESS \"lock-free\"")
                && code.contains("#define FRAME_QUEUE_POP_PROGRESS \"wait-free\""),
            "{code}"
        );
        // No reclamation domain for one producer and one consumer, and no ring.
        assert!(
            !code.contains("hazard") && !code.contains("RING_SLOTS"),
            "{code}"
        );
    }
}

#[test]
fn many_producers_over_segments_emit_lscq_with_a_hazard_domain_in_c() {
    for (producers, consumers) in [("many", "many"), ("many", "one"), ("one", "many")] {
        let xml = segmented_doc(
            "frame_queue",
            producers,
            consumers,
            "lock-free",
            "lock-free",
            r#"<sce:participants const="3"/>"#,
        );
        let code = c_compile(
            &c_options("frame_queue", Some(64), Some(4), None),
            &xml,
            "frame_queue.scxml",
        )
        .unwrap_or_else(|e| panic!("{producers}/{consumers} segmented queue emits: {e:?}"));
        assert!(code.contains("sce_queue_lscq_t core;"), "{code}");
        assert!(
            code.contains("#define FRAME_QUEUE_RING_SLOTS ((uint32_t)8)")
                && code.contains("#define FRAME_QUEUE_PARTICIPANTS ((uint32_t)3)")
                && code.contains("#define FRAME_QUEUE_HAZARD_SLOTS ((uint32_t)6)"),
            "{code}"
        );
        assert!(
            code.contains("sce_hazard_slot_t slots[FRAME_QUEUE_HAZARD_SLOTS];"),
            "{code}"
        );
        assert!(
            code.contains("#define FRAME_QUEUE_WRAP_BOUND_OPS ((uint64_t)4611686018427387904u)"),
            "2^62 on the 64-bit entries of every segment's ring:\n{code}"
        );
    }
}

#[test]
fn a_target_that_cannot_run_a_segmented_row_is_refused_by_name_in_c() {
    let lscq = segmented_doc(
        "frame_queue",
        "many",
        "many",
        "lock-free",
        "lock-free",
        r#"<sce:participants const="3"/>"#,
    );
    let linked = segmented_doc("frame_queue", "one", "one", "lock-free", "lock-free", "");
    // Below 64 bits a ring cannot spare the top bit of its tail for the close.
    let located = c_compile(
        &c_options("frame_queue", Some(32), Some(2), None),
        &lscq,
        "frame_queue.scxml",
    )
    .expect_err("an LSCQ ring is closed by the top bit of a 64-bit tail");
    match generate_error(located) {
        GenerateError::QueueStorageRuntimeMissing {
            language,
            storage,
            status,
            ..
        } => {
            assert_eq!((language.as_str(), storage.as_str()), ("c11", "segmented"));
            assert!(status.contains("below 64 bits"), "{status}");
        }
        other => panic!("expected QueueStorageRuntimeMissing, got {other:?}"),
    }
    // With no read-modify-write atomic neither row has a critical-section form.
    for xml in [&lscq, &linked] {
        let located = c_compile(
            &c_options("frame_queue", Some(0), Some(1), None),
            xml,
            "frame_queue.scxml",
        )
        .expect_err("a segmented row needs the platform's atomics");
        match generate_error(located) {
            GenerateError::QueueStorageRuntimeMissing { status, .. } => {
                assert!(status.contains("no read-modify-write atomic"), "{status}");
            }
            other => panic!("expected QueueStorageRuntimeMissing, got {other:?}"),
        }
    }
}

// ─── Cross-document resolution ───

/// The row a refusal points at, and that row's text.
fn row_text<'a>(located: &Located<ForgeError>, text: &'a str) -> &'a str {
    let row = located.location.line.expect("the refusal carries a row") as usize;
    text.lines()
        .nth(row - 1)
        .unwrap_or_else(|| panic!("the document has no row {row}"))
}

#[test]
fn an_element_type_that_names_no_document_is_refused_with_the_documents_there_are() {
    let xml = queue_doc(
        "frame_queue",
        "one",
        "one",
        "wait-free",
        r#"<sce:bounded capacity="8"/>"#,
    )
    .replace("rx_event", "rx_evnt");
    let located =
        compile(&xml, "frame_queue.scxml").expect_err("the element type resolves nowhere");
    assert!(
        row_text(&located, &xml).contains("<sce:element-type>rx_evnt<"),
        "the refusal is placed on the element-type row"
    );
    let diagnostics = located.error.to_diagnostics();
    assert!(matches!(
        diagnostics.as_slice(),
        [d] if matches!(d.code, DiagnosticCode::QueueElementTypeNotAKind)
    ));
    match located.error {
        ForgeError::Validation(boxed) => match *boxed {
            ValidationError::QueueElementTypeNotAKind {
                queue_name,
                element_type,
                candidates,
            } => {
                assert_eq!(queue_name, "frame_queue");
                assert_eq!(element_type, "rx_evnt");
                assert_eq!(candidates, ["rx_event"], "the documents in the build");
            }
            other => panic!("expected QueueElementTypeNotAKind, got {other:?}"),
        },
        other => panic!("expected a validation error, got {other:?}"),
    }
}

fn intrusive_doc(name: &str, consumers: &str) -> String {
    queue_doc(name, "many", consumers, "blocking", r#"<sce:intrusive/>"#)
}

/// An element that is a value and nothing else: no `uint32` field a link could
/// have been, so an intrusive queue over it shows that the link is the node's,
/// not the element's (ADR 0088).
fn value_codec_doc(name: &str) -> String {
    format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}" version="1.0">
  <datamodel>
    <sce:field id="sensor" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="reading" sce:type="uint16" sce:byte="1" sce:bit-size="16"/>
  </datamodel>
</scxml>"##
    )
}

/// The intrusive queue's own file for `language`, over [`value_codec_doc`].
fn intrusive_over_a_value(
    language: Language,
    options: &ForgeCompileOptions,
    xml: &str,
) -> Result<String, Located<ForgeError>> {
    let files = compile_files_over(
        language,
        options,
        &value_codec_doc("rx_event"),
        xml,
        "frame_queue.scxml",
    )?;
    Ok(files
        .into_iter()
        .map(|(_, content)| content)
        .collect::<Vec<_>>()
        .join("\n\n"))
}

#[test]
fn an_intrusive_queue_emits_the_mpsc_list_over_the_runtimes_node() {
    for (consumers, flag) in [("one", "false"), ("many", "true")] {
        let xml = intrusive_doc("frame_queue", consumers);
        let code = intrusive_over_a_value(Language::Rust, &ForgeCompileOptions::default(), &xml)
            .unwrap_or_else(|e| panic!("many/{consumers} intrusive queue emits: {e:?}"));
        assert_parses(consumers, &code);
        assert!(
            code.contains("use sce_forge_runtime::queue::intrusive::{Mpsc, Node};"),
            "{code}"
        );
        assert!(
            code.contains("pub type FrameQueueNode = Node<RxEvent>;"),
            "the node is the runtime's, over the element:\n{code}"
        );
        assert!(
            code.contains(&format!("pub const MANY_CONSUMERS: bool = {flag};")),
            "{code}"
        );
        assert!(
            code.contains("pub type FrameQueue = Mpsc<RxEvent, MANY_CONSUMERS>;"),
            "{code}"
        );
        assert!(
            !code.contains("offset_of!") && !code.contains("Link<"),
            "the element carries no link the queue reaches into:\n{code}"
        );
        assert!(
            code.contains("PUSH_PROGRESS: &str = \"wait-free\"")
                && code.contains("POP_PROGRESS: &str = \"blocking\""),
            "{code}"
        );
        assert!(
            !code.contains("CAPACITY") && !code.contains("RING_SLOTS"),
            "an intrusive queue has no capacity:\n{code}"
        );
    }
}

#[test]
fn an_intrusive_queue_emits_the_mpsc_list_over_the_runtimes_node_in_cpp() {
    let xml = intrusive_doc("frame_queue", "one");
    let code = intrusive_over_a_value(Language::Cpp, &ForgeCompileOptions::default(), &xml)
        .expect("intrusive queue emits");
    assert!(
        code.contains("using FrameQueueNode = ::SCE::Forge::Queue::Node<RxEventType>;"),
        "the node is the runtime's, over the element:\n{code}"
    );
    assert!(
        code.contains(
            "using FrameQueue = ::SCE::Forge::Queue::IntrusiveMpsc<RxEventType, MANY_CONSUMERS>;"
        ),
        "{code}"
    );
    assert!(
        !code.contains("&RxEventType::"),
        "the queue names no member of the element:\n{code}"
    );
    assert!(
        code.contains("inline constexpr bool MANY_CONSUMERS = false;"),
        "{code}"
    );
    assert!(!code.contains("CAPACITY"), "{code}");
}

#[test]
fn an_intrusive_queue_emits_the_list_for_the_target_c11_runs_on() {
    let xml = intrusive_doc("frame_queue", "many");
    let c_header = |options: &ForgeCompileOptions| {
        compile_files_over(
            Language::C11,
            options,
            &value_codec_doc("rx_event"),
            &xml,
            "frame_queue.scxml",
        )
        .map(|files| {
            files
                .into_iter()
                .find(|(name, _)| name == "frame_queue.h")
                .unwrap_or_else(|| panic!("no header for frame_queue.scxml"))
                .1
        })
    };
    // With a read-modify-write atomic, the exchange list; without, the same list
    // under the interrupt-masked critical section.
    let atomic = c_header(&c_options("frame_queue", Some(32), Some(2), None))
        .expect("an intrusive queue emits on a target with an exchange");
    assert!(atomic.contains("sce_queue_intrusive_t core;"), "{atomic}");
    assert!(
        atomic.contains("#define FRAME_QUEUE_MANY_CONSUMERS 1"),
        "{atomic}"
    );
    // The node is defined once per element, under a guard named after it, and
    // holds the element as its value with the link beside it.
    assert!(
        atomic.contains("#ifndef SCE_RX_EVENT_NODE_T_DEFINED")
            && atomic.contains("#define SCE_RX_EVENT_NODE_T_DEFINED"),
        "{atomic}"
    );
    assert!(
        atomic.contains(
            "typedef struct {\n    rx_event_t value;\n    uint32_t next;\n} rx_event_node_t;"
        ),
        "{atomic}"
    );
    assert!(
        atomic.contains("rx_event_node_t *nodes")
            && atomic.contains("sizeof(rx_event_node_t)")
            && atomic.contains("offsetof(rx_event_node_t, next)"),
        "the queue is built over the node, and links through the node's link:\n{atomic}"
    );
    assert!(
        !atomic.contains("offsetof(rx_event_t,"),
        "the queue reaches into no member of the element:\n{atomic}"
    );
    assert!(
        atomic.contains("#define FRAME_QUEUE_PUSH_PROGRESS \"wait-free\""),
        "{atomic}"
    );
    let masked = c_header(&c_options("frame_queue", Some(0), Some(1), None))
        .expect("an intrusive queue emits on a target with no atomic");
    assert!(
        masked.contains("sce_queue_intrusive_irq_t core;")
            && masked.contains("#include <sce/c/forge/queue_irq.h>"),
        "{masked}"
    );
    assert!(
        masked.contains("rx_event_node_t *nodes")
            && masked.contains("offsetof(rx_event_node_t, next)"),
        "the interrupt-masked list links the same node:\n{masked}"
    );
    assert!(
        masked.contains("#define FRAME_QUEUE_PUSH_PROGRESS \"blocking\""),
        "{masked}"
    );
    // The exchange is the target's to state, as it is for an SCQ row.
    let unstated = c_header(&ForgeCompileOptions::default())
        .expect_err("an exchange list needs the target's atomic width");
    assert!(matches!(
        generate_error(unstated),
        GenerateError::QueueAtomicWidthUnstated { .. }
    ));
}

// ─── Rust on a target whose atomics the deploy states ───

/// The queue compiled for Rust by a deploy that states the target's `platform.atomic_rmw_width`.
fn rust_on(width: u32, xml: &str) -> Result<Vec<(String, String)>, Located<ForgeError>> {
    compile_files(
        Language::Rust,
        &c_options("frame_queue", Some(width), None, None),
        xml,
        "frame_queue.scxml",
    )
}

/// The Rust forge runtime has no module for a row on a target that lacks the atomic the row needs, and
/// has no critical-section form of one. A deploy that says the target is what lets the generator refuse
/// at generation (`queue/storage-runtime-missing`), and a consumer that builds for an ARMv6-M or a 32-bit
/// target is told which row and why instead of finding a module that is not there.
#[test]
fn a_target_the_rust_runtime_has_no_row_for_is_refused_when_the_deploy_states_it() {
    let lamport = queue_doc(
        "frame_queue",
        "one",
        "one",
        "wait-free",
        r#"<sce:bounded capacity="8"/>"#,
    );
    let scq = scq_doc("frame_queue", "lock-free");
    let intrusive = intrusive_doc("frame_queue", "many");
    let linked = segmented_doc("frame_queue", "one", "one", "lock-free", "lock-free", "");
    let lscq = segmented_doc(
        "frame_queue",
        "many",
        "many",
        "lock-free",
        "lock-free",
        r#"<sce:participants const="3"/>"#,
    );

    // The Lamport ring loads and stores: on every target.
    for width in [0, 32, 64] {
        rust_on(width, &lamport)
            .unwrap_or_else(|e| panic!("width {width}: a Lamport ring needs no atomic: {e:?}"));
    }

    // (document, storage, the width from which the runtime has the row, the widths refused)
    for (name, xml, storage, refused) in [
        ("SCQ", &scq, "bounded", &[0u32, 32][..]),
        ("LSCQ", &lscq, "segmented", &[0, 32][..]),
        ("an exchange list", &intrusive, "intrusive", &[0][..]),
        ("linked rings", &linked, "segmented", &[0][..]),
    ] {
        for width in refused {
            let located = rust_on(*width, xml).expect_err(&format!(
                "{name} needs an atomic a target of width {width} does not have"
            ));
            match generate_error(located) {
                GenerateError::QueueStorageRuntimeMissing {
                    language,
                    storage: refused_storage,
                    status,
                    ..
                } => {
                    assert_eq!(
                        (language.as_str(), refused_storage.as_str()),
                        ("rust", storage),
                        "{name} at {width}"
                    );
                    assert!(
                        status.contains(&format!("platform.atomic_rmw_width is {width}")),
                        "{name} at {width}: {status}"
                    );
                }
                other => {
                    panic!("{name} at {width}: expected QueueStorageRuntimeMissing, got {other:?}")
                }
            }
        }
    }

    // And each is built where the target has the atomic.
    for (name, xml, width) in [
        ("an exchange list", &intrusive, 32),
        ("linked rings", &linked, 32),
        ("SCQ", &scq, 64),
        ("LSCQ", &lscq, 64),
    ] {
        rust_on(width, xml).unwrap_or_else(|e| panic!("{name} at width {width} is built: {e:?}"));
    }
}

/// A deploy that says nothing of the target says nothing against any row: the generated Rust carries
/// the refusal into the build for the target (the `compile_error!` of each row that needs an atomic).
#[test]
fn a_rust_queue_with_no_deploy_is_generated_and_guards_its_atomics_in_the_build() {
    let intrusive = compile(&intrusive_doc("frame_queue", "many"), "frame_queue.scxml")
        .expect("no deploy, no statement about the target");
    assert!(
        intrusive.contains("#[cfg(not(target_has_atomic = \"32\"))]")
            && intrusive.contains("compile_error!"),
        "an intrusive list says in the build which atomic it needs:\n{intrusive}"
    );
    let linked = compile(
        &segmented_doc("frame_queue", "one", "one", "lock-free", "lock-free", ""),
        "frame_queue.scxml",
    )
    .expect("no deploy, no statement about the target");
    assert!(
        linked.contains("#[cfg(not(target_has_atomic = \"8\"))]")
            && linked.contains("compile_error!"),
        "linked rings say in the build which atomic they need:\n{linked}"
    );
    // A Lamport ring needs none.
    let lamport = compile(
        &queue_doc(
            "frame_queue",
            "one",
            "one",
            "wait-free",
            r#"<sce:bounded capacity="8"/>"#,
        ),
        "frame_queue.scxml",
    )
    .expect("a Lamport ring is generated");
    assert!(!lamport.contains("target_has_atomic"), "{lamport}");
}
