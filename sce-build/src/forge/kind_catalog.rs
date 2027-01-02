// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The kind catalog — what each `sce:kind` is FOR, for whoever has to
//! choose one from a prose specification.
//!
//! # Why this is a product surface and not a paragraph
//!
//! Choosing the kind is the first decision an author makes, and the
//! product cannot make it: the evidence is in prose, which no check here
//! reads. What the product CAN do is carry the knowledge the choice rests
//! on to wherever the author is. Until this module, that knowledge lived in
//! SCE_FORGE.md §4 and in the fixtures under `tests/forge/resources/` —
//! reachable by a session working inside this tree, and by nothing else.
//! An author reaching SCE through the authoring MCP from their own
//! environment had one sentence of server instructions and a kind
//! enumeration they could only discover by writing a wrong kind and
//! reading the XSD's refusal.
//!
//! So the catalog is emitted by the binary (`sce-codegen kinds`), from
//! this one table, with every example embedded at build time and held by
//! a test to what `check` accepts. The facts a kind's definition already
//! decides elsewhere — which backends emit it, whether it may be declared
//! inline — are derived from the functions that decide them, not restated.
//!
//! ⚠ What the catalog cannot do is choose. `choose_when` lists the evidence
//! a specification offers for a kind, and `distinct_from` names the
//! behaviour that separates it from the kinds it is confused with; when
//! the source states neither side of that behaviour, the source has not
//! determined the kind, and the owner is the one to ask.

use serde::Serialize;

use crate::forge::codegen_matrix::{self, EmitOutcome};
use crate::forge::model::{ForgeKind, SCE_NAMESPACE};
use crate::language::Language;

/// Catalog schema version. Bumped only on a breaking shape change;
/// additive fields do not bump it (SCE_WIRE_CONTRACTS.md policy).
pub const KIND_CATALOG_SCHEMA_VERSION: u32 = 1;

/// Stability status of the kind-catalog wire surface. Pinned to the
/// `x-sce-schema-status` header of `schemas/sce-kind-catalog.v1.schema.json`
/// by `tests::schema_file_declares_status`.
pub const KIND_CATALOG_SCHEMA_STATUS: &str = "pre-release";

/// What a document of a kind describes, at the coarsest cut an author can
/// make from a specification before reading any entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum KindRole {
    /// Reacts over time: waits, sequences, fires, or announces.
    Behavior,
    /// Computes an answer from its inputs when called.
    Computation,
    /// Declares the shape of data: bytes on a wire, a value set, a payload,
    /// or the texts a message set is written as (docs/adr/0158, D2).
    DataFormat,
    /// Describes the platform the behaviour runs on rather than the
    /// behaviour: endpoints, memory, execution contexts, containers.
    PlatformResource,
    /// Says which parts of the other documents a build contains: the
    /// features they are written against (ADR 0057).
    Variability,
    /// Says how an implementation is tested against what the other
    /// documents specify: templates, ports, components, configurations, test
    /// cases, suites (ADR 0091).
    Verification,
    /// Says what a machine promises and over which values that promise is
    /// searched: the properties and the exploration a model checker judges
    /// (docs/adr/0115, D15).
    Specification,
}

/// The behaviour that separates a kind from one it is confused with.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Distinction {
    #[serde(serialize_with = "serialize_kind")]
    pub kind: ForgeKind,
    pub because: &'static str,
}

/// Where each kind's example lives: `<EXAMPLE_DIR>/<sce:kind>.scxml`.
///
/// ⚠ Curated for the catalog, not borrowed from the test fixtures. A
/// fixture exists to exercise one path through the product and changes for
/// that reason — its comments describe the test, its names come from
/// whatever the test needed — while an example is what an author copies.
/// Every file here is held to `check --lint` and `pseudo` by
/// `sce-build/tests/every_kind_example_is_accepted.rs`, and a file no kind
/// claims fails there too.
pub const EXAMPLE_DIR: &str = "sce-build/kind-examples";

/// The kind's example document, or why there is none.
#[derive(Debug, Clone, Copy)]
pub enum Example {
    /// The text of `<EXAMPLE_DIR>/<kind>.scxml`, embedded at build time.
    Document(&'static str),
    /// No single document of this kind passes `check`, and why.
    Absent(&'static str),
}

/// One kind as an author reads it.
#[derive(Debug, Clone, Copy)]
pub struct KindGuide {
    pub role: KindRole,
    pub summary: &'static str,
    pub choose_when: &'static [&'static str],
    pub distinct_from: &'static [Distinction],
    pub notes: &'static [&'static str],
    pub example: Example,
}

/// A [`Distinction`] literal. A macro rather than a `const fn` because a
/// slice of function-call results is not promoted to `'static`, and a
/// slice of struct literals is.
macro_rules! apart {
    ($kind:expr, $because:expr $(,)?) => {
        Distinction {
            kind: $kind,
            because: $because,
        }
    };
}

/// The catalog entry for `kind`. Exhaustive, so a kind added to
/// [`ForgeKind`] does not build until an author can be told what it is for.
pub const fn guide(kind: ForgeKind) -> KindGuide {
    use ForgeKind as K;
    match kind {
        K::Statechart => KindGuide {
            role: KindRole::Behavior,
            summary: "A long-lived, event-driven state machine (W3C SCXML): started once, it \
                      waits in states and reacts to each event according to where it is, \
                      until it is stopped.",
            choose_when: &[
                "the text names modes, phases or states the behaviour stays in between events",
                "what happens on an event depends on what happened before it",
                "there are timeouts or delayed actions measured from an event",
                "the behaviour runs for an open-ended lifetime rather than returning a result",
            ],
            distinct_from: &[
                apart!(
                    K::Procedure,
                    "a procedure always runs to a <final> state and returns a result; a \
                     statechart has no required end and keeps its configuration between events",
                ),
                apart!(
                    K::Timer,
                    "a timer document is one periodic tick; a one-shot deadline that no \
                     state exit closes is a delayed <send> in a statechart",
                ),
                apart!(
                    K::Observer,
                    "an observer only announces threshold crossings; what the system does \
                     about them is a statechart receiving those events",
                ),
            ],
            notes: &[
                "the one kind a document may leave undeclared: a root with no sce:kind is \
                 read as a statechart, and the manifest's document_kind.declared says which \
                 happened",
                "transform, lookup, condition and codec may also be declared inline, on a \
                 <data> element inside a statechart",
            ],
            example: Example::Document(checkout_file!("sce-build/kind-examples/statechart.scxml")),
        },
        K::Transform => KindGuide {
            role: KindRole::Computation,
            summary: "A pure formula: each typed output is one expression over the typed \
                      inputs.",
            choose_when: &[
                "the text gives a conversion or formula: scaling, offset, unit conversion, \
                 an arithmetic combination of inputs",
                "every output follows from the current inputs, with no waiting and no events",
            ],
            distinct_from: &[
                apart!(
                    K::Algorithm,
                    "loops, local variables, early returns or a byte buffer built from the \
                     input need an algorithm; a transform is one expression per output",
                ),
                apart!(
                    K::Interpolation,
                    "values read off a table of breakpoints are an interpolation, not a \
                     formula",
                ),
                apart!(
                    K::Lookup,
                    "a table from enumerated input values to outputs is a lookup",
                ),
            ],
            notes: &[
                "an output that reads previous(x) keeps values between activations; the \
                 manifest's holder then names the object the host must drive",
            ],
            example: Example::Document(checkout_file!("sce-build/kind-examples/transform.scxml")),
        },
        K::Lookup => KindGuide {
            role: KindRole::Computation,
            summary: "A discrete mapping: each enumerated input value selects one output \
                      value, with a fallback for values the table does not list.",
            choose_when: &[
                "the text gives a table of codes and what each code maps to",
                "an input value selects an output with no computation between them",
            ],
            distinct_from: &[
                apart!(
                    K::Interpolation,
                    "when values between the listed keys must be interpolated, the table \
                     is an interpolation",
                ),
                apart!(
                    K::Enum,
                    "an enum declares a closed set of named values, one wire number each; \
                     a lookup maps keys onto outputs, several keys may share one, and a \
                     key it does not list still gets an answer",
                ),
                apart!(
                    K::Condition,
                    "a single true-or-false decision is a condition",
                ),
            ],
            notes: &[
                "without sce:default the first entry's value answers every key the table \
                 does not list; that fallback is a policy the source has to state",
            ],
            example: Example::Document(checkout_file!("sce-build/kind-examples/lookup.scxml")),
        },
        K::Condition => KindGuide {
            role: KindRole::Computation,
            summary: "A named boolean expression over typed inputs, reusable as a guard.",
            choose_when: &[
                "the text states when something is allowed, enabled or permitted, as a \
                 combination of input conditions",
                "the result is exactly true or false, and the caller does not need to know \
                 why",
            ],
            distinct_from: &[
                apart!(
                    K::Validator,
                    "when the caller must learn which check failed, or a rate of change is \
                     judged, it is a validator",
                ),
                apart!(
                    K::Observer,
                    "a level that switches on at one threshold and off at another is an \
                     observer's hysteresis, not a condition",
                ),
            ],
            notes: &[
                "declared inline inside a statechart it is generated beside the machine, \
                 but naming it in a transition guard does not call it; the host supplies \
                 the value (SCE_FORGE.md 4.4)",
            ],
            example: Example::Document(checkout_file!("sce-build/kind-examples/condition.scxml")),
        },
        K::Codec => KindGuide {
            role: KindRole::DataFormat,
            summary: "The byte layout of one frame, for encoding and decoding: each field's \
                      byte offset, bit size and byte order.",
            choose_when: &[
                "the text gives a message or frame layout: byte positions, bit widths, \
                 length fields, byte order",
                "the same bytes must be read and written identically by every consumer",
            ],
            distinct_from: &[
                apart!(
                    K::Algorithm,
                    "output whose length depends on the data (escaping, stuffing, \
                     run-length encoding) is built by an algorithm, not laid out by a codec",
                ),
                apart!(
                    K::EventSchema,
                    "the fields an SCXML event carries are an event-schema; a codec \
                     defines bytes on a wire",
                ),
            ],
            notes: &[
                "byte order defaults to big-endian; the source has to state the byte \
                 order rather than leave it to the default",
            ],
            example: Example::Document(checkout_file!("sce-build/kind-examples/codec.scxml")),
        },
        K::Procedure => KindGuide {
            role: KindRole::Behavior,
            summary: "A run-to-completion sequence of steps with branching and retry: it \
                      sends requests, branches on the replies, and always ends in a <final> \
                      state with a result.",
            choose_when: &[
                "the text describes a request-and-response sequence that finishes: send, \
                 wait for success or failure, retry up to a limit, report the outcome",
                "each run starts fresh and nothing is kept between runs",
            ],
            distinct_from: &[
                apart!(
                    K::Statechart,
                    "a statechart is long-lived and keeps its state between events; a \
                     procedure is run, completes, and holds nothing across runs",
                ),
                apart!(
                    K::Algorithm,
                    "an algorithm is a synchronous function that never waits; a procedure \
                     waits for the replies to what it sends",
                ),
            ],
            notes: &[
                "its <send> elements name a service request through sce:service, \
                 sce:subfunc, sce:payload and sce:addr, which the runtime's client \
                 interface carries out (SCE_FORGE.md 4.5)",
            ],
            example: Example::Document(checkout_file!("sce-build/kind-examples/procedure.scxml")),
        },
        K::Validator => KindGuide {
            role: KindRole::Computation,
            summary: "Range, rate-of-change and plausibility checks on inputs, reporting \
                      which check failed.",
            choose_when: &[
                "the text gives allowed ranges, a largest change per sample, or a \
                 plausibility rule across fields",
                "the caller must know why an input was rejected",
            ],
            distinct_from: &[
                apart!(
                    K::Condition,
                    "a condition yields true or false with no reason and remembers no \
                     previous value",
                ),
                apart!(
                    K::Filter,
                    "a filter changes the signal; a validator only judges it",
                ),
            ],
            notes: &["a rate-of-change rule keeps the previous accepted value between calls"],
            example: Example::Document(checkout_file!("sce-build/kind-examples/validator.scxml")),
        },
        K::Filter => KindGuide {
            role: KindRole::Computation,
            summary: "Filtering of a sampled signal: moving average, low-pass (exponential \
                      smoothing), or debounce.",
            choose_when: &[
                "the text asks to smooth a signal, average it over a number of samples, or \
                 accept a change only after it repeats for a number of samples",
                "the output depends on recent samples, not only on the current one",
            ],
            distinct_from: &[
                apart!(
                    K::Validator,
                    "rejecting an implausible sample is a validator",
                ),
                apart!(
                    K::Transform,
                    "a formula over the current sample alone is a transform",
                ),
                apart!(
                    K::Observer,
                    "announcing that a value crossed a threshold is an observer, which may \
                     read the filter's output",
                ),
            ],
            notes: &[],
            example: Example::Document(checkout_file!("sce-build/kind-examples/filter.scxml")),
        },
        K::Interpolation => KindGuide {
            role: KindRole::Computation,
            summary: "Table interpolation in one or two dimensions: output values given at \
                      axis breakpoints, interpolated between them.",
            choose_when: &[
                "the text gives a characteristic curve or map: values at listed breakpoints \
                 of one or two inputs",
                "values between breakpoints are interpolated, and values outside the table \
                 follow a stated rule",
            ],
            distinct_from: &[
                apart!(
                    K::Lookup,
                    "exact keys with no values in between are a lookup",
                ),
                apart!(K::Transform, "a closed-form formula is a transform",),
            ],
            notes: &[
                "outside the table the output is clamped unless the document says \
                 extrapolate or error; the source has to say which",
            ],
            example: Example::Document(checkout_file!("sce-build/kind-examples/interpolation.scxml")),
        },
        K::Timer => KindGuide {
            role: KindRole::Behavior,
            summary: "One periodic timer: it fires an event every period, and may be \
                      restarted by an event and cancelled when a state is exited.",
            choose_when: &[
                "the text says something is sent or checked every fixed period: a \
                 heartbeat, a keep-alive, a polling tick",
                "a deadline is closed by leaving a state, so at most one expiry is observed",
            ],
            distinct_from: &[apart!(
                K::Statechart,
                "a one-shot timeout that no state exit closes is a delayed <send> in a \
                 statechart, cancelled when the awaited event arrives",
            )],
            notes: &[
                "periodic is the only schedule this kind has; there is no one-shot form \
                 (SCE_FORGE.md 4.10)",
            ],
            example: Example::Document(checkout_file!("sce-build/kind-examples/timer.scxml")),
        },
        K::Observer => KindGuide {
            role: KindRole::Behavior,
            summary: "Threshold monitoring with hysteresis: an event when a value enters a \
                      band, and another when it leaves it at a separate level.",
            choose_when: &[
                "the text gives a warning or alarm level and a different level at which it \
                 clears",
                "the requirement is to announce the crossings, not to act on them",
            ],
            distinct_from: &[
                apart!(
                    K::Condition,
                    "a single comparison with no separate clearing level is a condition",
                ),
                apart!(
                    K::Statechart,
                    "what the system does after the announcement is a statechart that \
                     receives the event",
                ),
            ],
            notes: &[],
            example: Example::Document(checkout_file!("sce-build/kind-examples/observer.scxml")),
        },
        K::Algorithm => KindGuide {
            role: KindRole::Computation,
            summary: "A pure synchronous function with bounded loops, local variables and \
                      early returns, including building a byte buffer from its input.",
            choose_when: &[
                "the text describes a computation as steps: iterate, accumulate, search, \
                 branch, return",
                "the output is built from input data of varying length: a checksum, \
                 escaping, framing",
            ],
            distinct_from: &[
                apart!(K::Transform, "one expression per output needs no algorithm",),
                apart!(
                    K::Procedure,
                    "an algorithm never waits for an event or a reply",
                ),
                apart!(K::Codec, "a fixed field layout is a codec",),
            ],
            notes: &[],
            example: Example::Document(checkout_file!("sce-build/kind-examples/algorithm.scxml")),
        },
        K::Link => KindGuide {
            role: KindRole::PlatformResource,
            summary: "A byte-stream endpoint of the platform: its transport class, the \
                      codec that frames its messages, its backpressure policy and the pool \
                      its frames are staged in.",
            choose_when: &[
                "the text specifies how bytes enter and leave the device over a transport, \
                 and what happens when a sender outpaces the receiver",
            ],
            distinct_from: &[
                apart!(
                    K::Codec,
                    "the layout of the messages a link carries is a codec, which the link \
                     names as its framer",
                ),
                apart!(
                    K::Worker,
                    "the task that consumes what the link receives is a worker",
                ),
            ],
            notes: &[
                "names its framer codec and its stage pool by reference; each is a \
                 document of its own",
            ],
            example: Example::Document(checkout_file!("sce-build/kind-examples/link.scxml")),
        },
        K::BufferPool => KindGuide {
            role: KindRole::PlatformResource,
            summary: "A fixed table of memory slots handed to DMA hardware: slot count, slot \
                      size, memory section, alignment and cache policy, with a lifecycle \
                      for each slot.",
            choose_when: &[
                "the text specifies where transfer buffers live in memory, how many there \
                 are and how large, for DMA or zero-copy I/O",
            ],
            distinct_from: &[apart!(
                K::BoundedCollection,
                "a bounded-collection holds typed elements; a buffer-pool holds raw byte \
                 slots that hardware reads and writes",
            )],
            notes: &[],
            example: Example::Document(checkout_file!("sce-build/kind-examples/buffer-pool.scxml")),
        },
        K::Worker => KindGuide {
            role: KindRole::PlatformResource,
            summary: "A concurrent execution context that consumes what a link receives \
                      through an inbox, which is a queue it imports.",
            choose_when: &[
                "the text specifies a task that processes incoming messages independently \
                 of whoever sends them",
            ],
            distinct_from: &[
                apart!(
                    K::Statechart,
                    "the logic run for each message may be a statechart; the worker is the \
                     context it runs in",
                ),
                apart!(K::Link, "the endpoint a worker reads from is a link"),
            ],
            notes: &[
                "reads a link it imports with <sce:import kind=\"link\">; the import is \
                 followed wherever it points, so a check of the worker alone still \
                 reads the link, its framer and its buffer pool",
                "its inbox is a queue it imports with <sce:import kind=\"queue\"> and \
                 names with <sce:inbox ref>; the queue declares one consumer, the \
                 worker, and owns the capacity and the algorithm",
            ],
            example: Example::Document(checkout_file!("sce-build/kind-examples/worker.scxml")),
        },
        K::BoundedCollection => KindGuide {
            role: KindRole::PlatformResource,
            summary: "A typed container whose capacity is fixed when the program is built \
                      and whose occupancy varies while it runs.",
            choose_when: &[
                "the text specifies a table of at most N entries that are added and \
                 removed at run time (subscriptions, sessions, pending requests) where \
                 memory cannot be allocated on demand",
            ],
            distinct_from: &[
                apart!(K::BufferPool, "raw byte slots for DMA are a buffer-pool",),
                apart!(
                    K::Lookup,
                    "a table whose contents are fixed when the program is built is a lookup",
                ),
            ],
            notes: &["names its element type by reference; the element is declared elsewhere"],
            example: Example::Document(checkout_file!(
                "sce-build/kind-examples/bounded-collection.scxml"
            )),
        },
        K::Queue => KindGuide {
            role: KindRole::PlatformResource,
            summary: "A first-in first-out queue that hands elements from one execution \
                      context to another (a task, an interrupt handler, a thread) with a \
                      stated guarantee that no context waits on another.",
            choose_when: &[
                "the text specifies elements passed between tasks, threads or an interrupt \
                 handler and a task, in the order they were produced",
                "the text says how many contexts produce and how many consume, or that one \
                 side must never be held up by the other",
                "the text asks for a queue that does not allocate, or for one with no limit \
                 on how many elements it holds",
            ],
            distinct_from: &[
                apart!(
                    K::BoundedCollection,
                    "a bounded-collection is a table whose entries are added, looked up and \
                     removed by position or key; a queue only ever gives back the oldest \
                     element",
                ),
                apart!(
                    K::Worker,
                    "a worker is the execution context that reads one inbox; a queue is the \
                     hand-over between contexts and says nothing about what runs",
                ),
                apart!(
                    K::BufferPool,
                    "buffer-pool slots are raw byte regions lent out for DMA, not elements \
                     delivered in order",
                ),
                apart!(
                    K::BroadcastLog,
                    "a queue hands each element to exactly one reader, which removes it; a \
                     broadcast-log keeps the latest entries for every reader, each at its own \
                     pace, and a full one forgets its oldest",
                ),
            ],
            notes: &[
                "names its element type by reference; the element is declared elsewhere",
                "states how many producers and consumers, and the progress it must give \
                 (wait-free, lock-free or blocking); a combination no algorithm can keep is \
                 refused, not weakened",
                "the document names no algorithm and no memory ordering",
                "exactly one storage: bounded (a fixed capacity), segmented (grows from an \
                 allocator) or intrusive (the caller owns every node)",
            ],
            example: Example::Document(checkout_file!("sce-build/kind-examples/queue.scxml")),
        },
        K::BroadcastLog => KindGuide {
            role: KindRole::PlatformResource,
            summary: "A bounded log that one execution context appends to and any number of \
                      readers read, each by a cursor of its own: reading removes nothing, and \
                      when the log is full the oldest entry is forgotten and a reader that was \
                      too slow is told how many entries it missed.",
            choose_when: &[
                "the text asks for a ring of the latest N records that several readers each \
                 read in full, at their own pace",
                "the text says a full buffer overwrites its oldest record rather than refusing \
                 the writer or waiting for a reader",
                "the text says a reader that falls behind must learn how many records it \
                 missed, or must resume from the oldest record still held",
                "the text says a slow or stopped reader must never hold the producer up",
            ],
            distinct_from: &[
                apart!(
                    K::Queue,
                    "a queue gives each element to one reader, which removes it, and refuses \
                     the writer when it is full; a broadcast-log keeps every entry for all \
                     readers and forgets the oldest when it is full",
                ),
                apart!(
                    K::BoundedCollection,
                    "a bounded-collection is a table whose entries are added, looked up and \
                     removed by position or key; a broadcast-log is a sequence that is only \
                     appended to",
                ),
                apart!(
                    K::BufferPool,
                    "buffer-pool slots are raw byte regions lent out for DMA, not records \
                     published in order",
                ),
            ],
            notes: &[
                "names its element type by reference; the element is declared elsewhere, and \
                 its encoded size must be fixed when the program is built",
                "states the producer cardinality (one is offered: with several producers the \
                 document is accepted and refused), the progress it must give, and the \
                 retention, the number of latest entries a reader may rely on",
                "the loss is reported to the reader that suffered it and counted nowhere else: \
                 the log keeps no count of overwrites",
                "the document names no algorithm and no memory ordering",
                "a backend generates it from a document set that holds the element's \
                 document (the codegen matrix's BROADCAST_LOG_BACKENDS lists the backends that \
                 hold every element); Swift writes it for the elements its codec lowers, a \
                 frame of fixed-width integers, and refuses any other element by naming the \
                 codec and the construct (generate/unsupported-feature)",
            ],
            example: Example::Document(checkout_file!("sce-build/kind-examples/broadcast-log.scxml")),
        },
        K::FeatureModel => KindGuide {
            role: KindRole::Variability,
            summary: "The features of a product line and what each requires: the names a \
                      statechart's sce:requires conditions are written in, so that one \
                      document is built with or without each feature.",
            choose_when: &[
                "the text says a part of the behaviour is present only in some builds (a \
                 client-only build, an optional capability, a Cargo feature, a Kconfig option)",
                "the text says one optional capability makes sense only when another is present",
            ],
            distinct_from: &[
                apart!(
                    K::Statechart,
                    "the states, transitions and actions are a statechart; a feature model only \
                     names the features that decide which of them a build keeps",
                ),
                apart!(
                    K::Condition,
                    "a condition is evaluated while the machine runs; a feature is decided when \
                     the code is built, and a feature that is off leaves no code behind",
                ),
            ],
            notes: &[
                "a declaration: it emits nothing; a statechart imports it with \
                 <sce:import kind=\"feature-model\"> and gates its elements with sce:requires",
                "states requires and nothing else: a build's features are the union of the \
                 features its dependents ask for, so an exclusion or a choice of one is not \
                 modelled (ADR 0057 §1)",
                "a feature name is lower-case letters and digits in words joined by single \
                 hyphens, the spelling Cargo takes as written",
            ],
            example: Example::Document(checkout_file!("sce-build/kind-examples/feature-model.scxml")),
        },
        K::Enum => KindGuide {
            role: KindRole::DataFormat,
            summary: "A closed set of named values, each with its own fixed wire number.",
            choose_when: &[
                "the text lists named values (status codes, modes, reasons) with the number \
                 each is encoded as",
            ],
            distinct_from: &[
                apart!(
                    K::Lookup,
                    "several keys sharing one output, or an answer for a key nobody listed, \
                     is a lookup",
                ),
                apart!(
                    K::EventSchema,
                    "the fields an event carries are an event-schema, which may use an enum \
                     as a field's type",
                ),
            ],
            notes: &[],
            example: Example::Document(checkout_file!("sce-build/kind-examples/enum.scxml")),
        },
        K::EventSchema => KindGuide {
            role: KindRole::DataFormat,
            summary: "The typed payload of one named SCXML event: the fields its _event.data \
                      carries.",
            choose_when: &[
                "the text specifies what data accompanies a named event or notification",
                "machines that send and receive the event must agree on its fields",
            ],
            distinct_from: &[
                apart!(K::Codec, "the bytes of a message on a wire are a codec",),
                apart!(
                    K::Enum,
                    "the closed set of values one field may take is an enum",
                ),
            ],
            notes: &[
                "cannot be declared for the W3C built-in events: error.*, done.state.*, \
                 done.invoke.*",
                "an event that carries no data is still declared: <datamodel \
                 sce:payload=\"none\"/> when the text says it carries none, and the \
                 <datamodel> marked sce:unresolved, with the reason, when the text does not \
                 say — never an invented field; an empty <datamodel> with neither is refused",
            ],
            example: Example::Document(checkout_file!("sce-build/kind-examples/event-schema.scxml")),
        },
        K::TextTemplate => KindGuide {
            role: KindRole::Computation,
            summary: "A text with typed holes, rendered by one pure function into the same \
                      bytes on every backend; a text from outside the program is put between \
                      two fence markers, every marker removed from it, and the longest text \
                      it renders is known when the program is built.",
            choose_when: &[
                "the text gives a message, a notification body or a prompt with places a \
                 value is put into",
                "the text says part of a message comes from a person or another program and \
                 must be marked as data, not as instructions",
                "the text bounds how long the composed message may be",
            ],
            distinct_from: &[
                apart!(
                    K::Interpolation,
                    "an interpolation computes a number from a table of points; a text \
                     template composes a text from named holes",
                ),
                apart!(
                    K::EventSchema,
                    "the fields an event carries are an event-schema; a text template is \
                     rendered into one text a statechart holds",
                ),
            ],
            notes: &[
                "a hole is a string[B], a fixed-width integer or a value of a closed enum; a \
                 text hole states sce:trust, trusted or untrusted",
                "a template with an untrusted hole declares one <sce:fence open close>, two \
                 markers of printable ASCII the template's own text does not hold",
                "a sce-static statechart renders it with <sce:render template location>, one \
                 <sce:set name expr> per hole, into a string variable whose bound is at least \
                 the template's MAX_LEN",
            ],
            example: Example::Document(checkout_file!("sce-build/kind-examples/text-template.scxml")),
        },
        K::Union => KindGuide {
            role: KindRole::DataFormat,
            summary: "A value that is exactly one of several shapes, told apart by a tag of a \
                      closed enum: one case per variant, each case the record of an event \
                      schema or nothing, so which fields a value has is stated by its type.",
            choose_when: &[
                "the text says a value is one of several kinds, and each kind carries fields \
                 of its own",
                "a record would hold fields that are meaningful only for some values of one of \
                 its other fields, and null for the rest",
            ],
            distinct_from: &[
                apart!(
                    K::Enum,
                    "an enum is a closed set of names that carry nothing; a union's tag is an \
                     enum, and each of its cases may carry a record",
                ),
                apart!(
                    K::EventSchema,
                    "an event schema is one record, holding every one of its fields; a union \
                     holds the fields of exactly one case",
                ),
                apart!(
                    K::Codec,
                    "a codec's <sce:variant> describes the bytes of a frame another program \
                     writes; a union is a value of the language, with a JSON form SCE writes",
                ),
            ],
            notes: &[
                "the tag is the one <data> of the <datamodel>: its id is the key the tag is \
                 written under, and its sce:type an enum:<alias> of a closed enum the document \
                 imports",
                "one <sce:case variant record> per variant of that enum, record the alias of \
                 an imported event schema or left out for an empty case; no case's record \
                 declares the tag's key",
                "a field, a variable or a slot holds one as union:<alias>; Rust and Kotlin \
                 generate the union and a field that holds it, and every other backend refuses \
                 both by name",
            ],
            example: Example::Document(checkout_file!("sce-build/kind-examples/union.scxml")),
        },
        K::TestTemplate => KindGuide {
            role: KindRole::Verification,
            summary: "What a test expects of a message, or what it sends: one matcher over a \
                      value of an event schema's record or of a type it holds (a specific \
                      value, any value, a range, a list of values, a complement, an absent \
                      field, a length restriction), with value parameters a test binds where \
                      it names the template.",
            choose_when: &[
                "the text says what a received message must hold for a test to pass: which \
                 fields must have which values, which may have any value, which may be absent",
                "a test sends a message whose every field the text fixes",
            ],
            distinct_from: &[
                apart!(
                    K::EventSchema,
                    "an event schema declares the fields a message has; a template says \
                     which values of them a test accepts or sends, and is written over a \
                     schema",
                ),
                apart!(
                    K::Condition,
                    "a condition is an expression a program evaluates over its inputs; a \
                     template is matched against a message by the test runtime and holds no \
                     expression",
                ),
            ],
            notes: &[
                "the root's sce:type is the template's type; a template a send or a receive \
                 names has the type record:<alias> of an imported event schema, or of an \
                 imported codec, whose value is its record view",
                "a formal parameter is a <data sce:direction=\"in\"> with no expr; a matcher \
                 names it with param, and a reference binds it with args",
                "a template a send names is specific: values only, no matching symbol \
                 (docs/SCE_TEST_PROFILE.md §6.2)",
                "every backend generates it: a unit that declares match (Rust, Kotlin, Python \
                 and Swift: matches, Go: Matches, C11: <name>_matches) and, for a specific \
                 template, value (Go: Specific, C11: <name>_value), Swift's two as members of \
                 an enum named by the document; Rust and Kotlin also over a union, which C++, \
                 Go, Python, C11 and Swift refuse by name",
            ],
            example: Example::Document(checkout_file!("sce-build/kind-examples/test-template.scxml")),
        },
        K::TestPortType => KindGuide {
            role: KindRole::Verification,
            summary: "The messages a port of a test component carries, each an imported event \
                      schema with the way it travels, seen from the component that owns the \
                      port: in, out or inout.",
            choose_when: &[
                "the text names a channel between the tester and the system under test, or \
                 between two test components, and the messages that travel on it",
            ],
            distinct_from: &[
                apart!(
                    K::EventSchema,
                    "an event schema is one message's fields; a port type lists the messages a \
                     port carries and which way each travels",
                ),
                apart!(
                    K::Link,
                    "a link is a transport endpoint the generated code drives; a port type is \
                     a channel of a test, joined to another port by the test configuration",
                ),
            ],
            notes: &[
                "one <sce:message type direction> per message, type the alias of an imported \
                 event schema or codec, each listed once; a codec's value is its record view, \
                 which no backend generates yet",
                "one <sce:map-parameter id type> per value the system adapter is handed with a \
                 system port of the type, an address or a side that opens a link; it has no \
                 default, since every map of such a port gives it",
                "no backend writes a file for it: the units of the components and \
                 configurations that read it hold what they need of it by name",
            ],
            example: Example::Document(checkout_file!("sce-build/kind-examples/test-port-type.scxml")),
        },
        K::TestComponent => KindGuide {
            role: KindRole::Verification,
            summary: "What a tester does, as a sce-static statechart: it sends messages through \
                      its ports, branches on the messages it receives and on its timers' \
                      timeouts, and sets the test's verdict.",
            choose_when: &[
                "the text says what the tester does: send a request, wait for a reply within a \
                 time, decide pass or fail",
                "a part of a test runs alongside another and is created by it (a parallel test \
                 component)",
            ],
            distinct_from: &[
                apart!(
                    K::Statechart,
                    "a statechart is the system's behaviour; a test component is the tester's, \
                     its transitions branches on a port's message or a timer's timeout and its \
                     outcome a verdict set with <sce:setverdict>",
                ),
                apart!(
                    K::Timer,
                    "the timer kind fires periodically for the system; a test timer is \
                     one-shot, started and stopped by the component, and its timeout is a \
                     branch",
                ),
            ],
            notes: &[
                "declares datamodel=\"sce-static\", its ports with <sce:test-port id type> and \
                 its timers with <sce:test-timer id duration>",
                "a <transition sce:receive=\"<port>\" sce:test-template=\"<alias>\"> is a \
                 receive branch, a <transition sce:timeout=\"<timer>\"> a timeout branch; a \
                 <send type=\"http://sce.dev/ext/test-port\" target=\"<port>\" \
                 sce:test-template=\"<alias>\"> sends a specific template",
                "a <data sce:module-parameter=\"true\"> has no expr: its value is the suite's \
                 module parameter of the same id",
                "every backend generates it: its statechart machine, each branch a \
                 transition on the round's snapshot, and beside it the component the \
                 profile's runtime drives, which reads each module parameter from the run \
                 before the machine starts",
            ],
            example: Example::Document(checkout_file!("sce-build/kind-examples/test-component.scxml")),
        },
        K::TestConfiguration => KindGuide {
            role: KindRole::Verification,
            summary: "Who takes part in a test case and how their ports are joined: the main \
                      test component, each parallel test component, the ports of the test \
                      system interface, a map from a component port to one of them and a \
                      connect between two component ports.",
            choose_when: &[
                "the text says which testers take part in a test, which of them talk to the \
                 system under test and which to each other",
            ],
            distinct_from: &[
                apart!(
                    K::TestCase,
                    "a test case is one entry a suite runs and names one configuration; the \
                     configuration is the arrangement it runs in, which several test cases may \
                     share",
                ),
                apart!(
                    K::Worker,
                    "a worker is an execution context of the system; a test component of a \
                     configuration is a tester, created and joined to its peers for one test \
                     case",
                ),
            ],
            notes: &[
                "exactly one <sce:mtc type>; one <sce:ptc id type> per PTC, never named mtc, \
                 created by the component's <invoke> of the same id",
                "one <sce:system-port id type> per port of the test system interface; every \
                 port takes part in exactly one <sce:map> or <sce:connect>",
                "a <sce:map> holds one <sce:map-param name> per <sce:map-parameter> of its system \
                 port's type, with a value the configuration fixes or the module-parameter of \
                 the suite it is from; no backend generates one yet",
                "every backend generates it: a unit whose configuration() is the table the \
                 profile's runtime reads, whose machine() makes each component's machine \
                 and whose moduleParameters() (Rust and Python: module_parameters()) lists \
                 what they read, each named with a capital on Go (Configuration()), after \
                 the document on C11 (<name>_configuration(), <name>_machines() over \
                 storage the caller places, <name>_module_parameters()) and as members of \
                 an enum named by the document on Swift",
            ],
            example: Example::Document(checkout_file!(
                "sce-build/kind-examples/test-configuration.scxml"
            )),
        },
        K::TestCase => KindGuide {
            role: KindRole::Verification,
            summary: "One test case: its name in the suite and the test configuration it runs \
                      in. Its behaviour is the configuration's main test component.",
            choose_when: &["the text names a test by what it checks, as one entry of a test plan"],
            distinct_from: &[
                apart!(
                    K::TestSuite,
                    "a suite runs test cases in order and selects each by feature; a test \
                     case is one of them",
                ),
                apart!(
                    K::TestComponent,
                    "a test component is the behaviour of a tester; a test case names the \
                     configuration whose main test component that behaviour is",
                ),
            ],
            notes: &[
                "the root's sce:configuration names an imported test configuration, and its \
                 sce:description says in one sentence, to the person who picks the test \
                 case, what it is to show",
                "every backend generates it: a unit whose testCase() (Rust and Python: \
                 test_case(), Go: TestCase(), C11: <name>_test_case(), Swift: a member of an \
                 enum named by the document) is the entry the suite's runner reads",
            ],
            example: Example::Document(checkout_file!("sce-build/kind-examples/test-case.scxml")),
        },
        K::TestSuite => KindGuide {
            role: KindRole::Verification,
            summary: "The test cases to run, in order, each with its time limit and the feature \
                      condition that selects it, and the module parameters the test components \
                      read.",
            choose_when: &[
                "the text lists the tests of a product, their order, which apply to which \
                 product variant, and how long each may take",
            ],
            distinct_from: &[
                apart!(
                    K::FeatureModel,
                    "a feature model declares the features of a product line; a suite selects \
                     its test cases by a condition over the features of the one it imports",
                ),
                apart!(
                    K::TestCase,
                    "a test case is one test; a suite is the ordered list a run executes",
                ),
            ],
            notes: &[
                "a scenario set states what the specification says should be observed and is \
                 judged against the design; a suite runs test cases against an \
                 implementation, and a scenario is not lowered into one (docs/adr/0091, \
                 answer 7)",
                "one <sce:execute test-case guard requires> per test case, in run order; \
                 guard is a delay in whole microseconds, requires a condition over the \
                 imported feature model",
                "the root's sce:suite-version is the author's version of the suite, a text; \
                 it may be left out",
                "one <sce:module-parameter id type value description secret> per module \
                 parameter: a scalar, string[N] or bytes[N] type; its value is a literal \
                 default, and a parameter with none is given its value by whoever runs a \
                 test case that reads it; its description says what the value is to the \
                 person who gives it; secret=\"true\" marks one no document holds, which \
                 has no value",
                "every backend generates it: a unit whose suite() (Go: Suite(), C11: \
                 <name>_suite() in storage the caller places, Swift: a member of an enum \
                 named by the document) the runner (SCE::Test::runSuite, \
                 sce_rust_runtime::test::run_suite, com.sce.runtime.test.runSuite, \
                 testprofile.RunSuite, sce_runtime.testprofile.run_suite, \
                 sce_test_run_suite, SceTestProfile.runSuite) runs in a world of the \
                 features",
            ],
            example: Example::Document(checkout_file!("sce-build/kind-examples/test-suite.scxml")),
        },
        K::Properties => KindGuide {
            role: KindRole::Specification,
            summary: "What one statechart promises, as its user sees it: the assumptions of its \
                      environment and the guarantees of the machine under them, each a condition \
                      over the observation the machine leaves at the end of every macrostep, \
                      judged by a model checker over the machine's model.",
            choose_when: &[
                "the text says what must never happen, whatever the events (two outputs at once, \
                 a state entered without its permission)",
                "the text says that after something, something else must come (a request is \
                 answered, an opened door is closed again)",
                "the text says what the machine may rely on from the outside (a sensor reports \
                 again and again, a command never comes twice in a row)",
            ],
            distinct_from: &[
                apart!(
                    K::Statechart,
                    "a statechart says what the machine does; a properties document says what it \
                     must and must not do, and is kept apart so who edits the machine does not \
                     edit what it is held to",
                ),
                apart!(
                    K::Exploration,
                    "an exploration names the values a search is made over and claims nothing; \
                     the properties are the claims",
                ),
                apart!(
                    K::TestSuite,
                    "a suite runs chosen tests against an implementation; a property is judged \
                     over every behaviour of the machine's model within the exploration",
                ),
            ],
            notes: &[
                "one <sce:machine src>; any number of <sce:observer id src>, each a statechart \
                 that takes every observation as its event and remembers what a property needs; \
                 at most one <sce:assume> and one <sce:guarantee>, which a document that \
                 declares a refinement may leave out",
                "an assumption may also hold <sce:arrival when=\"settled\"/>: the host gives the \
                 next event from outside only to a settled machine, and the machine must settle \
                 again",
                "five forms, each named by the sce:req token it states (req): <sce:always cond>, \
                 <sce:step cond> (previous(...) reads the observation before), <sce:recurs cond \
                 unless>, <sce:leads-to from to> and <sce:possible cond from> (from where \
                 from holds, where it is written)",
                "a condition reads In('s') of the machine, a value the machine publishes by its \
                 <data> id, the name of the event the macrostep took as _event.name, and an \
                 observer as id.In('s') or id.x; an assumption reads only the event that comes",
                "at most one <sce:refines req src spec> names a promise module its user writes and \
                 maps each of its constants and variables by <sce:map name expr|value>, or by \
                 <sce:case when> elements and an <sce:otherwise>; a map may read every <data> and \
                 prophecy('id') of a <sce:prophecy id predicts when>; <sce:clause action> exports \
                 a step of the promise (docs/adr/0156, D6)",
                "a declaration: it emits nothing; sce-codegen formal properties judges it with \
                 an exploration of the same machine",
                "one <sce:deployment src> may stand where <sce:machine> would, the YAML of a \
                 deployment of machines: each guarantee is then judged over the product of \
                 the machines the exploration names, one of progress with what each binding \
                 promises its wire and no more, and a condition reads each machine by its name \
                 in the deployment, as first.In('s'), first.x or first.sent('#to', 'event') \
                 (docs/adr/0214, D6 and D8)",
                "of a deployment it may also hold the argument by which its guarantees follow \
                 from each machine's own: one <sce:contract machine properties> per machine, the \
                 properties it is judged alone by, and one <sce:discharge assume of by from> per \
                 assumption of one machine that a guarantee of another discharges; an \
                 exploration that writes <sce:composed/> judges by it (docs/adr/0214, D9)",
            ],
            example: Example::Document(checkout_file!("sce-build/kind-examples/properties.scxml")),
        },
        K::Exploration => KindGuide {
            role: KindRole::Specification,
            summary: "The finite values a model checker's search of one statechart is made over: \
                      the events that may come from outside and the most that come in one run.",
            choose_when: &[
                "a properties document of the machine is to be judged, and the events from \
                 outside and their number have to be made finite",
            ],
            distinct_from: &[apart!(
                K::Properties,
                "the properties are the claims; an exploration only bounds the search, and a \
                 bound it reaches is named with every verdict, never read as what cannot happen",
            )],
            notes: &[
                "one <sce:machine src>, the machine the properties document names too; its \
                 features, where the machine carries feature conditions, name the variant it \
                 is built as, and its host-processors the types of the Event I/O Processors \
                 its host is declared to serve, each as generate is given it",
                "at most one <sce:outside most>, holding one <sce:event name> per event that may \
                 come; with none, no event comes. most is left out exactly where the properties \
                 assume <sce:arrival when=\"settled\"/>",
                "an event that carries data names the values it may carry, one <sce:value> each, \
                 a JSON value (a byte string written {\"hex\": \"...\"}); a <data> the deployment \
                 supplies names its values in one <sce:deployed data>, chosen once as the session \
                 starts, and an input of the host's in one <sce:sampled data>, chosen as each turn \
                 opens; the records a payload a host verifies may read as (sce:payload) are named \
                 in one <sce:decoded schema> per schema",
                "one <sce:outside invoke most> more for each child session of the machine a peer \
                 may send to, `invoke` the ids of the <invoke>s from the machine to it joined by \
                 `/`: the events that may come to it, their values and the most that come in one \
                 session of it (docs/adr/0261, D4)",
                "of a deployment (<sce:deployment src> where <sce:machine> would stand): one \
                 <sce:member machine exploration> per machine of the product, its name in the \
                 deployment and the exploration it is judged alone with, and one <sce:wire \
                 most>, the most events a wire holds at once, where a member sends another; no \
                 <sce:outside>, <sce:deployed>, <sce:sampled> or <sce:decoded> (docs/adr/0214, \
                 D7)",
                "of a deployment, one <sce:journal most>, the most entries a journal holds, \
                 where a member follows the journal of another (follows: of the deployment): \
                 the follower takes each fact the other says in the order said, each once \
                 (docs/adr/0214, D5)",
                "of a deployment, one <sce:group most>, the most changes a causal group holds, \
                 where a member sends by a binding of delivery: causal and another member is of \
                 its group's view: each change comes to every other member of the view once, \
                 after each change its maker had delivered (docs/adr/0214, D6)",
                "of a deployment, one <sce:composed/> may stand where <sce:wire most>, \
                 <sce:journal most> and <sce:group most> would: no product is searched, each \
                 member is judged alone by the contract the properties name for it, and the \
                 discharges written there compose the verdicts (docs/adr/0214, D9)",
                "a declaration: it emits nothing, and a build never reads it",
            ],
            example: Example::Document(checkout_file!("sce-build/kind-examples/exploration.scxml")),
        },
        K::View => KindGuide {
            role: KindRole::Computation,
            summary:
                "A read model: a relational query over a machine's bounded keyed tables (from, \
                      join, where, group, select, order), read into a typed plan before it runs, \
                      its key and its total order inferred, its value maintained by each change \
                      and computed for a viewer only from the rows the viewer may read; or a \
                      document of the relations who may read a row is derived by.",
            choose_when: &[
                "the text asks for a list a screen or a client shows, joined across tables, \
                 grouped, counted and ordered, kept up to date as the rows change",
                "what one reader sees is a selection of the rows by who the reader is: a \
                 member of a project, an owner, a person a group holds",
                "the answer must not grow in cost with the number of rows when one row changes",
            ],
            distinct_from: &[
                apart!(
                    K::Algorithm,
                    "an algorithm walks tables by hand and computes its answer whole on each \
                     call; a view states the query, so its plan, its key, its order and the rows \
                     it reads are known to the build, and it is maintained by each change",
                ),
                apart!(
                    K::BoundedCollection,
                    "a bounded collection is a slot table addressed by handles; a view reads \
                     tables by key, as relations",
                ),
            ],
            notes: &[
                "at most one <sce:viewer of=\"person|instance\">; one <sce:table name type|view> \
                 per table, each with one <sce:visible relations relation object at> or \
                 public=\"true\"",
                "before its tables, one <sce:param name type> per value a read supplies, each \
                 with at most one <sce:visible relations relation>, and after its result, \
                 where it is read by pages, one <sce:page type after examines>",
                "one <sce:query>: <sce:from table as>, then <sce:join table as on kind> and \
                 <sce:where cond> in order, then one <sce:group by> (field, count, sum, min, \
                 max, nest name row order bound) or <sce:select>, then at most one \
                 <sce:order by>, each key asc or desc and, where it may be absent, \
                 absent first or absent last; \
                 and one <sce:result type key bound>",
                "a document of relations holds one set of relation tuples and one \
                 <sce:relation name object> per relation, its children <sce:direct subjects everyone>, \
                 <sce:computed relation>, <sce:through relation then>, <sce:all> and \
                 <sce:but-not>",
                "no backend lowers a view yet: Rust is its lane, and every other backend \
                 refuses it by name (view/backend-unsupported)",
            ],
            example: Example::Document(checkout_file!("sce-build/kind-examples/view.scxml")),
        },
        K::Inductive => KindGuide {
            role: KindRole::DataFormat,
            summary: "A recursive group of types: records and unions, each a member, that may \
                      name each other, so that a value of a member is a tree of at most the \
                      number of nodes its use states.",
            choose_when: &[
                "the text describes data that holds data of its own kind: a configuration \
                 value whose lists and objects hold values, a trie of key paths, the syntax \
                 tree of an expression, the nested fields of a dissected message",
                "the text bounds how much of the data there may be, and not how deep it nests",
            ],
            distinct_from: &[
                apart!(
                    K::EventSchema,
                    "an event schema is one record whose fields hold no record of its own \
                     kind; a record that holds itself, directly or through others, is a member \
                     of an inductive document",
                ),
                apart!(
                    K::Union,
                    "a union whose cases never hold the union again is a union document; one \
                     whose cases hold it, through their records, is a member of an inductive \
                     document",
                ),
                apart!(
                    K::BoundedCollection,
                    "a bounded collection is a table of slots addressed by handles; the nodes \
                     of a tree are reached only through their parent, and no handle names one",
                ),
            ],
            notes: &[
                "one <sce:record name> or <sce:union name> per member, each holding a \
                 <datamodel> written as an event schema's or a union document's is; inside the \
                 document a member is named record:<name> or union:<name>, with no import and \
                 no bracket",
                "every member lies on a cycle of the document and has a finite value: a member \
                 that no member names again is an event schema or a union of its own",
                "another document imports one member at a time, <sce:import kind=\"inductive\" \
                 src member as>, and states its node bound where it uses it, record:<alias>[N], \
                 or a depth bound beside it, union:<alias>[N, depth D]",
                "no backend lowers a value of a member yet, so generation refuses it by name; \
                 Rust and C11 are its lanes (docs/adr/0164, D13)",
            ],
            example: Example::Document(checkout_file!("sce-build/kind-examples/inductive.scxml")),
        },
        K::Seam => KindGuide {
            role: KindRole::Specification,
            summary: "The boundary below which code is written by hand: its operations, the \
                      abstract state they keep, the world below it and their contracts, from \
                      which the interface of every implementation and the proof each \
                      implementation owes are generated.",
            choose_when: &[
                "the text names code no document generates, a driver, a host function, an \
                 adapter to a library, that other code relies on without reading it",
                "the text states what that code promises: what each call answers, what it \
                 leaves unchanged, what it may fail with and how long it may take",
            ],
            distinct_from: &[
                apart!(
                    K::Algorithm,
                    "an algorithm's body is written in the document and generated; a seam's \
                     body is written by hand below it, and only its contract is in the \
                     document",
                ),
                apart!(
                    K::Link,
                    "a link is an endpoint a statechart sends through, its framing and its \
                     pools; a seam is the contract of the code a link driver is, which every \
                     driver of the link's kind is proved against",
                ),
                apart!(
                    K::Properties,
                    "a properties document states what a machine promises; a seam states what \
                     code below every machine promises, one operation at a time",
                ),
            ],
            notes: &[
                "an optional <sce:world> of <sce:handle name>, one <sce:world-state> of \
                 <sce:field name type initial> and <sce:call name result> with \
                 <sce:param name type>, <sce:modifies field>, <sce:require cond> and \
                 <sce:ensure cond>",
                "an optional <sce:state> of <sce:field name type initial>, an optional \
                 <sce:init result> with <sce:fails outcome> and <sce:modifies field>, and one \
                 <sce:operation name result> or more with <sce:param>, <sce:fails outcome>, \
                 <sce:returns within>, <sce:modifies field>, <sce:require cond> and \
                 <sce:ensure cond>",
                "a frame lists the fields a call, the init or an operation may change, one \
                 <sce:modifies field> each, named as its contracts read them; every other \
                 field keeps its value, and one with none changes nothing \
                 (validation/seam-modifies-undeclared, validation/seam-modifies-not-a-field, \
                 validation/seam-modifies-repeated)",
                "every type is bounded: bool, a fixed-width integer, enum:<alias>, bytes[N] or \
                 list<T>[N..N] of the first three; a handle, handle:<name>, stands in a world \
                 call alone (validation/seam-type-unbounded)",
                "a postcondition reads result, old(e) and, in an operation or the init, \
                 world.<field>; a byte string is only copied, sliced with slice(b, from, to) \
                 and compared",
                "Rust and C11 generate its interface; every other backend refuses it by name \
                 (docs/adr/0170, D2)",
            ],
            example: Example::Document(checkout_file!("sce-build/kind-examples/seam.scxml")),
        },
        K::MessageCatalog => KindGuide {
            role: KindRole::DataFormat,
            summary: "The texts of one message set in one language: for each case of a union, or \
                      each variant of a closed enum, one message in Unicode MessageFormat 2, \
                      held to the arguments its case carries.",
            choose_when: &[
                "the text gives the sentences a person reads for each of a program's messages, \
                 in one language, to stand beside the same messages in other languages",
                "a sentence changes its words with a count, or writes a number, a date or a \
                 time as its language writes them",
            ],
            distinct_from: &[
                apart!(
                    K::TextTemplate,
                    "a text template is one text a program renders, the same bytes everywhere; \
                     a message of a catalog is formatted by the host in the reader's language",
                ),
                apart!(
                    K::Union,
                    "a union declares which messages there are and the arguments each carries; a \
                     catalog is their text in one language, and declares none",
                ),
                apart!(
                    K::Enum,
                    "an enum names a closed set of values; a catalog gives each of them, or each \
                     case of a union over them, its sentence",
                ),
            ],
            notes: &[
                "xml:lang on the root is the catalog's language, a BCP 47 tag in its canonical \
                 form (validation/message-catalog)",
                "one <sce:messages of> names the message set, an imported union or closed enum, \
                 and holds one <sce:message case> for each case of it, its text one message of \
                 MessageFormat 2 (validation/message-syntax)",
                "a variable $x of a message is the field x of its case's record; :string, \
                 :integer, :number, :sce:date, :sce:time, :sce:datetime and, in a Korean \
                 catalog, :sce:particle are the functions there are \
                 (validation/message-argument)",
                "a moment is a record:<alias> of sce:std/time/instant.scxml and a wall clock's \
                 date and time one of sce:std/time/civil_date_time.scxml, never an int64",
                "the catalogs of a build are generated together, in Rust alone: one unit for each \
                 message set, in every language the `languages:` of the deployment supports \
                 (docs/adr/0158, D5)",
            ],
            example: Example::Document(checkout_file!("sce-build/kind-examples/message-catalog.scxml")),
        },
        K::TensorGraph => KindGuide {
            role: KindRole::Computation,
            summary: "One exact integer function written as TOSA's operator graph: typed tensor \
                      inputs, constants and operators, each value defined once, whose result is \
                      the one TOSA 1.1.0's integer profile defines on every target.",
            choose_when: &[
                "the text gives a quantized network or a fixed integer pipeline over tensors: \
                 a matrix product, a rescale back to eight bits, a clamp, an argmax",
                "the function's weights are fixed when the document is written, inline or in a \
                 file held to its digest, and its answer must agree bit for bit wherever it runs",
            ],
            distinct_from: &[
                apart!(
                    K::Transform,
                    "a transform is one expression per scalar output; a tensor graph is a graph \
                     of TOSA operators over whole tensors of static shape",
                ),
                apart!(
                    K::Interpolation,
                    "an interpolation reads values off a table of breakpoints; a tensor graph \
                     computes with its constants through integer operators",
                ),
                apart!(
                    K::Algorithm,
                    "an algorithm's loops and branches are written by its author; a tensor \
                     graph's are the operators TOSA defines, and nothing else is written",
                ),
            ],
            notes: &[
                "sce:tosa-profile=\"PRO-INT\" on the root, the one profile admitted \
                 (tensor-graph/profile-not-admitted); the extensions its operators need, \
                 EXT-INT16, EXT-INT4 or EXT-DOUBLEROUND, are read from its types, and an \
                 experimental one is refused (tensor-graph/extension-not-admitted)",
                "inputs and outputs are <data id sce:direction sce:type=\"tensor\" sce:dtype \
                 sce:shape>; operators are <sce:op operator output dtype shape> in static single \
                 assignment form, each argument an attribute of its TOSA name",
                "the operators admitted are CONST, IDENTITY, RESHAPE, CLAMP, MATMUL, RESCALE, \
                 ARGMAX and the elementwise operators of PRO-INT, ADD, SUB, MUL, INTDIV, \
                 MAXIMUM, MINIMUM, ABS, NEGATE, CLZ, SELECT, the bitwise, logical and \
                 shift operators and the comparisons, the reductions REDUCE_ALL, REDUCE_ANY, \
                 REDUCE_MAX, REDUCE_MIN and REDUCE_SUM, CAST, TABLE, REVERSE, \
                 TRANSPOSE, SLICE, PAD, TILE, CONCAT, CONST_SHAPE, GATHER, SCATTER, \
                 AVG_POOL2D, MAX_POOL2D, CONV2D, CONV3D, DEPTHWISE_CONV2D, \
                 TRANSPOSE_CONV2D and RESIZE \
                 (tensor-graph/operator-not-admitted); a zero point, a multiplier, a \
                 shift and a table are the outputs of a CONST and a shape_t argument \
                 the output of a CONST_SHAPE (tensor-graph/argument-not-constant); a \
                 list such as TRANSPOSE's perms or CONCAT's input1 is written [1, 0]",
                "a value is defined once (tensor-graph/value-redefined) and read below its \
                 definition (tensor-graph/graph-not-acyclic); each operator is held to TOSA's \
                 checks of its types and shapes (tensor-graph/shape-mismatch)",
                "a CONST writes its values as its text, or names a file with src and sha256, the \
                 digest of its bytes (tensor-graph/constant-digest-mismatch)",
                "the graph is total on its domain, every value of each input's type, narrowed by \
                 an input's <sce:requires least most>, one bound for every element or one per \
                 element: an operator whose REQUIRE the bounds of what it reads do not show to \
                 hold, an accumulator that may leave its type, is refused \
                 (tensor-graph/unpredictable-reachable)",
                "every backend lowers it to one function of arrays of the integer type that \
                 holds its elements, which checks an input its <sce:requires> narrows at its \
                 entry and reports one outside the domain as a precondition failure, held bit \
                 for bit to the reference evaluator (docs/adr/0177, D9)",
            ],
            example: Example::Document(checkout_file!("sce-build/kind-examples/tensor-graph.scxml")),
        },
    }
}

fn serialize_kind<S: serde::Serializer>(kind: &ForgeKind, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(kind.as_attr())
}

/// One entry on the wire: the guide, plus the facts other modules decide.
#[derive(Debug, Serialize)]
pub struct KindRecord {
    #[serde(serialize_with = "serialize_kind")]
    pub name: ForgeKind,
    pub role: KindRole,
    pub summary: &'static str,
    pub choose_when: &'static [&'static str],
    pub distinct_from: &'static [Distinction],
    pub notes: &'static [&'static str],
    /// Whether the kind may be declared on a `<data>` inside a statechart
    /// — [`ForgeKind::is_inline_eligible`].
    pub inline_eligible: bool,
    /// The backends that emit the kind — [`codegen_matrix::lookup`]. Empty for
    /// a [`codegen_matrix::KindClass::Declaration`], which emits nothing on any
    /// backend. A backend whose runtime row has not landed for the kind
    /// ([`codegen_matrix::awaits_runtime`]) is not listed: generating it there
    /// is refused by name.
    pub backends: Vec<&'static str>,
    pub example: ExampleRecord,
}

/// [`Example`] on the wire, with the document's path in the SCE tree.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ExampleRecord {
    /// A document `check --lint` accepts and `pseudo` renders.
    Document { path: String, text: &'static str },
    /// No single document of this kind passes `check`, and why.
    Absent { because: &'static str },
}

impl ExampleRecord {
    fn of(kind: ForgeKind, example: Example) -> Self {
        match example {
            Example::Document(text) => ExampleRecord::Document {
                path: format!("{EXAMPLE_DIR}/{}.scxml", kind.as_attr()),
                text,
            },
            Example::Absent(because) => ExampleRecord::Absent { because },
        }
    }
}

impl KindRecord {
    pub fn of(kind: ForgeKind) -> Self {
        let guide = guide(kind);
        KindRecord {
            name: kind,
            role: guide.role,
            summary: guide.summary,
            choose_when: guide.choose_when,
            distinct_from: guide.distinct_from,
            notes: guide.notes,
            inline_eligible: kind.is_inline_eligible(),
            backends: Language::ALL
                .iter()
                .filter(|lang| matches!(codegen_matrix::lookup(kind, **lang), EmitOutcome::Emit))
                .map(|lang| codegen_matrix::language_wire_name(*lang))
                .collect(),
            example: ExampleRecord::of(kind, guide.example),
        }
    }
}

/// How a document declares its kind. A `kind` attribute in any other
/// namespace than `namespace` is not a declaration, and the document is
/// read as `default`.
#[derive(Debug, Serialize)]
pub struct Declaration {
    pub attribute: &'static str,
    pub namespace: &'static str,
    pub element: &'static str,
    #[serde(serialize_with = "serialize_kind")]
    pub default: ForgeKind,
    /// How the document states why it is its kind.
    pub basis: BasisDeclaration,
}

/// `<sce:kind-basis>` as an author writes it
/// (docs/SCE_ACCEPTED_SUBSET.md §2.10.1): named here so a client outside
/// the tree has the grammar from the product that will check it.
#[derive(Debug, Serialize)]
pub struct BasisDeclaration {
    /// The root child that holds it.
    pub element: &'static str,
    /// What it contains: one or more evidence, any number rejected.
    pub evidence: &'static str,
    pub rejected: &'static str,
    /// A basis for a transform, as it sits directly under the root.
    /// `sce-build/tests/every_kind_example_is_accepted.rs` puts it into
    /// the transform example and requires `check` to accept the result.
    pub example: &'static str,
}

/// The example a [`BasisDeclaration`] carries.
pub const BASIS_EXAMPLE: &str = "<sce:kind-basis>\n  \
    <sce:evidence provenance=\"SPEC-7@2#4.1\">the output is one formula over the current \
    input</sce:evidence>\n  \
    <sce:rejected kind=\"interpolation\">the text gives a formula, not values at \
    breakpoints</sce:rejected>\n</sce:kind-basis>";

/// The catalog as `sce-codegen kinds` writes it.
#[derive(Debug, Serialize)]
pub struct KindCatalog {
    pub v: u32,
    pub generator: &'static str,
    pub declaration: Declaration,
    pub kinds: Vec<KindRecord>,
}

impl KindCatalog {
    /// Every kind, in [`ForgeKind::ALL_ATTR_NAMES`] order — or only `only`,
    /// written by the generator whose sources have the digest `generator`.
    pub fn new(generator: &'static str, only: Option<ForgeKind>) -> Self {
        let kinds = ForgeKind::ALL_ATTR_NAMES
            .iter()
            .filter_map(|name| ForgeKind::from_attr(name))
            .filter(|kind| only.is_none_or(|wanted| wanted == *kind))
            .map(KindRecord::of)
            .collect();
        KindCatalog {
            v: KIND_CATALOG_SCHEMA_VERSION,
            generator,
            declaration: Declaration {
                attribute: "kind",
                namespace: SCE_NAMESPACE,
                element: "scxml",
                default: ForgeKind::Statechart,
                basis: BasisDeclaration {
                    element: crate::forge::kind_basis::ELEMENT,
                    evidence: "one or more <sce:evidence>: what the specification states, as \
                               text; `provenance` is the optional compact anchor \
                               doc_id[@rev][#section[:position]]",
                    rejected: "any number of <sce:rejected kind=\"...\">: a kind considered \
                               and not chosen, and as text the behaviour that ruled it out; \
                               never the document's own kind",
                    example: BASIS_EXAMPLE,
                },
            },
            kinds,
        }
    }

    /// The single JSON line on stdout.
    pub fn to_line(&self) -> String {
        serde_json::to_string(self).expect("the catalog serialises; every field is owned or static")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn schema() -> serde_json::Value {
        serde_json::from_str(include_str!(
            "../../../schemas/sce-kind-catalog.v1.schema.json"
        ))
        .expect("kind catalog schema is JSON")
    }

    fn violations(instance: &serde_json::Value) -> Vec<String> {
        let schema = schema();
        let validator = jsonschema::JSONSchema::options()
            .with_draft(jsonschema::Draft::Draft7)
            .compile(&schema)
            .expect("kind catalog schema compiles");
        let outcome = validator.validate(instance);
        match outcome {
            Ok(()) => Vec::new(),
            Err(errors) => errors.map(|e| e.to_string()).collect(),
        }
    }

    #[test]
    fn schema_file_declares_status() {
        assert_eq!(
            schema()["x-sce-schema-status"].as_str(),
            Some(KIND_CATALOG_SCHEMA_STATUS),
            "schemas/sce-kind-catalog.v1.schema.json x-sce-schema-status disagrees with \
             KIND_CATALOG_SCHEMA_STATUS; SCE_WIRE_CONTRACTS.md requires one commit to move both",
        );
    }

    #[test]
    fn schema_version_matches_producer_constant() {
        assert_eq!(
            schema()["properties"]["v"]["const"].as_u64(),
            Some(u64::from(KIND_CATALOG_SCHEMA_VERSION)),
        );
    }

    /// The generator the catalogs of these tests are written by.
    const WRITER: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    /// The whole catalog, as produced, is what the schema describes, and it
    /// names the generator it was handed.
    #[test]
    fn the_catalog_validates_against_the_wire_schema() {
        let instance: serde_json::Value =
            serde_json::from_str(&KindCatalog::new(WRITER, None).to_line())
                .expect("the line is JSON");
        let found = violations(&instance);
        assert!(found.is_empty(), "{found:?}");
        assert_eq!(instance["generator"], WRITER);
    }

    /// The control is the valid catalog; the one change is a kind the
    /// product does not have.
    #[test]
    fn the_catalog_schema_rejects_a_kind_the_product_does_not_have() {
        let mut instance: serde_json::Value =
            serde_json::from_str(&KindCatalog::new(WRITER, None).to_line())
                .expect("the line is JSON");
        assert!(violations(&instance).is_empty(), "control must be valid");
        instance["kinds"][0]["name"] = serde_json::json!("state-machine");
        assert!(
            !violations(&instance).is_empty(),
            "an unknown kind must be refused"
        );
    }

    /// The schema's kind list is the parser's, in the parser's order.
    #[test]
    fn the_schema_names_every_kind_the_parser_accepts() {
        let schema = schema();
        let declared: Vec<&str> = schema["definitions"]["kindName"]["enum"]
            .as_array()
            .expect("kindName.enum is an array")
            .iter()
            .map(|v| v.as_str().expect("a kind name is a string"))
            .collect();
        assert_eq!(declared, ForgeKind::ALL_ATTR_NAMES);
    }

    /// Every kind once, in declaration order; a filter keeps exactly one.
    #[test]
    fn the_catalog_lists_every_kind_once() {
        let names: Vec<&str> = KindCatalog::new(WRITER, None)
            .kinds
            .iter()
            .map(|k| k.name.as_attr())
            .collect();
        assert_eq!(names, ForgeKind::ALL_ATTR_NAMES);
        let one = KindCatalog::new(WRITER, Some(ForgeKind::Lookup));
        assert_eq!(one.kinds.len(), 1);
        assert_eq!(one.kinds[0].name, ForgeKind::Lookup);
    }

    /// An entry an author can act on: evidence to look for, a neighbour
    /// named with the behaviour that separates them, and no entry that
    /// separates a kind from itself or names a neighbour twice.
    #[test]
    fn every_entry_gives_evidence_and_a_distinction() {
        for record in KindCatalog::new(WRITER, None).kinds {
            let name = record.name.as_attr();
            assert!(!record.summary.is_empty(), "{name}: summary");
            assert!(!record.choose_when.is_empty(), "{name}: choose_when");
            assert!(!record.distinct_from.is_empty(), "{name}: distinct_from");
            let mut seen = Vec::new();
            for d in record.distinct_from {
                assert_ne!(d.kind, record.name, "{name} distinguished from itself");
                assert!(!seen.contains(&d.kind), "{name} names {:?} twice", d.kind);
                assert!(!d.because.is_empty(), "{name}: empty distinction");
                seen.push(d.kind);
            }
        }
    }
}
