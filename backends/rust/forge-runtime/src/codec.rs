// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

//! Codec cursor + typed error contract for `sce:kind="codec"` decode bodies.
//!
//! RFC `docs/spec/synth/rfc-sce-protocol-synthesis.md` §synth-5-B
//! pins a per-language cursor + Result/Option shape on decode so a
//! truncated input never aborts — it returns `NeedMoreBytes` and the
//! caller resumes after additional bytes arrive (DMA boundary,
//! fragmented network read).
//!
//! The cursor ships `peek_slice`, `peek_array` and `peek_u8`
//! (non-advancing), `advance` (post-success), `remaining`, plus the
//! `read_vle_*` stream-style readers. Other stream-style readers (e.g. a
//! dedicated `read_u8`, `read_tag`, `skip_field`) are not provided until a
//! consumer needs them.
//!
//! A generated decode does not read through the cursor's fallible readers: it
//! reads one frame through a [`SceReader`] (`crate::reader`, docs/adr/0128),
//! whose every read is total and whose first refusal is the frame's verdict,
//! said once; [`SceCursor::read_frame`] starts one where the cursor stands and
//! moves the cursor past the frame it read whole. The fallible readers here are
//! for hand-written readers of a stream.
//!
//! Encode-side sink + `BufferOverflow` is the symmetric write half of
//! the cursor contract: `SceSink` is the object-safe trait that codec
//! `encode` bodies emit into; `VecSink` (heap-backed, infallible) and
//! `SliceSink` (caller-owned `&mut [u8]`, raises `BufferOverflow` at
//! the cap) are the two concrete impls shipped here. Caller owns the
//! destination storage, mirroring the borrow contract on the decode
//! cursor side.

/// Typed decode error. The enum is `#[non_exhaustive]` to keep
/// additive variants from breaking downstream `match` arms before
/// SCE 1.0.
///
/// The variant primitive has no typed `UnknownVariantTag` variant — RFC
/// §synth-5-B requires `<sce:default>` when arms don't exhaust the tag domain
/// (`codec/variant-arm-unreachable` fires at build time otherwise), so the
/// default arm catches every tag the document does not name and no refusal of
/// the variant covers. A tag the document names whose arm this build leaves
/// out is another fact, refused as [`CodecError::VariantArmNotBuilt`]
/// (docs/adr/0072); a tag a `<sce:refuse>` of the variant covers is refused as
/// [`CodecError::TagRefused`]; and a tag no arm of a variant on a peeked byte
/// with no default names is [`CodecError::TagUnmatched`], the end of a list
/// that ends there (docs/adr/0100 §2, §5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum CodecError {
    /// The cursor's remaining buffer is shorter than the codec's
    /// declared minimum frame. Caller should resume after appending
    /// more bytes.
    NeedMoreBytes,
    /// A `vle_u<N>` field's continuation chain implies a value wider
    /// than the declared type. Either the wire is corrupt or the
    /// author chose a too-narrow type. RFC §synth-5-B `codec/vle-width-overflow`.
    VleWidthOverflow,
    /// RFC §synth-5-B string primitive: a `sce:type="string"` length-prefixed
    /// field's payload bytes were not valid UTF-8. Forge-fail-fast
    /// contract — zenoh-pico itself aliases the bytes without
    /// validating, but SCE-side codecs reject malformed text early so
    /// downstream procedures never see a malformed `String` /
    /// `std::string`. Every runtime's decode answers this kind by its own
    /// name (docs/adr/0099, amendment of 2026-11-16).
    InvalidUtf8,
    /// Encode-side counterpart to `NeedMoreBytes`: the destination sink
    /// reported insufficient remaining capacity for the next write.
    /// Only the bounded `SliceSink` (caller-owned `&mut [u8]`) can
    /// raise this; the heap-backed `VecSink` grows on demand and is
    /// effectively infallible. Codec authors decide per call site
    /// whether the destination is bounded; a fixed-frame on-wire codec
    /// driving a DMA bounce buffer will run on `SliceSink` and surface
    /// overflow as a typed error rather than aborting.
    BufferOverflow,
    /// RFC §synth-5-B repeat / TLV chain primitive: the wire carried
    /// more elements than the codec's declared `sce:max-count` bound
    /// (the fixed-capacity `BoundedList<Body, MAX_COUNT, Inline>` backing the
    /// list field is full). The no-alloc list representation stores
    /// elements in bounded inline storage rather than a growable heap
    /// `Vec`, so an over-long wire run surfaces as this typed error
    /// instead of an allocation. Authors raise `sce:max-count` to admit
    /// longer runs (trading inline footprint for capacity). Decode-side
    /// symbol, answered by every runtime's decode, the ones whose list
    /// storage grows included: the bound is the field's type, not a
    /// capacity (docs/adr/0077 §2).
    TooManyElements,
    /// A value inside its field's bound and past what this form holds: the
    /// capacity the deployment gave an inline buffer or list
    /// (docs/adr/0077 §7). The frame is well formed and this node cannot
    /// store it, so a form that stores nothing, a view or a borrowed decode,
    /// still reads it.
    CapacityExceeded,
    /// An enum-typed field carried a value its declared set does not
    /// hold. `sce:strict-variants="true"` (the default) closes the set,
    /// so a carrier value outside it is not a value of that type and
    /// the frame does not decode. An open set (`sce:strict-variants=
    /// "false"`) carries every value of its carrier and never raises
    /// this. Every runtime's decode answers this kind by its own name
    /// (docs/adr/0099, amendment of 2026-11-16). A Rust decode answers it as
    /// well for a variant's tag outside arms that cover the tag's whole
    /// domain, which a tag read from its bits never is.
    UndeclaredEnumValue,
    /// A `sce:encoding="cbor"` codec (SCE_FORGE.md §4.6.1) read an item that
    /// is not well-formed CBOR (RFC 8949 Appendix F: reserved additional
    /// information, a break code where an item stands, a two-byte simple
    /// value below 32), or one of indefinite length, which the codec's
    /// profile of definite lengths does not hold (docs/adr/0101 §3.1).
    CborMalformed,
    /// A CBOR codec read an item of a major type, a simple value or a tag the
    /// type at that place does not take: a text where a number stands, a
    /// negative integer where an unsigned type stands, `null` where no list's
    /// optional element stands, a tagged item, a top-level key that is not an
    /// unsigned integer, a record's or a union's key that is not a text.
    CborWrongType,
    /// A CBOR map held one of its declared keys twice (RFC 8949 §5.6).
    CborDuplicateKey,
    /// A CBOR union's one key names none of its cases.
    CborUnknownVariant,
    /// A CBOR union's map held no entry, or more than one.
    CborUnionEntries,
    /// A CBOR codec's map lacked an entry of a bare type, one that is not
    /// `optional<T>`.
    CborRequiredKeyMissing,
    /// A CBOR codec's `bytes` entry declared `sce:length` held another
    /// number of bytes — on decode, or on encode.
    CborWrongLength,
    /// A CBOR codec skipped an unknown entry nested deeper than the bound
    /// (SCE_FORGE.md §4.6.1: 16) — the defence against a map built to
    /// exhaust the reader's stack.
    CborTooDeep,
    /// A CBOR codec read a value its entry's width cannot hold, or a
    /// `string` / `bytes` longer than its `sce:max-size`.
    CborOutOfRange,
    /// Encode-side: a field gated by a chain-membership `sce:present-if`
    /// (`<chain>.has(<value>)`) was given when the predicate says it does
    /// not belong on the wire, or left out when it does. The chain and the
    /// field are two descriptions of one wire, and they contradict each
    /// other; the encoder refuses before it writes the first byte, so the
    /// sink is untouched. Raised only by a codec some chain-membership
    /// predicate gates. The C11 backend never raises it: a C11 field carries
    /// no "given" marker, so there the predicate alone decides what is
    /// written.
    ///
    /// Decode-side, a Rust decode answers it on a branch its own gates leave
    /// no frame to take: a chain that does not make the arm the gates read
    /// off it name, an arm that does not hold the field its gates read. No
    /// frame reaches it, since the gates are read off the same frame; it
    /// stands where a panic stood, so the decode is total.
    PresentIfMismatch,
    /// A `sce:encoding="content-line"` codec (SCE_FORGE.md §4.6.4) read a
    /// line, a parameter or an `END:` the grammar does not admit.
    LineMalformed,
    /// A content-line component lacked a property or parameter of a bare type,
    /// one that is not `optional<T>`; on encode, a parameter was given without
    /// the property it belongs to.
    LineRequiredMissing,
    /// A content-line property that holds one value occurred twice, a
    /// parameter was given twice in one line, or a list passed its
    /// `sce:max-count`.
    LineTooMany,
    /// A content-line value passed its `sce:max-size`.
    LineTooLong,
    /// A content-line TEXT carried an escape other than `\\`, `\;`, `\,`,
    /// `\n` and `\N`.
    LineBadEscape,
    /// A content-line value its entry cannot hold: a control character,
    /// invalid UTF-8, an integer or `bool` out of its type, a parameter of more
    /// values than one, a `"` in a parameter value.
    LineBadValue,
    /// Encode-side (docs/adr/0058): a length or a count the encoding derives from
    /// what a source presents — the bytes a `sce:length-field` counts, the
    /// entries of a `<sce:repeat count=>` — does not fit the field that carries
    /// it, or would be negative once the field's `sce:length-arith` is applied.
    /// Refused before the first byte is written.
    LengthOutOfRange,
    /// Encode-side (docs/adr/0058): two fields of a source that the codec
    /// derives one number from disagree in size — a count shared by two lists
    /// (`links` and the gated `weights` of a link-state), a length shared by two
    /// fields. The wire has room for one number, so no frame says both.
    /// Refused before the first byte is written.
    InconsistentSource,
    /// Decode-side (docs/adr/0072): the frame's variant tag names an arm the
    /// document declares under a build feature that is off in this build
    /// (`<sce:arm feature="<name>">`). The arm's body codec is not compiled, so
    /// the frame is refused rather than read as another arm's body: the tag is
    /// one the document knows, not one for its catch-all `<sce:default>`.
    VariantArmNotBuilt,
    /// Decode-side (docs/adr/0130 §2): the chain hook a frame was read with
    /// refused an entry of a `<sce:tlv-chain>` ([`crate::records::EntryRefused`]).
    /// The frame is well formed and its consumer does not admit it: an
    /// extension the consumer does not know and its protocol marks mandatory.
    /// Only a read with a hook raises it, which a Rust view has and the
    /// document's grammar never decides, so it is no kind of the decode
    /// vocabulary every runtime declares (docs/adr/0099) and no reject vector
    /// names it. Why the hook refused is the hook's own to keep.
    ChainEntryRefused,
    /// Decode-side (docs/adr/0205, D2; docs/adr/0102, section 2.3): a decode
    /// handed the whole of its input left octets of it unread
    /// ([`crate::algorithm::decode_whole`]). The frame the decode read is well
    /// formed, and the byte string is not that frame alone. Only a read of a
    /// whole byte string raises it, never a generated decode, which reads a
    /// frame off the front of a cursor and leaves the rest to its caller: so it
    /// is no kind of the decode vocabulary every runtime declares
    /// (docs/adr/0099) and no reject vector names it.
    UnreadBytes,
    /// Decode-side (docs/adr/0100 §3): the frame holds, in a field or a flag
    /// the document fixes (`sce:fixed`, `fixed`), another value than the one
    /// the document states. The element holds that one value in every frame of
    /// the codec, which the encode writes whatever its source presents, so a
    /// frame that holds another is not a frame of the codec. A field of a
    /// variable-length integer is compared by its value, however many bytes
    /// spell it, and a field of an enum by its number, so a number no variant
    /// declares is refused as this and not as
    /// [`CodecError::UndeclaredEnumValue`].
    FixedValueMismatch,
    /// Decode- and encode-side (docs/adr/0100 §6): an integer field holds a
    /// value outside the range the document states for it (`sce:range`), each
    /// end of which is a value the field may hold. A decode refuses the frame
    /// where it reads the field, and an encode refuses the value before it
    /// writes a byte. An encode refuses with it, too, a number the bits of its
    /// field do not hold, the field having fewer of them than its type
    /// (docs/adr/0095, amendment of 2026-12-25), which no decode reads.
    ValueOutOfRange,
    /// Decode- and encode-side (docs/adr/0100 §6): a byte string the document
    /// states holds a byte that is not zero (`sce:nonzero`) holds none, an
    /// empty one among them ([`all_zero`]). A decode refuses the frame where
    /// it reads the field, and an encode refuses the value before it writes a
    /// byte.
    BytesAllZero,
    /// Encode-side (docs/adr/0102, amendment of 2026-12-22): a value of a held
    /// codec reads to the end of the frame (its last read is a tail, a list
    /// read until the frame ends, or a codec it holds that does) where another
    /// read follows it in the value: an entry of a list or a chain but its
    /// last, or a body or list a read follows. Its decode would read the
    /// octets after it as its own, so no frame says the value. Refused before
    /// the first byte is written.
    ReadToEndNotLast,
    /// Decode-side (docs/adr/0100 §2.2): the frame's variant tag is one no arm
    /// names and a `<sce:refuse>` of the variant in force in this build covers.
    /// The tag is one the protocol reserves or forbids, so the frame is refused
    /// and not read as the default arm's. Which refusal it was, its ordinal,
    /// is kept where the frame was read from ([`SceCursor::refused_rule`]), as
    /// the entry a chain refused is beside [`CodecError::ChainEntryRefused`]:
    /// no refusal holds a field, so one is a byte and its absence no more, and
    /// a read answers it beside its value in a register (docs/adr/0138,
    /// amendment of 2026-12-25).
    TagRefused,
    /// Decode-side (docs/adr/0100 §5.2): the tag of a variant on a peeked byte
    /// with no `<sce:default>` is one no arm names and no refusal covers. The
    /// decode has consumed nothing. A list that ends before such a byte
    /// (`<sce:repeat until="unmatched">`) reads it as its end; a direct call
    /// of the codec's decode answers it.
    TagUnmatched,
}

/// Project an owned list into the bounded inline list
/// (`BoundedList<U, N, Inline>`) the borrowed codec view spells, applying `f` to
/// each element by reference.
///
/// The owned mirror of a bounded list (`<sce:repeat>` / `<sce:tlv-chain>`)
/// holds its elements in whatever container its storage profile chose, and a
/// growable profile can hold more than `N` of them; the owned→borrowed
/// projection (`{Codec}Owned::try_as_borrowed`) therefore raises
/// [`CodecError::TooManyElements`] past the bound — the same bound and error
/// the decode path enforces, keeping the system invariant `<= N` end-to-end
/// (encode must never emit wire its own decoder would reject). On a
/// fixed-capacity profile the source is already within `N`, so the check
/// costs a comparison and cannot fire.
///
/// SSOT for the owned→borrowed bounded-list step: every generated
/// `try_as_borrowed` calls this rather than open-coding the capacity loop,
/// so the bound semantics live in exactly one place. Taking the list itself
/// (rather than a slice) keeps reading the profile's container here too, so
/// the call site never names the container's read surface. `f` is fallible
/// so a nested fallible element projection (`_e.try_as_borrowed()`) threads
/// its own error through; an infallible element projection passes
/// `|_e| Ok(...)`.
///
/// The inverse direction (borrowed→owned) is
/// [`crate::storage::try_project_list`], whose destination container is the
/// profile's rather than always inline.
pub fn try_project_bounded<'s, L, T, U, const N: usize>(
    src: &'s L,
    f: impl FnMut(&'s T) -> Result<U, CodecError>,
) -> Result<sce_portable_bytes::BoundedList<U, N, sce_portable_bytes::Inline>, CodecError>
where
    L: crate::storage::SceList<T>,
    T: 's,
{
    let mut out = sce_portable_bytes::BoundedList::new();
    try_project_bounded_into(&mut out, src, f)?;
    Ok(out)
}

/// [`try_project_bounded`] into a list the caller already holds, replacing
/// its contents.
///
/// An inline list moves by copying its whole declared capacity, so the
/// value-returning projector hands the list back through every layer between
/// the projection and the encode — the `Result`, the optional wrapper, the
/// borrowed struct, the variant — copying the declared maximum at each,
/// however few entries the list holds. Filling the destination in place is
/// what `try_as_borrowed_into` is built on, and the value-returning form is
/// this one over a fresh list, so the bound semantics stay in one place.
///
/// On `Err` the destination holds the entries projected so far.
pub fn try_project_bounded_into<'s, L, T, O, U>(
    out: &mut O,
    src: &'s L,
    mut f: impl FnMut(&'s T) -> Result<U, CodecError>,
) -> Result<(), CodecError>
where
    L: crate::storage::SceList<T>,
    O: crate::storage::SceList<U>,
    T: 's,
{
    // `&'s T` (not a fresh higher-ranked `&T`) ties each element's borrow
    // to the list's lifetime, so a projected `U` that re-borrows the
    // element (`_e.as_borrowed() -> Body<'s>`) is nameable — the HRTB form
    // cannot express "return type borrows the closure argument".
    out.clear();
    for item in src.as_slice() {
        out.try_push(f(item)?)?;
    }
    Ok(())
}

/// The entries of an owned list, refused past the bound the borrowed view
/// declares for it.
///
/// An owned codec encodes straight from its own fields, without projecting
/// into the borrowed view first. That projection (`try_project_bounded_into`)
/// is where a list longer than the borrowed inline list of `N` can hold was
/// refused with [`CodecError::TooManyElements`], and a growable profile can
/// hold more than `N` (an inline one is sized to its own advisory capacity,
/// which may exceed it). Encoding from the owned fields has to raise the
/// same error, or a value the borrowed view could not carry would be written
/// as a frame its own decoder would reject; this is that check, in one place
/// for every generated owned `encode`.
pub fn bounded_entries<L, T, const N: usize>(list: &L) -> Result<&[T], CodecError>
where
    L: crate::storage::SceList<T>,
{
    let entries = list.as_slice();
    if entries.len() > N {
        return Err(CodecError::TooManyElements);
    }
    Ok(entries)
}

// ── Owned storage profiles ───────────────────────────────────────
//
// A codec's borrowed view decodes `bytes` / `string` / list fields as
// zero-copy `&'a [u8]` / `&'a str` / an inline list of `N`; its lifetime-free
// owned mirror needs containers that hold those by value. *Which* containers
// is a policy the owner picks per value rather than a property of the build,
// so the mirror is `{Codec}Owned<S>` over a storage profile, which answers
// [`crate::storage::HoldsList`] and its kin field by field — see that module
// for why the profile is a type parameter and not a
// second generated type. Re-exported here so generated codec output spells
// one module path for the cursor, the sink and the storage policy alike.
pub use crate::storage::*;
// The list of a generated view, and an input a view hands the read it shares
// with others of its set (docs/adr/0225, D4), spelled from the same path as the
// rest.
pub use crate::view::{HandedInput, ListIter, ListView, ListWalk, ListWalkWith, NonEmptyListView};
// The reader a generated decode reads one frame through (docs/adr/0128), spelled
// from the same path as the cursor it starts from.
pub use crate::reader::SceReader;
use crate::records::HeldRefusal;
pub use crate::records::{
    chain_site_text, show_entry, AdmissionSet, BodyHook, ChainHook, ChainSite, ChainSiteNames,
    EntryRefused, Record, RecordRead, RecordReadWith, Records, Refusal, RefusedEntry, ReservedRule,
    SetBody,
};
// The one read of a chain into its list and the one scan of a chain a view
// keeps as its bytes, which every generated chain calls (docs/adr/0136), the
// scan by its rule as data where the rule is (docs/adr/0173), which a hook
// walks each chain by (`ChainHook::walk`, docs/adr/0225, D7), and the one
// read of a known identity's body, whose view the hook is shown
// (`ChainBodies`, `ChainBodiesShown`, `BodyHook`, docs/adr/0225, D7,
// amendments of 2026-12-20 and fifth amendment), by the numbers of a table of
// the bodies of a set, each admission holding where its own start; the view
// shown to a hook only where the hook looks at it (`show_body`), and kept
// where the chain's view keeps it, in the places the keep of its site hands
// the walk (`KeptBodies`, `KeptPlace`, `judge_body_in_place` and
// `judge_kept_body`, docs/adr/0180, D6, amendment of 2026-12-25; docs/adr/0225,
// D7, eleventh amendment), of the one type the set's bodies state (`KeepsOf`,
// `KeptPlaceOf`). The rule of
// a chain's site names its scan, what it admits and the runs of places its
// view keeps and notes the entries by in the tables of its set's chains
// (`ChainTables`, `places_of`, `NO_PLACES`, docs/adr/0225, D7, fifth
// amendment).
pub use crate::chain::{
    body_step, codec_number, codecs_numbered_from, judge_body_in_place, judge_entry_body,
    judge_kept_body, judge_known_body, places_of, read_chain_into, read_entry_body,
    read_known_body, show_body, walk_chain, walk_chain_with, Admission, Admits, AdmitsEvery,
    AdmitsReading, ByDocument, BySet, ChainAdmit, ChainBodies, ChainBodiesShown, ChainEnd,
    ChainEnds, ChainRule, ChainRules, ChainScanRule, ChainScanTable, ChainSiteRule, ChainTables,
    EntryAdmitted, EntryCarriers, HeldFirst, HoldsFirst, JudgedBy, KeepsBodies, KeepsOf, Kept,
    KeptBodies, KeptEntry, KeptPlace, KeptPlaceOf, KeptPlaces, KnownBody, NoFirst, Rank,
    RefusedFor, Repeat, SiteAdmitted, SoleLast, KNOWN_IDENTITIES, NO_BODIES, NO_PLACE, NO_PLACES,
};
// The vocabulary of a codec table's rows and of a chain's rule as data
// (docs/adr/0180, D4).
pub use crate::table::{Bits, Carry, ChainTable, Gate, Source, Span, ROW_INPUTS};
// The places a codec's table writes whose layout the runtime states, which a
// codec's public types hold (docs/adr/0180, D2): a field that may be absent
// and the runs a frame or a sender lends, a text among them as the pieces a
// sender gathers it from, and the walk a sender lends a run's slices by
// (docs/adr/0204); and the one check that the bytes a decode took are a text
// (docs/adr/0128, amendment of 2026-12-26).
pub use crate::table::{
    text_of, FrameBytes, FrameRun, FrameSlice, FrameText, FrameTextRun, Maybe, OnBytes, RunWalk,
};
// A write whose most bytes the build proves an array holds, and that array
// (docs/adr/0065 §4, amendment of 2026-11-24), spelled from the same path.
pub use crate::array_sink::{ArraySink, BoundedWrite, QuicVarint, Vle};
// A list of at most its bound (docs/adr/0065 §6 R2), and bytes and text of at
// most theirs (docs/adr/0077 §3), a byte string as the run of slices a source
// presents it as (docs/adr/0171, decision 7) and a text as that run of UTF-8
// bytes (docs/adr/0180, amendment of 2026-12-17), and two lists of one count
// (docs/adr/0065 §6 R5), and the entries of a chain placed by identity
// (docs/adr/0199, D7) as its parts or any source present them (docs/adr/0232),
// spelled from the same path.
pub use crate::bounded::{
    all_zero, placed_entries, placed_walk, try_collect_aligned, try_collect_bounded, Aligned,
    Bounded, BoundedIter, ByteRun, Bytes, Counted, CountedEntries, EmptyRun, Entries, Fewest,
    FromEntries, LentRun, PlacedEntries, PlacedWalk, RunBytes, Text, TextRun, Unfilled,
};
pub use crate::membership::{
    place_first, place_noted, Chain, ChainNotes, Key, Kinds, NoteKinds, NotedKey, NotedKinds,
    OfKind, Placed, SkipAt, Slot, Slots, Without,
};
// The doors a generated decode reads a chain into its arm through, a decode's
// alone (docs/adr/0065 §6 R6, amendment of 2026-11-05).
#[doc(hidden)]
pub use crate::membership::{decode_chain_in, decode_placed_in};
// A list whose entries say their inputs by a law (docs/adr/0065 §6 R8).
pub use crate::law::{
    try_collect_lawful, AfterKey, Follows, Judge, Judging, Law, LawOver, Lawful, LawfulWalk, Says,
    Uniform,
};
// A decoded list held in a value of its own projected where it stands: a
// chain, a chain with a named entry, and a list a gate decides.
pub use crate::project::{
    try_collect_held, try_collect_optional, HoldsDecoded, MayHold, ProjectsInPlace,
};

/// `result` with a refusal for a container past its capacity set aside in
/// `over` and answered as `Ok`, every other refusal as it is: what a storing
/// decode reads each value through, so that it reads the rest of the frame and
/// says `CapacityExceeded` only for one that parsed (docs/adr/0077 §7). A body
/// a decode reads through it reads its own frame whole before it says so, so
/// the decode goes on from where that frame ends. The C11 backend reads each
/// value through the same rule (`sce_forge_codec_note_capacity`,
/// `backends/c/forge-runtime/include/sce/c/forge/codec.h`).
pub fn note_capacity(result: Result<(), CodecError>, over: &mut bool) -> Result<(), CodecError> {
    match result {
        Err(CodecError::CapacityExceeded) => {
            *over = true;
            Ok(())
        }
        other => other,
    }
}

/// The kinds of entry the gates on a list ask for (docs/adr/0065 §6 R6), as
/// [`push_keeping`] and the read of a chain ask them of each entry: a type for
/// each chain whose gates ask, generated beside it, so each test is a call by
/// name and none is through a pointer (docs/adr/0136).
pub trait EntryKinds<E> {
    /// How many kinds the gates ask for.
    const COUNT: usize;

    /// Whether `entry` is of the kind at `kind`, which is below
    /// [`Self::COUNT`].
    fn is(entry: &E, kind: usize) -> bool;
}

/// The kinds of a list no gate asks a kind of: none, so a full list holds what
/// it holds and reads on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoKinds {}

impl<E> EntryKinds<E> for NoKinds {
    const COUNT: usize = 0;

    fn is(_entry: &E, _kind: usize) -> bool {
        false
    }
}

/// Hold the decoded `entry` in `list`, or, past the list's capacity, note it in
/// `full` and read on (docs/adr/0077 §7): the entry is read and not held, as the
/// C11 backend reads an entry past its array.
///
/// `Asked` are the kinds of entry the gates on the list ask for
/// (docs/adr/0065 §6 R6), [`NoKinds`] where none does. An entry past the
/// capacity of a kind the list holds none of is held in place of the last entry
/// each of whose kinds another entry also holds, so a full list still holds an
/// entry of every kind it read while it has room for one of each. The arm the
/// gates name is then one whose chain the value can hold.
pub fn push_keeping<L, Asked>(list: &mut L, entry: L::Entry, full: &mut bool)
where
    L: HeldList,
    Asked: EntryKinds<L::Entry>,
{
    if !SceList::is_full(list) {
        if SceList::try_push(list, entry).is_err() {
            *full = true;
        }
        return;
    }
    *full = true;
    // Where no gate asks a kind there is nothing to keep, and no call: the
    // entry is dropped here.
    if Asked::COUNT > 0 {
        keep_past_capacity::<L, Asked>(list, entry);
    }
}

/// The rule of [`push_keeping`] past a full list's capacity, where the gates ask
/// a kind: `entry` is held in place of an entry that can make room, or dropped.
///
/// Out of line, so that the push of each entry holds one call of it and not its
/// search (docs/adr/0141); typed, since its tests of a kind are calls by name
/// (docs/adr/0136).
#[inline(never)]
fn keep_past_capacity<L, Asked>(list: &mut L, entry: L::Entry)
where
    L: HeldList,
    Asked: EntryKinds<L::Entry>,
{
    let held = SceList::as_slice(list);
    let new_kind = (0..Asked::COUNT)
        .any(|kind| Asked::is(&entry, kind) && !held.iter().any(|h| Asked::is(h, kind)));
    if !new_kind {
        return;
    }
    // An entry whose every kind some other entry also holds can make room.
    let spare = (0..held.len()).rev().find(|&at| {
        (0..Asked::COUNT).all(|kind| {
            !Asked::is(&held[at], kind)
                || held
                    .iter()
                    .enumerate()
                    .any(|(other, h)| other != at && Asked::is(h, kind))
        })
    });
    if let Some(at) = spare {
        SceList::remove_at(list, at);
        if SceList::try_push(list, entry).is_err() {
            crate::stop::broken("a list holds an entry where it gave one up");
        }
    }
}

impl From<sce_portable_bytes::CapacityExceeded> for CodecError {
    /// A fixed-capacity `from_slice` past what it holds says nothing about the
    /// frame, which its bound judged (docs/adr/0077 §7).
    fn from(_: sce_portable_bytes::CapacityExceeded) -> Self {
        CodecError::CapacityExceeded
    }
}

impl From<core::convert::Infallible> for CodecError {
    /// A sink that cannot refuse (docs/adr/0065 §4) has no error to become this
    /// one; the conversion lets `?` cross from such a sink into a `may-fail`
    /// codec's encode.
    fn from(never: core::convert::Infallible) -> Self {
        match never {}
    }
}

// A `usize` is at most 64 bits on every target Rust supports, so a length or a
// count widens into a `u64` field without a check (docs/adr/0065 §5).
const _: () = assert!(usize::BITS <= u64::BITS);

/// `n` as a `u64`: the widening of a length or a count into a 64-bit field,
/// which cannot fail, written as one that cannot (docs/adr/0065 §5).
#[inline(always)]
pub const fn widen_usize(n: usize) -> u64 {
    n as u64
}

/// The bytes of a ZInt that carry a continuation flag: a chain of this many
/// flagged bytes ends with a ninth that holds a full 8 data bits, so no ZInt
/// is longer than nine bytes, whatever the width of the field that reads it
/// (Appendix B of the protocol-synthesis RFC).
const ZINT_FLAGGED_BYTES: usize = 8;

/// The longest ZInt: the flagged bytes and the ninth that ends a chain of
/// all of them. The room [`encode_zint`] writes into.
pub const ZINT_MAX_BYTES: usize = ZINT_FLAGGED_BYTES + 1;

/// Whether the build asks for the smaller form of a runtime body that has a
/// smaller and a faster one: the `optimize-for-size` feature, as the standard
/// library's `optimize_for_size` selects its smaller forms. Each such body
/// tests this constant, so both forms are compiled and checked in every build
/// and the optimizer keeps the one asked for (docs/adr/0138, amendment of
/// 2026-12-13).
pub(crate) const FOR_SIZE: bool = cfg!(feature = "optimize-for-size");

/// The ZInt at the start of `bytes` and the count of bytes it takes, or
/// `None` when `bytes` ends inside its chain: one loop, which tests each byte
/// once against the end, so the chain may end with the input, and takes the
/// ninth byte whole. The one decode of the size form ([`FOR_SIZE`]), held in
/// [`read_zint`] (docs/adr/0138, amendment of 2026-12-13).
#[inline(always)]
fn decode_zint(bytes: &[u8]) -> Option<(u64, usize)> {
    let mut value: u64 = 0;
    for (group, &b) in bytes.iter().take(ZINT_FLAGGED_BYTES).enumerate() {
        value |= u64::from(b & 0x7F) << (7 * group);
        if (b & 0x80) == 0 {
            return Some((value, group + 1));
        }
    }
    let &last = bytes.get(ZINT_FLAGGED_BYTES)?;
    Some((
        value | (u64::from(last) << (7 * ZINT_FLAGGED_BYTES)),
        ZINT_MAX_BYTES,
    ))
}

/// The ZInt at the start of nine bytes, which hold it whole, and its length:
/// each byte's test is a branch out with the value so far, and every index is
/// a constant below the array's length, so there is no loop, no bounds check
/// and no panic path. The same answer as [`decode_zint`] over the same bytes;
/// the body of [`decode_zint_unrolled`].
#[inline(always)]
fn decode_zint_whole(b: &[u8; ZINT_MAX_BYTES]) -> (u64, usize) {
    let mut v = u64::from(b[0] & 0x7F);
    if b[0] & 0x80 == 0 {
        return (v, 1);
    }
    v |= u64::from(b[1] & 0x7F) << 7;
    if b[1] & 0x80 == 0 {
        return (v, 2);
    }
    v |= u64::from(b[2] & 0x7F) << 14;
    if b[2] & 0x80 == 0 {
        return (v, 3);
    }
    v |= u64::from(b[3] & 0x7F) << 21;
    if b[3] & 0x80 == 0 {
        return (v, 4);
    }
    v |= u64::from(b[4] & 0x7F) << 28;
    if b[4] & 0x80 == 0 {
        return (v, 5);
    }
    v |= u64::from(b[5] & 0x7F) << 35;
    if b[5] & 0x80 == 0 {
        return (v, 6);
    }
    v |= u64::from(b[6] & 0x7F) << 42;
    if b[6] & 0x80 == 0 {
        return (v, 7);
    }
    v |= u64::from(b[7] & 0x7F) << 49;
    if b[7] & 0x80 == 0 {
        return (v, 8);
    }
    (v | (u64::from(b[8]) << 56), ZINT_MAX_BYTES)
}

/// The ZInt at the start of `bytes` and the count of bytes it takes, or
/// `None` when `bytes` ends inside its chain: the one decode of the fast form,
/// [`decode_zint_whole`] with no loop and no test of the input's end
/// (docs/adr/0138, third amendment: the consumer's sequence number, a ZInt of
/// four or five bytes in every frame, cost 65 instructions through the loop).
///
/// Where nine bytes remain, the longest a ZInt is, it reads them in place, as a
/// varint is read where the buffer is known to hold it. A shorter tail, the end
/// of a frame, is copied into nine zero bytes first: a zero byte ends a chain,
/// so a chain the tail ends inside is read one byte past the tail, and a
/// length past the tail is the input ending inside the chain. One copy of the
/// decode serves both, so the fast form holds one decode as the small one does
/// (docs/adr/0138, amendment of 2026-12-13).
#[inline(always)]
fn decode_zint_unrolled(bytes: &[u8]) -> Option<(u64, usize)> {
    let mut padded = [0u8; ZINT_MAX_BYTES];
    let whole = match bytes.first_chunk::<ZINT_MAX_BYTES>() {
        Some(whole) => whole,
        None => {
            for (slot, &b) in padded.iter_mut().zip(bytes) {
                *slot = b;
            }
            &padded
        }
    };
    let (value, len) = decode_zint_whole(whole);
    if len <= bytes.len() {
        Some((value, len))
    } else {
        None
    }
}

/// The ZInt at `pos` of `buf` held to `max_bits`, and where the read ends: past
/// the ZInt when it is whole (a value past `2^max_bits - 1` refused with
/// `VleWidthOverflow` there), and at the end of `buf` with `NeedMoreBytes`
/// when `buf` ends inside its chain.
///
/// The ZInt is decoded first, at sixty-four bits whatever the width, by the one
/// decode of the build's form: the loop [`decode_zint`] where the build asks
/// for size ([`FOR_SIZE`]), [`decode_zint_unrolled`] otherwise. The width is
/// held after the decode, against `max_bits`.
///
/// The one decode of every ZInt, of every length and width, for the cursor's
/// and the frame reader's reads alike (docs/adr/0130), written once and held
/// inside `SceCursor::read_vle_long`, the one function of the program that runs it, so
/// its answer is not handed back through memory (docs/adr/0138, fourth and
/// fifth amendments). No field holds a read of its own.
#[inline(always)]
pub(crate) fn read_zint(buf: &[u8], pos: usize, max_bits: u32) -> (Result<u64, CodecError>, usize) {
    let tail = buf.get(pos..).unwrap_or_default();
    let decoded = if FOR_SIZE {
        decode_zint(tail)
    } else {
        decode_zint_unrolled(tail)
    };
    match decoded {
        Some((value, len)) if max_bits < u64::BITS && value >> max_bits != 0 => {
            (Err(CodecError::VleWidthOverflow), pos + len)
        }
        Some((value, len)) => (Ok(value), pos + len),
        None => (Err(CodecError::NeedMoreBytes), buf.len()),
    }
}

/// The ZInt at the start of `*rest` when it is one or two bytes, consumed, or
/// `None` with `*rest` unmoved: what nearly every field holds (an id, a
/// length, a count), answered by two branches before any call of the decode
/// (docs/adr/0138, amendments of 2026-11-26). Two bytes hold fourteen bits,
/// below the limit of every width a field is read at (`vle_u16` the
/// narrowest), so neither branch tests the width.
///
/// Written once, held in the places that answer a short ZInt before the
/// decode: the cursor's ZInt read and the frame reader's, each one function out
/// of line, in the fast form only ([`FOR_SIZE`]: in the small one the decode
/// answers it), and the reads held in place where they are named, in both: those
/// of a body on the build's hot path and the cursor's
/// [`SceCursor::read_vle_u64_inline`] (docs/adr/0138, amendment of 2026-12-26;
/// docs/adr/0140).
#[inline(always)]
pub(crate) fn read_zint_short(rest: &mut &[u8]) -> Option<u64> {
    let (&first, after_first) = rest.split_first()?;
    if first & 0x80 == 0 {
        *rest = after_first;
        return Some(u64::from(first));
    }
    let (&second, after_second) = after_first.split_first()?;
    if second & 0x80 == 0 {
        *rest = after_second;
        return Some(u64::from(first & 0x7F) | (u64::from(second) << 7));
    }
    None
}

/// The cursor's ZInt read's answer as a `Result`: its value, or its refusal
/// (see `SceCursor::read_vle_inner`). Held where it is called, so the pair
/// stays in the registers it came back in.
#[inline(always)]
pub(crate) fn vle_answer((value, refused): (u64, Option<CodecError>)) -> Result<u64, CodecError> {
    match refused {
        None => Ok(value),
        Some(refused) => Err(refused),
    }
}

/// The most a QUIC variable-length integer holds: sixty-two bits, the two
/// highest bits of its first byte being the length of its encoding (RFC 9000
/// §16). A value of a 64-bit field past it has no encoding, and an encode
/// refuses it (docs/adr/0198).
pub const QUIC_VARINT_MAX: u64 = (1 << 62) - 1;

/// The longest QUIC variable-length integer: eight bytes, the fourth of the
/// four lengths its two-bit prefix names.
pub(crate) const QUIC_VARINT_MAX_BYTES: usize = 8;

/// The QUIC variable-length integer at the start of `bytes` and the count of
/// bytes it takes, or `None` when `bytes` ends inside it (RFC 9000 §16): the
/// two highest bits of the first byte name its length, one, two, four or eight
/// bytes, and the rest of those bytes are the value, most significant first.
///
/// Every length is read, a longer one than the value needs included: RFC 9000
/// asks for the shortest encoding only of a frame type, which the document
/// that reads one states, not the integer (docs/adr/0198).
#[inline(always)]
fn decode_quic_varint(bytes: &[u8]) -> Option<(u64, usize)> {
    let &first = bytes.first()?;
    let len = 1usize << (first >> 6);
    let encoding = bytes.get(..len)?;
    let mut value = u64::from(first & 0x3F);
    for &b in encoding.iter().skip(1) {
        value = (value << 8) | u64::from(b);
    }
    Some((value, len))
}

/// Read-only cursor over a borrowed input slice. Decode bodies use
/// `peek_array` to bounds-check + read fixed-offset bytes positionally
/// (`peek_slice` where the count is known only at run time), then `advance`
/// after the construction succeeds.
///
/// A cursor carries the admission of the read made from it (docs/adr/0229, D2):
/// the set of rules a participant's read judges the entries of a chain that
/// states which entries it admits by, [`AdmissionSet::DOCUMENT`] unless its
/// reader names another ([`Self::admitting`]), or none, a read for an observer
/// of the traffic, which judges nothing ([`Self::observing`]). Every read of a
/// frame from the cursor, and of each part of it, is made by that admission,
/// and the entry it refused is answered here ([`Self::refused`]).
#[derive(Debug, Clone, Copy)]
pub struct SceCursor<'a> {
    /// The whole input: what a position is counted from.
    pub(crate) buf: &'a [u8],
    /// The bytes of `buf` not yet read, always a suffix of it. A read tests
    /// this slice's length alone and moves its start, so a read of a fixed
    /// count of bytes is one comparison and its refusal one branch
    /// (docs/adr/0143).
    pub(crate) rest: &'a [u8],
    /// The set a participant's read judges by, `None` for an observer's.
    pub(crate) set: Option<&'static AdmissionSet>,
    /// What refused the frame, where its verdict does not say it: the entry the
    /// admission refused, with the chain it is of, or the rule that refused a
    /// tag; of the last frame read from this cursor, or of the frame a reader
    /// reads.
    pub(crate) refused: Option<HeldRefusal>,
}

impl<'a> SceCursor<'a> {
    /// Wrap `buf` with cursor position 0, for a participant's read by the
    /// rules every document states where its reader names no set
    /// ([`AdmissionSet::DOCUMENT`]).
    pub const fn new(buf: &'a [u8]) -> Self {
        Self {
            buf,
            rest: buf,
            set: Some(&AdmissionSet::DOCUMENT),
            refused: None,
        }
    }

    /// This cursor, the entries of every chain a read from it reaches judged
    /// by `set` where the chain states which entries it admits (docs/adr/0199,
    /// D1; docs/adr/0229, D2).
    #[must_use]
    pub const fn admitting(self, set: &'static AdmissionSet) -> Self {
        Self {
            set: Some(set),
            ..self
        }
    }

    /// This cursor, for a read that judges nothing: an observer of the traffic
    /// reads every entry as its peer sent it, and a hook is shown every one
    /// (docs/adr/0229, D2).
    #[must_use]
    pub const fn observing(self) -> Self {
        Self { set: None, ..self }
    }

    /// The set a read from this cursor judges the entries of a chain by,
    /// `None` for an observer's read, which judges none.
    pub const fn admission(&self) -> Option<&'static AdmissionSet> {
        self.set
    }

    /// The entry the admission of the last frame read from this cursor refused,
    /// with the chain it is of (docs/adr/0199, D5): the frame's refusal is then
    /// `CodecError::ChainEntryRefused`. `None` where no frame was read, where
    /// the last one was not refused, and where something else refused it.
    pub const fn refused(&self) -> Option<(ChainSite, RefusedEntry)> {
        match &self.refused {
            Some(held) => held.entry(),
            None => None,
        }
    }

    /// The rule that refused a tag of the last frame read from this cursor
    /// (docs/adr/0100, §2.2): the ordinal of the first `<sce:refuse>` in force
    /// that covers the tag, among those of its variant in document order, from
    /// 0, whose mask and value the codec's `REFUSALS` table states. The frame's
    /// refusal is then `CodecError::TagRefused`; or it is the entry
    /// [`Self::refused`] answers, whose body's codec refused the tag
    /// (`Refusal::MalformedBody` of the same). `None` where something else
    /// refused the frame, and where nothing did.
    pub const fn refused_rule(&self) -> Option<u8> {
        match &self.refused {
            Some(held) => held.rule(),
            None => None,
        }
    }

    /// The refusal of the tag of the frame at this cursor by the rule of the
    /// ordinal `rule`, which [`Self::refused_rule`] answers from here on: what
    /// a dispatch on the tag (docs/adr/0202), which reads no frame of its own,
    /// answers for one a rule covers.
    #[cold]
    #[must_use]
    pub fn refuse_tag(&mut self, rule: u8) -> CodecError {
        self.refused = Some(HeldRefusal::Rule(rule));
        CodecError::TagRefused
    }

    /// Bytes remaining from current position to end of input.
    pub const fn remaining(&self) -> usize {
        self.rest.len()
    }

    /// How many bytes of its input the cursor has read: the whole input less
    /// what is left of it.
    pub(crate) const fn position(&self) -> usize {
        self.buf.len() - self.rest.len()
    }

    /// Borrow the next `n` bytes without advancing. Returns
    /// `NeedMoreBytes` when the cursor's tail is shorter than `n`.
    ///
    /// Read through `get`, as [`Self::peek_array`] is: the tail and then its
    /// first `n` bytes, two comparisons, and the one answer to a short tail is
    /// this refusal. A range index would keep a bounds check whose panic
    /// formats the range, a path no cursor takes, since `pos` never passes
    /// the end of the input.
    pub fn peek_slice(&self, n: usize) -> Result<&'a [u8], CodecError> {
        self.rest.get(..n).ok_or(CodecError::NeedMoreBytes)
    }

    /// The next `N` bytes as an array, without advancing. Returns
    /// `NeedMoreBytes` when the cursor's tail is shorter than `N`, as
    /// [`Self::peek_slice`] does.
    ///
    /// The count is in the type, so a read `raw[k]` of a constant `k` below
    /// `N` is in bounds where it is compiled: it has no bounds check and no
    /// panic path, and the one test of the length is this one, which refuses.
    /// A read of a slice whose length the compiler does not know keeps a
    /// bounds check, and with it a panic site naming the file of each read,
    /// so two decodes of the same body in two generated files differ by that
    /// site and are not merged into one function.
    #[inline]
    pub fn peek_array<const N: usize>(&self) -> Result<&'a [u8; N], CodecError> {
        self.rest
            .first_chunk::<N>()
            .ok_or(CodecError::NeedMoreBytes)
    }

    /// The next byte, without advancing. Returns `NeedMoreBytes` at the end
    /// of the input. The byte a variant dispatches on before its arm reads it
    /// as its own header, read with no index and so with no panic path.
    #[inline]
    pub fn peek_u8(&self) -> Result<u8, CodecError> {
        self.rest.first().copied().ok_or(CodecError::NeedMoreBytes)
    }

    /// Advance the cursor by `n` bytes. Decode bodies call this after
    /// the per-field expressions on the peeked slice have succeeded.
    /// Returns `NeedMoreBytes` if `n` would overrun the buffer (caller
    /// programming error in normal use; surfaced as the typed wire
    /// error to keep the contract symmetric).
    pub fn advance(&mut self, n: usize) -> Result<(), CodecError> {
        match self.rest.get(n..) {
            Some(after) => {
                self.rest = after;
                Ok(())
            }
            None => Err(CodecError::NeedMoreBytes),
        }
    }

    /// Read a `vle_u<N>` field of `max_bits` width: one ZInt (RFC §synth-5-B
    /// Appendix B), whatever the width, and then the value held to the width.
    /// The wire of every width is the same ZInt64, and the type bounds the
    /// value and not the encoding: a narrow field accepts every encoding of a
    /// value it holds, the padded ones included, as upstream Zenoh does, and
    /// refuses a value past `2^max_bits - 1` with `VleWidthOverflow` (the wire
    /// is corrupt or a too-narrow `vle_u<N>` was used), never a longer
    /// encoding. On `VleWidthOverflow` the ZInt was whole and the cursor is past
    /// it; on `NeedMoreBytes` the cursor is at the end of the input, every byte
    /// left having been a flagged byte of the chain. A caller that resumes once
    /// more bytes have arrived reads again from a copy of the cursor taken
    /// before this read (`SceCursor` is `Copy`).
    ///
    /// One call at every field, whatever the ZInt's length, so no field holds a
    /// part of it: a caller that wants the short answer held where it reads
    /// names [`Self::read_vle_u64_inline`]. In the fast form it is a call of [`Self::read_vle_shared`], and where the
    /// build asks for size ([`FOR_SIZE`]) of [`Self::read_vle_long`], whose
    /// decode answers every length (docs/adr/0138, amendments of 2026-12-13
    /// and 2026-12-26).
    ///
    /// The answer is the value and the refusal as a pair, which the calling
    /// convention hands back in two registers; a `Result<u64, CodecError>` is
    /// handed back through memory, a store of each part in the read and a load
    /// of each in its caller (docs/adr/0138, sixth amendment). [`vle_answer`]
    /// makes the pair a `Result` where it is called.
    #[inline(always)]
    pub(crate) fn read_vle_inner(&mut self, max_bits: u32) -> (u64, Option<CodecError>) {
        if FOR_SIZE {
            self.read_vle_long(max_bits)
        } else {
            self.read_vle_shared(max_bits)
        }
    }

    /// The fast form's read of a ZInt, out of line, once for every field a
    /// cursor reads: a ZInt of one or two bytes, what nearly every field holds
    /// (an id, a length, a count), is answered by [`read_zint_short`] before
    /// the decode, and a longer one is a call of [`Self::read_vle_long`], with
    /// the arguments this was handed and the answer it hands back.
    ///
    /// `#[inline(never)]` is load-bearing, as the frame reader's is
    /// (`SceReader::read_vle_shared`).
    #[inline(never)]
    fn read_vle_shared(&mut self, max_bits: u32) -> (u64, Option<CodecError>) {
        #[cfg(test)]
        crate::calls::note(crate::calls::Body::CursorZintShared);
        if let Some(value) = read_zint_short(&mut self.rest) {
            return (value, None);
        }
        self.read_vle_long(max_bits)
    }

    /// The one decode of a ZInt of the program, out of line, for every width:
    /// the cursor's for a ZInt [`Self::read_vle_shared`] does not answer, and
    /// the frame reader's for one its own reads do not, which the reader runs
    /// over its place in its input, a cursor (docs/adr/0130, docs/adr/0138
    /// fifth amendment). The decode, [`read_zint`], is held here, so the
    /// program holds one copy of it. Where the build asks for size
    /// ([`FOR_SIZE`]) the decode answers every length, the short ones in its
    /// first two turns.
    ///
    /// Out of line and not cold: the frame's sequence number, a ZInt of four or
    /// five bytes, takes it in every frame, and a ZInt the input ends inside,
    /// of any length, is answered here.
    #[inline(never)]
    pub(crate) fn read_vle_long(&mut self, max_bits: u32) -> (u64, Option<CodecError>) {
        #[cfg(test)]
        crate::calls::note(crate::calls::Body::CursorZint);
        let (value, read) = read_zint(self.rest, 0, max_bits);
        self.rest = self.rest.get(read..).unwrap_or_default();
        match value {
            Ok(value) => (value, None),
            Err(refused) => (0, Some(refused)),
        }
    }

    /// Read a `vle_u16` field: a ZInt of 1-9 wire bytes whose value is at
    /// most `u16::MAX`, by the cursor's one ZInt read.
    #[inline]
    pub fn read_vle_u16(&mut self) -> Result<u16, CodecError> {
        vle_answer(self.read_vle_inner(16)).map(|v| v as u16)
    }

    /// Read a `vle_u32` field: a ZInt of 1-9 wire bytes whose value is at
    /// most `u32::MAX`, by the cursor's one ZInt read.
    #[inline]
    pub fn read_vle_u32(&mut self) -> Result<u32, CodecError> {
        vle_answer(self.read_vle_inner(32)).map(|v| v as u32)
    }

    /// Read a `vle_u64` field: a ZInt of 1-9 wire bytes, by the cursor's one
    /// ZInt read.
    #[inline]
    pub fn read_vle_u64(&mut self) -> Result<u64, CodecError> {
        vle_answer(self.read_vle_inner(64))
    }

    /// [`Self::read_vle_u64`] held in place where it is called, in either form:
    /// a ZInt of one or two bytes is answered with no call, and a longer one, or
    /// one the input ends inside, is one call of the program's one decode. The
    /// value, the refusal and where the cursor stands after it are those of
    /// [`Self::read_vle_u64`].
    ///
    /// For code that reads one ZInt by a cursor on a path it runs for every
    /// frame, where a frame reader ([`crate::codec::SceReader`]) would be begun
    /// and ended for that read alone; no generated body calls it (docs/adr/0140,
    /// amendment of 2026-12-28). Each place that calls it holds the short answer
    /// once more, several times the size of the call.
    #[inline(always)]
    pub fn read_vle_u64_inline(&mut self) -> Result<u64, CodecError> {
        match read_zint_short(&mut self.rest) {
            Some(value) => Ok(value),
            None => vle_answer(self.read_vle_long(64)),
        }
    }

    /// Read a `quic-varint` field of `max_bits` width: one QUIC
    /// variable-length integer (RFC 9000 §16) of one, two, four or eight bytes,
    /// whatever the width, and then the value held to the width. A longer
    /// encoding of a value the width holds is that value; a value past
    /// `2^max_bits - 1` is refused with `VleWidthOverflow`, as a ZInt past its
    /// width is, and the cursor is past the integer. Where the input ends
    /// inside the integer the answer is `NeedMoreBytes` and the cursor is at the
    /// end of the input, as a ZInt's is (docs/adr/0198).
    ///
    /// The one out-of-line read of a QUIC variable-length integer of the
    /// program, the cursor's and the frame reader's alike; the pair it answers
    /// comes back in two registers, as [`Self::read_vle_inner`]'s does.
    #[inline(never)]
    pub(crate) fn read_quic_varint_inner(&mut self, max_bits: u32) -> (u64, Option<CodecError>) {
        match decode_quic_varint(self.rest) {
            Some((value, len)) => {
                self.rest = self.rest.get(len..).unwrap_or_default();
                if max_bits < u64::BITS && value >> max_bits != 0 {
                    (0, Some(CodecError::VleWidthOverflow))
                } else {
                    (value, None)
                }
            }
            None => {
                self.rest = &[];
                (0, Some(CodecError::NeedMoreBytes))
            }
        }
    }

    /// Read a `quic-varint` `u8` field: one to eight wire bytes whose value
    /// is at most `u8::MAX`.
    #[inline]
    pub fn read_quic_varint_u8(&mut self) -> Result<u8, CodecError> {
        vle_answer(self.read_quic_varint_inner(8)).map(|v| v as u8)
    }

    /// Read a `quic-varint` `u16` field: one to eight wire bytes whose value
    /// is at most `u16::MAX`.
    #[inline]
    pub fn read_quic_varint_u16(&mut self) -> Result<u16, CodecError> {
        vle_answer(self.read_quic_varint_inner(16)).map(|v| v as u16)
    }

    /// Read a `quic-varint` `u32` field: one to eight wire bytes whose value
    /// is at most `u32::MAX`.
    #[inline]
    pub fn read_quic_varint_u32(&mut self) -> Result<u32, CodecError> {
        vle_answer(self.read_quic_varint_inner(32)).map(|v| v as u32)
    }

    /// Read a `quic-varint` `u64` field: one to eight wire bytes, a value of at
    /// most [`QUIC_VARINT_MAX`].
    #[inline]
    pub fn read_quic_varint_u64(&mut self) -> Result<u64, CodecError> {
        vle_answer(self.read_quic_varint_inner(64))
    }
}

// ── Write-side sink ──────────────────────────────────────────────

/// Write-side cursor for codec emit. Object-safe write surface that
/// generated `encode` bodies accept.
///
/// `SceSink` mirrors the read-side `SceCursor` borrow contract: callers
/// own the destination storage, and codec bodies append bytes to it
/// positionally without owning the buffer. The required methods write
/// raw bytes and one byte, each stored by the sink itself; the VLEs and the
/// QUIC variable-length integer are provided as default methods, each one call
/// of `write_bytes` with its whole encoding, so concrete sinks MAY override them
/// for efficiency without changing the call surface.
///
/// The trait holds only the methods a sink may write for itself. The writes made
/// of them alone, which no sink writes for itself (the fixed-width integers and
/// a QUIC variable-length integer of each width), are [`SceSinkExt`]'s, which
/// every sink has: each method here is a slot of every `dyn SceSink` table but
/// the widths of a VLE, which a sink may write for itself and which ask for
/// `Self: Sized`, so a sink object writes a VLE through `write_vle_inner`.
///
/// The sink states what a write can refuse with (docs/adr/0065 §4): a sink of
/// bounded room refuses with `CodecError::BufferOverflow`, and a sink that
/// cannot refuse (a growing `Vec`, a counter) says so with
/// [`core::convert::Infallible`]. A codec whose encode is total then returns
/// the sink's error alone, and over a sink that cannot refuse the type proves
/// that the frame is written.
///
/// Object safety: no `Self` in return positions, no generics on trait
/// methods. Callers may coerce a concrete sink to
/// `&mut dyn SceSink<Error = CodecError>` when monomorphization cost is not
/// desired.
pub trait SceSink {
    /// What a write is refused with: `CodecError` for a sink whose room runs
    /// out, `Infallible` for one that cannot refuse.
    type Error: core::fmt::Debug;

    /// Append `bytes` to the underlying storage. Concrete sinks raise
    /// `CodecError::BufferOverflow` when the destination has
    /// insufficient remaining capacity; growable sinks return `Ok(())`.
    fn write_bytes(&mut self, bytes: &[u8]) -> Result<(), Self::Error>;

    /// Bytes written by this sink instance since it wrapped the
    /// destination. Used by codec emit for offset-aware writes (DMA-
    /// aligned field padding, length-prefix back-patching). Distinct
    /// from "total bytes in destination" — a `VecSink` over a Vec
    /// that already had bytes returns the delta, not the absolute
    /// length, so codec emit positional math operates within its own
    /// encoding regardless of coalesced-send prefix state.
    fn position(&self) -> usize;

    /// Append a single byte, refused as `write_bytes` refuses a write of one
    /// byte. Required, as `write_bytes` is: a byte is the unit of every
    /// header, flag and tag, and the sink stores it directly, where a write of
    /// a one-byte slice is a general copy for each (docs/adr/0061).
    fn write_u8(&mut self, b: u8) -> Result<(), Self::Error>;

    /// Append `value`, a value of a field of `max_bits` payload width, as a
    /// ZInt, the canonical Zenoh form (RFC §synth-5-B Appendix B). The
    /// write-side counterpart of `SceCursor::read_vle_inner`: each byte but the
    /// last carries 7 data bits with bit 7 as the continuation flag, and the
    /// last what is left, a full 8 data bits in a ninth, so no ZInt is longer
    /// than nine bytes.
    ///
    /// The width bounds the value and not the encoding: a value the width holds
    /// is written as the same bytes at every width, the ZInt of the value
    /// (docs/adr/0138, amendment of 2026-12-13). The caller hands a value the
    /// width holds, as a generated encode and the table's walk do.
    ///
    /// The encoding, [`vle_len`] bytes, is made whole by the runtime's one
    /// encoding of a ZInt ([`encode_zint`], out of line and generic over
    /// nothing, so no sink and no call site holds a copy of its loop) and handed
    /// to `write_bytes` in one call: a sink sees one write of the exact length,
    /// and a sink of bounded room that refuses a write past its room writes
    /// none of the VLE (docs/adr/0138).
    fn write_vle_inner(&mut self, value: u64, _max_bits: u32) -> Result<(), Self::Error> {
        let mut encoding = [0u8; ZINT_MAX_BYTES];
        self.write_bytes(zint_bytes(&mut encoding, value))
    }

    /// Append a `vle_u16` field (1-3 wire bytes).
    ///
    /// Not a slot of a `dyn SceSink` table (`Self: Sized`), as each width
    /// below: a width is one call of [`Self::write_vle_inner`], the one VLE
    /// write a sink object is called through, and a slot of its own would be the
    /// same call behind one more entry of every table (docs/adr/0061, amendment
    /// of 2026-12-13). A caller that holds a sink object writes
    /// `write_vle_inner(u64::from(v), 16)`.
    fn write_vle_u16(&mut self, v: u16) -> Result<(), Self::Error>
    where
        Self: Sized,
    {
        self.write_vle_inner(v as u64, 16)
    }

    /// Append a `vle_u32` field (1-5 wire bytes).
    fn write_vle_u32(&mut self, v: u32) -> Result<(), Self::Error>
    where
        Self: Sized,
    {
        self.write_vle_inner(v as u64, 32)
    }

    /// Append a `vle_u64` field (1-9 wire bytes). Canonical Zenoh ZInt.
    fn write_vle_u64(&mut self, v: u64) -> Result<(), Self::Error>
    where
        Self: Sized,
    {
        self.write_vle_inner(v, 64)
    }

    /// Append `value` as a QUIC variable-length integer (RFC 9000 §16): the
    /// shortest of its four lengths that holds the value, the length in the two
    /// highest bits of the first byte, the value after them most significant
    /// first. The write-side counterpart of `SceCursor::read_quic_varint_inner`.
    ///
    /// The encoding, [`quic_varint_len`] bytes, is made whole by the runtime's
    /// one encoding of it (`codec::encode_quic_varint`, out of line) and handed
    /// to `write_bytes` in one call, as a VLE is (docs/adr/0138, docs/adr/0198).
    /// A value past [`QUIC_VARINT_MAX`] has no encoding: a generated encode
    /// refuses it before it writes, so it never reaches this write, which writes
    /// the low sixty-two bits of what it is handed.
    fn write_quic_varint_inner(&mut self, value: u64) -> Result<(), Self::Error> {
        let mut encoding = [0u8; QUIC_VARINT_MAX_BYTES];
        self.write_bytes(encode_quic_varint(value, &mut encoding))
    }
}

/// The writes of a sink made of its own methods alone: a fixed-width integer,
/// one [`SceSink::write_bytes`] of its bytes, and a QUIC variable-length
/// integer of each width, one [`SceSink::write_quic_varint_inner`] of its
/// value.
///
/// No sink writes these for itself, so they are not [`SceSink`]'s: a method of
/// that trait is a slot of every `dyn SceSink` table, which a library built
/// position-independent relocates slot by slot when it loads, and a write no
/// sink overrides is the same code behind every slot. Here it is made once for
/// each sink type a program calls it on, `dyn SceSink` among them, whose call
/// of the trait's method is the one call through the table. The split is that
/// of an object-safe core and the helpers written over it, as
/// `std::io::Write` and `byteorder`'s `WriteBytesExt` are.
///
/// Every sink has these by the one implementation below, and no other can be
/// written: the trait asks for `SceSink`, and the implementation covers every
/// `SceSink`. A caller brings the trait into scope to call them
/// (`use sce_forge_runtime::codec::SceSinkExt;`). A generated codec calls none
/// of them: it writes a fixed-width integer by its bytes and a QUIC
/// variable-length integer through `write_quic_varint_inner`.
pub trait SceSinkExt: SceSink {
    /// Append a little-endian `u16` (2 bytes).
    fn write_u16_le(&mut self, v: u16) -> Result<(), Self::Error> {
        self.write_bytes(&v.to_le_bytes())
    }

    /// Append a big-endian `u16` (2 bytes).
    fn write_u16_be(&mut self, v: u16) -> Result<(), Self::Error> {
        self.write_bytes(&v.to_be_bytes())
    }

    /// Append a little-endian `u32` (4 bytes).
    fn write_u32_le(&mut self, v: u32) -> Result<(), Self::Error> {
        self.write_bytes(&v.to_le_bytes())
    }

    /// Append a big-endian `u32` (4 bytes).
    fn write_u32_be(&mut self, v: u32) -> Result<(), Self::Error> {
        self.write_bytes(&v.to_be_bytes())
    }

    /// Append a little-endian `u64` (8 bytes).
    fn write_u64_le(&mut self, v: u64) -> Result<(), Self::Error> {
        self.write_bytes(&v.to_le_bytes())
    }

    /// Append a big-endian `u64` (8 bytes).
    fn write_u64_be(&mut self, v: u64) -> Result<(), Self::Error> {
        self.write_bytes(&v.to_be_bytes())
    }

    /// Append a `quic-varint` `u8` field (1-2 wire bytes).
    fn write_quic_varint_u8(&mut self, v: u8) -> Result<(), Self::Error> {
        self.write_quic_varint_inner(u64::from(v))
    }

    /// Append a `quic-varint` `u16` field (1-4 wire bytes).
    fn write_quic_varint_u16(&mut self, v: u16) -> Result<(), Self::Error> {
        self.write_quic_varint_inner(u64::from(v))
    }

    /// Append a `quic-varint` `u32` field (1-8 wire bytes).
    fn write_quic_varint_u32(&mut self, v: u32) -> Result<(), Self::Error> {
        self.write_quic_varint_inner(u64::from(v))
    }

    /// Append a `quic-varint` `u64` field (1-8 wire bytes) of a value of at most
    /// [`QUIC_VARINT_MAX`], which the encode that calls it has held it to.
    fn write_quic_varint_u64(&mut self, v: u64) -> Result<(), Self::Error> {
        self.write_quic_varint_inner(v)
    }
}

impl<S: SceSink + ?Sized> SceSinkExt for S {}

/// That a [`ByteSink`] refused a write. It carries nothing: the sink the
/// write was made through keeps the error its own sink refused with, and its
/// caller reads that once the body that wrote has returned (docs/adr/0228).
/// A refusal of this kind only ends the body, as `core::fmt::Error` ends a
/// formatting whose writer keeps the I/O error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SinkRefused;

/// The one face of a sink a body made once for every sink writes through: a
/// write of bytes, refused without an error of its own type, so the body that
/// calls it is generic over nothing (docs/adr/0228).
///
/// A trait object's table holds a slot for every method of its trait, linked
/// whether a program calls it or not, so this trait holds only what such a
/// body calls: the write of a run's slices (`bounded::write_walked`) and the
/// one encoder of every table (`table::walker`, docs/adr/0180 D3) write bytes
/// and nothing else. The encoding of a number is pure, so such a body encodes
/// a number where it writes it ([`put_vle`], [`put_quic_varint`]) and hands
/// the bytes over by this one write. No sink of a caller implements it: one
/// implementation is `table::ErasedSink`, over every [`SceSink`], which keeps
/// the first error its sink refused with and refuses every write after it, and
/// the other is the encoder's count of the bytes it would write.
pub(crate) trait ByteSink {
    /// Append `bytes`, as [`SceSink::write_bytes`] of the sink beneath, or
    /// refuse them where that sink refused this write or one before it. Named
    /// apart from that write, so a sink of both faces is called unambiguously.
    fn put_bytes(&mut self, bytes: &[u8]) -> Result<(), SinkRefused>;
}

/// Write the ZInt of `value` into `sink` by one write of its bytes, the one
/// encoding ([`encode_zint`]) made where a body generic over nothing writes a
/// VLE: what the provided [`SceSink::write_vle_inner`] writes, with no write of
/// a sink's own in the face the body writes through (docs/adr/0228).
pub(crate) fn put_vle(sink: &mut dyn ByteSink, value: u64) -> Result<(), SinkRefused> {
    let mut encoding = [0u8; ZINT_MAX_BYTES];
    sink.put_bytes(zint_bytes(&mut encoding, value))
}

/// Write the QUIC variable-length integer of `value` into `sink` by one write
/// of its bytes ([`encode_quic_varint`]), as [`put_vle`] writes a ZInt: what
/// the provided [`SceSink::write_quic_varint_inner`] writes.
pub(crate) fn put_quic_varint(sink: &mut dyn ByteSink, value: u64) -> Result<(), SinkRefused> {
    let mut encoding = [0u8; QUIC_VARINT_MAX_BYTES];
    sink.put_bytes(encode_quic_varint(value, &mut encoding))
}

/// A bounded sink over a caller-owned `&mut [u8]`, defined once and made twice
/// ([`SliceSink`], [`WindowSink`]): the two do the same, and differ in how hard
/// they ask to be inlined. A sink that is asked to be inlined everywhere makes
/// every codec that writes through it larger, which only a caller that wants the
/// whole write folded into its own code (docs/adr/0061, `generate --inline-encode`)
/// should pay for; the ordinary one keeps the codecs as they were.
macro_rules! bounded_slice_sink {
    (
        $(#[$doc:meta])*
        $name:ident, inline: $inline:meta, inline_bytes: $inline_bytes:meta
    ) => {
$(#[$doc])*
pub struct $name<'a> {
    buf: &'a mut [u8],
    pos: usize,
}

impl<'a> $name<'a> {
    /// Wrap `buf` with write position 0.
    pub fn new(buf: &'a mut [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    /// Current write position (bytes written so far).
    pub const fn position(&self) -> usize {
        self.pos
    }

    /// Remaining capacity from current position to end of buffer.
    pub const fn remaining(&self) -> usize {
        self.buf.len() - self.pos
    }

    /// Consume the sink and return the prefix of the original buffer
    /// containing the bytes written. Callers use this to recover the
    /// exact-size view for downstream syscalls (e.g. `send(2)`).
    ///
    /// Every write moves the position only after it found its bytes inside
    /// the buffer, so the prefix is always there. It is read through
    /// `get_mut`, so the sink has no range index whose panic formats the
    /// range; the empty prefix stands where the type admits one that is not.
    pub fn into_written(self) -> &'a mut [u8] {
        self.buf.get_mut(..self.pos).unwrap_or_default()
    }
}

impl<'a> $name<'a> {
    /// Append `N` bytes whose count the compiler knows: one capacity test and
    /// stores, with no call to a copy routine. A byte and a VLE are written this
    /// way; a run of bytes is [`SceSink::write_bytes`], and so is a fixed-width
    /// integer, a write of [`SceSinkExt`] that no sink writes for itself.
    #[inline(always)]
    fn put<const N: usize>(&mut self, bytes: [u8; N]) -> Result<(), CodecError> {
        // An array assignment, not `copy_from_slice`: at a small optimisation
        // level the slice copy is a call whatever its length, and the array
        // store is the stores themselves.
        match self
            .buf
            .get_mut(self.pos..)
            .and_then(<[u8]>::first_chunk_mut::<N>)
        {
            Some(dst) => {
                *dst = bytes;
                self.pos += N;
                Ok(())
            }
            None => Err(CodecError::BufferOverflow),
        }
    }
}

impl<'a> SceSink for $name<'a> {
    /// The window runs out of room.
    type Error = CodecError;

    #[$inline_bytes]
    fn write_bytes(&mut self, bytes: &[u8]) -> Result<(), CodecError> {
        let Some(end) = self.pos.checked_add(bytes.len()) else {
            return Err(CodecError::BufferOverflow);
        };
        let Some(dst) = self.buf.get_mut(self.pos..end) else {
            return Err(CodecError::BufferOverflow);
        };
        dst.copy_from_slice(bytes);
        self.pos = end;
        Ok(())
    }

    #[$inline]
    fn write_u8(&mut self, b: u8) -> Result<(), CodecError> {
        self.put([b])
    }

    /// The VLE as one capacity test and its bytes: one or two stored in place,
    /// a longer one the runtime's one encoding written whole, so no byte is
    /// tested on its own and a VLE that does not fit writes nothing. The bytes
    /// are those of the provided method (seven bits each with the continuation
    /// bit set, the last of a full-width value a full eight).
    #[$inline]
    fn write_vle_inner(&mut self, value: u64, _max_bits: u32) -> Result<(), CodecError> {
        // A value of seven bits or fewer is one byte of itself, which is most
        // of the fields a frame holds: stored in line, with the general case a
        // call.
        if value < 0x80 {
            return self.put([value as u8]);
        }
        // Fourteen bits or fewer are two bytes at every width (a VLE of the
        // narrowest field is allowed three): a request id or a length of a few
        // hundred is stored in line too, in the fast form. Where the build asks
        // for size the two bytes are the one encoding's, and the store in line,
        // larger than the call, is not made (docs/adr/0138, amendment of
        // 2026-12-13).
        if !FOR_SIZE && value < 0x4000 {
            return self.put([(value as u8 & 0x7F) | 0x80, (value >> 7) as u8]);
        }
        self.write_vle_long(value)
    }

    #[$inline]
    fn write_vle_u16(&mut self, v: u16) -> Result<(), CodecError> {
        self.write_vle_inner(u64::from(v), 16)
    }

    #[$inline]
    fn write_vle_u32(&mut self, v: u32) -> Result<(), CodecError> {
        self.write_vle_inner(u64::from(v), 32)
    }

    #[$inline]
    fn write_vle_u64(&mut self, v: u64) -> Result<(), CodecError> {
        self.write_vle_inner(v, 64)
    }

    #[$inline]
    fn position(&self) -> usize {
        self.pos
    }
}

impl<'a> $name<'a> {
    /// A VLE of three bytes or more (of two or more where the build asks for
    /// size): the runtime's one encoding of a ZInt ([`encode_zint`]) written
    /// with the one capacity test of `write_bytes`, as the provided method
    /// writes it. Out of line, so the VLE write inlined at each field stays the
    /// stores in line and a call; no sink has a copy of the encoding's loop
    /// (docs/adr/0138).
    #[inline(never)]
    fn write_vle_long(&mut self, value: u64) -> Result<(), CodecError> {
        let mut encoding = [0u8; ZINT_MAX_BYTES];
        self.write_bytes(zint_bytes(&mut encoding, value))
    }
}
    };
}

bounded_slice_sink! {
    /// Bounded sink over a caller-owned `&mut [u8]`. Raises
    /// `CodecError::BufferOverflow` when an append would exceed the slice
    /// capacity. The natural sink for MCU / DMA / fixed-frame call sites.
    ///
    /// Available on `no_std` without `alloc` — the underlying storage is a
    /// borrowed slice the caller already owns.
    SliceSink, inline: inline, inline_bytes: cfg(all())
}

bounded_slice_sink! {
    /// [`SliceSink`] that asks to be inlined at every call.
    ///
    /// The same sink, for a write that is to be folded into its caller: a codec
    /// written through it, with its own functions inlined (`generate
    /// --inline-encode`), becomes straight-line code in which whatever the caller
    /// knows of the value (a field that is never there, a flag that is constant)
    /// is known to the compiler, and the checks and derivations for it are gone.
    /// Through an ordinary sink the same codec is a call for each field and the
    /// compiler learns nothing. It costs text at each call site, so a codec is
    /// written through it only where that was asked for.
    WindowSink, inline: inline(always), inline_bytes: inline(always)
}

/// A sink that keeps nothing and counts what it is given: the size an encode
/// would write, found by running it (docs/adr/0058 §3).
///
/// A codec whose length or count precedes its content needs the size of what
/// follows before the first of it is written, and a streaming sink cannot be
/// written back to. Running the encode against this sink gives that size with
/// the encode's own rules and no second statement of them, and, run on a whole
/// value first, shows whether the encode refuses it before any real sink is
/// touched. Never raises `BufferOverflow`; available without `alloc`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct CountSink {
    written: usize,
}

impl CountSink {
    /// A sink that has been given nothing.
    pub const fn new() -> Self {
        Self { written: 0 }
    }

    /// Bytes given so far.
    pub const fn len(&self) -> usize {
        self.written
    }

    /// Whether nothing has been given.
    pub const fn is_empty(&self) -> bool {
        self.written == 0
    }
}

impl SceSink for CountSink {
    /// A count has no room to run out of.
    type Error = core::convert::Infallible;

    #[inline]
    fn write_bytes(&mut self, bytes: &[u8]) -> Result<(), Self::Error> {
        self.written += bytes.len();
        Ok(())
    }

    #[inline]
    fn write_u8(&mut self, _b: u8) -> Result<(), Self::Error> {
        self.written += 1;
        Ok(())
    }

    /// The length of the VLE and not a loop of byte writes: one count of the
    /// value's bits and a division by a constant (docs/adr/0061 §4).
    #[inline]
    fn write_vle_inner(&mut self, value: u64, max_bits: u32) -> Result<(), Self::Error> {
        self.written += vle_len(value, max_bits);
        Ok(())
    }

    // The three widths take the value at its own type, so the compiler knows
    // how many groups of seven it can have, and the length of a VLE is computed
    // with nothing left to find out at run time.
    #[inline]
    fn write_vle_u16(&mut self, v: u16) -> Result<(), Self::Error> {
        self.written += vle_len_u16(v);
        Ok(())
    }

    #[inline]
    fn write_vle_u32(&mut self, v: u32) -> Result<(), Self::Error> {
        self.written += vle_len_u32(v);
        Ok(())
    }

    #[inline]
    fn write_vle_u64(&mut self, v: u64) -> Result<(), Self::Error> {
        self.written += vle_len_u64(v);
        Ok(())
    }

    /// The length of the QUIC variable-length integer: three comparisons, and
    /// no encoding made (docs/adr/0198).
    #[inline]
    fn write_quic_varint_inner(&mut self, value: u64) -> Result<(), Self::Error> {
        self.written += quic_varint_len(value);
        Ok(())
    }

    fn position(&self) -> usize {
        self.written
    }
}

// ── Length without a buffer (docs/adr/0061) ──────────────────────

/// The ZInt of `v`, written into the first bytes of `out`, and the count of
/// them: each byte but the last carries the next seven data bits with the
/// continuation flag set, and the last what is left, a full eight bits in a
/// ninth. One loop with one condition to go on, a value past seven bits and
/// fewer than eight bytes written, so a chain of eight flagged bytes is ended
/// by a ninth that takes the rest whole.
///
/// The one statement of the encoding, and one function, out of line, for every
/// sink of a program (docs/adr/0138): the provided
/// [`SceSink::write_vle_inner`] and the bounded sinks' longer VLE call it and
/// hand what it wrote to `write_bytes` in one write, and a cold body's VLE
/// (`cold::put_vle`) is one of those writes. It is generic over nothing, so
/// no sink and no call site holds a copy of its loop.
///
/// It takes no width. At every width a generated codec has, sixteen,
/// thirty-two and sixty-four bits, a value the field holds is written as the
/// bytes the write at that width wrote. A width wrote bytes of its own only
/// where it is `7k + 1` bits, whose `k`-th byte held eight bits where a
/// ZInt's holds seven; sixty-four is the one such width a codec has, and its
/// `k`-th byte is the ninth, as here (docs/adr/0138, amendment of 2026-12-13).
#[inline(never)]
pub fn encode_zint(out: &mut [u8; ZINT_MAX_BYTES], v: u64) -> usize {
    let mut v = v;
    let mut len = 0;
    for slot in out.iter_mut() {
        let more = (v > 0x7F) & (len < ZINT_FLAGGED_BYTES);
        *slot = v as u8 | (u8::from(more) << 7);
        len += 1;
        if !more {
            break;
        }
        v >>= 7;
    }
    len
}

/// The bytes [`encode_zint`] writes for `value`, as a slice of `out`: held
/// where it is called, the count it answers cut from the array it wrote.
#[inline(always)]
fn zint_bytes(out: &mut [u8; ZINT_MAX_BYTES], value: u64) -> &[u8] {
    let len = encode_zint(out, value);
    // `encode_zint` writes at most the array; the empty slice stands where the
    // type admits a count that is not.
    out.get(..len).unwrap_or_default()
}

// The widest value is the longest ZInt: a write sized by `vle_len` always fits
// the room `encode_zint` writes into.
const _: () = assert!(vle_len(u64::MAX, 64) == ZINT_MAX_BYTES);

/// The bytes [`SceSink::write_vle_inner`] writes for `value`, a value of a
/// field of `max_bits` width: seven data bits per byte, and at most nine
/// bytes, the ninth carrying a full eight. No loop: the highest set bit says how
/// many groups of seven the value has. The width bounds the value and not the
/// encoding, so it does not move the length of a value it holds
/// ([`encode_zint`]).
///
/// The length of the minimal encoding an encode writes, and so an encode
/// bound only: a decode reads a ZInt of up to nine bytes at every width
/// ([`SceCursor::read_vle_u16`]), so this is no bound on what a peer sends.
///
/// Always inlined: a field that is a single byte (the common case) is a compare
/// and an add. As a call it was a division and a count of leading zeros per
/// field, on every pass.
#[inline(always)]
pub const fn vle_len(value: u64, _max_bits: u32) -> usize {
    if value < 0x80 {
        return 1;
    }
    let groups = (64 - value.leading_zeros()).div_ceil(7) as usize;
    if groups < ZINT_MAX_BYTES {
        groups
    } else {
        ZINT_MAX_BYTES
    }
}

/// The bytes [`SceSink::write_vle_inner`] writes for `value` at `max_bits`, as
/// [`vle_len`] answers, out of line: the one width a generated codec's
/// `size_of` adds for each VLE field it holds, so no codec holds a copy of the
/// count (docs/adr/0200). A codec's size is a sum of its fields' widths, and a
/// call per VLE is smaller than the count written in place.
#[inline(never)]
pub fn vle_width(value: u64, max_bits: u32) -> usize {
    vle_len(value, max_bits)
}

/// The bytes of a `vle_u16` field (1-3).
#[inline(always)]
pub const fn vle_len_u16(v: u16) -> usize {
    vle_len(v as u64, 16)
}

/// The bytes of a `vle_u32` field (1-5).
#[inline(always)]
pub const fn vle_len_u32(v: u32) -> usize {
    vle_len(v as u64, 32)
}

/// The bytes of a `vle_u64` field (1-9).
#[inline(always)]
pub const fn vle_len_u64(v: u64) -> usize {
    vle_len(v, 64)
}

/// The QUIC variable-length integer of `value` (RFC 9000 §16), written into
/// `out` and answered as the bytes it occupies there, [`quic_varint_len`] of
/// them: the shortest length that holds the value, named by the two highest
/// bits of the first byte, and the value in the rest, most significant first.
///
/// The one statement of the encoding, out of line and generic over nothing,
/// for every sink of a program, as [`encode_zint`] is for a VLE
/// (docs/adr/0138, docs/adr/0198). A value past [`QUIC_VARINT_MAX`] is written
/// as its low sixty-two bits: the encode that hands one here has refused it
/// first, so the mask drops no bit of a value that arrives.
#[inline(never)]
pub(crate) fn encode_quic_varint(value: u64, out: &mut [u8; QUIC_VARINT_MAX_BYTES]) -> &[u8] {
    let len = quic_varint_len(value);
    *out = (value & QUIC_VARINT_MAX).to_be_bytes();
    // `len` is one, two, four or eight, so the cut is inside the array; the
    // empty slice stands where the type admits a cut that is not.
    let encoding = out
        .get_mut(QUIC_VARINT_MAX_BYTES - len..)
        .unwrap_or_default();
    if let Some(first) = encoding.first_mut() {
        *first |= (len.trailing_zeros() as u8) << 6;
    }
    encoding
}

/// `value` where a QUIC variable-length integer holds it, and `None` past
/// [`QUIC_VARINT_MAX`]: the check a generated encode makes of a 64-bit
/// `quic-varint` field before it writes one, the refusal its codec states
/// (docs/adr/0065, docs/adr/0198).
#[inline(always)]
pub const fn quic_varint_of(value: u64) -> Option<u64> {
    if value <= QUIC_VARINT_MAX {
        Some(value)
    } else {
        None
    }
}

/// The bytes [`SceSink::write_quic_varint_inner`] writes for `value`: one below
/// 2^6, two below 2^14, four below 2^30 and eight from there (RFC 9000 §16,
/// Table 4). The length of the shortest encoding an encode writes; a decode
/// reads every length ([`SceCursor::read_quic_varint_u64`]), so this is no
/// bound on what a peer sends.
#[inline(always)]
pub const fn quic_varint_len(value: u64) -> usize {
    if value < 1 << 6 {
        1
    } else if value < 1 << 14 {
        2
    } else if value < 1 << 30 {
        4
    } else {
        QUIC_VARINT_MAX_BYTES
    }
}

/// A codec that writes a value of type `S`: the link between a generated
/// codec's write of one of its forms (`{Codec}Form::write_form`, or a CBOR or
/// content-line codec's `write_source`) and the witness [`Measured`]. Generated,
/// one impl for each codec that takes no flag from a parent; it forwards to the
/// codec's own write and states no wire rule.
pub trait SourceWrite<S: ?Sized> {
    /// What the codec's write reports over a sink whose own error is `E`
    /// (docs/adr/0065 §4): `E` alone for a codec whose encode is total, and
    /// `CodecError` for one that declares `sce:encode-may-fail`, whose refusal
    /// of a source the sink's error joins.
    type Error<E>;

    /// The skeleton of the codec, run into any sink.
    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), Self::Error<K::Error>>
    where
        CodecError: From<K::Error>;

    /// The bytes [`Self::write`] writes for `src`, or the refusal it would
    /// give, with nothing written: by default the write run into a
    /// [`CountSink`]. A codec whose size is the sum of its fields' widths
    /// (`{Codec}Wire::size_of`, docs/adr/0200) answers that instead, so
    /// [`measure`] does not run its write twice.
    #[inline]
    fn size(src: &S) -> Result<usize, Self::Error<core::convert::Infallible>> {
        let mut count = CountSink::new();
        Self::write(src, &mut count)?;
        Ok(count.len())
    }

    /// The skeleton run into `window` through the sink the codec chooses, and the
    /// bytes it wrote. A codec generated to fold its writes into the caller
    /// (`--inline-encode`) chooses the sink that does the same; any other writes
    /// through [`SliceSink`].
    #[inline]
    fn write_window(src: &S, window: &mut [u8]) -> Result<usize, Self::Error<CodecError>> {
        let mut sink = SliceSink::new(window);
        Self::write(src, &mut sink)?;
        Ok(sink.position())
    }
}

/// A source that has been counted: it passed every refusal of the encode, and the
/// frame it writes is [`Self::len`] bytes (docs/adr/0061 §1).
///
/// The only way to hold one is [`measure`], so the type says "this value is
/// admissible and this long", and the step that needs that fact does not check
/// it again and has nothing left to report. It borrows the source, so a safe
/// caller cannot change the value between the count and the write.
pub struct Measured<'s, C: SourceWrite<S>, S: ?Sized> {
    src: &'s S,
    len: usize,
    codec: core::marker::PhantomData<fn() -> C>,
}

impl<'s, C: SourceWrite<S>, S: ?Sized> Measured<'s, C, S> {
    /// The exact size of the frame, in bytes.
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Whether the frame is empty (a codec with no field and no variant).
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Write the frame into `window`, which is exactly [`Self::len`] bytes.
    ///
    /// Stops the program if the window is another length, or if the source
    /// does not say the same thing the second time as the first (its accessors
    /// are reads of a value, and a source that changes under the encode has
    /// broken that, see docs/adr/0061 §3), through the runtime's one stop: a
    /// panic only where debug assertions are on (docs/adr/0219, D2). It never
    /// writes outside the window.
    #[inline(always)]
    pub fn write_into(self, window: &mut [u8]) {
        if window.len() != self.len {
            crate::stop::broken("the window is not the length Measured::len reported");
        }
        let written = C::write_window(self.src, window);
        if !matches!(written, Ok(n) if n == self.len) {
            crate::stop::broken("the source changed between measure and write_into");
        }
    }
}

/// Write `src` as codec `C` writes it into `window`, which is as large as the
/// caller can spare, and say how many bytes the frame is. One pass, with no
/// count before it (docs/adr/0061 "A one-pass window").
///
/// This is the choice for a caller that can reserve more than the frame needs
/// and give back what it did not use: a transmit slot of the largest frame,
/// committed at the length returned. The frame is written as the encode writes
/// it, so a value the encoding cannot carry may be found after bytes have been
/// written; on an error the window holds a prefix that the caller must discard,
/// which is what a slot that is committed only on success does. A caller that
/// must leave its buffer untouched on a refusal, or that must reserve exactly
/// the frame's size, uses [`measure`] and [`Measured::write_into`] instead, at
/// the price of the count.
#[inline(always)]
pub fn write_window<C: SourceWrite<S>, S: ?Sized>(
    src: &S,
    window: &mut [u8],
) -> Result<usize, C::Error<CodecError>> {
    C::write_window(src, window)
}

/// Count `src` as codec `C` writes it ([`SourceWrite::size`]): the size of the
/// frame, or the refusal the encode would give, with nothing written anywhere.
/// The count cannot refuse, so a codec whose encode is total has no error here
/// at all (`C::Error<Infallible>` is `Infallible`, docs/adr/0065 §4).
#[inline(always)]
pub fn measure<C: SourceWrite<S>, S: ?Sized>(
    src: &S,
) -> Result<Measured<'_, C, S>, C::Error<core::convert::Infallible>> {
    let len = C::size(src)?;
    Ok(Measured {
        src,
        len,
        codec: core::marker::PhantomData,
    })
}

// ── Tags a default arm holds ────────────────────────────────────

/// The tags a codec's default arm holds (docs/adr/0065 §6 R3): every value from 0
/// to [`Self::max`], the largest its bits hold, that sets no bit of
/// [`Self::except`], except the tags its arms name.
///
/// A tag that leaves flags of its carrier out (`tag-except`, docs/adr/0100 §1.1)
/// is read with their bits cleared, so no tag of it sets one: its space is the
/// masked domain [`Self::masked`] states. Every other tag leaves nothing out,
/// and [`Self::new`] states its space.
///
/// The set is a function of the tag's bits and the arms' tags alone, so two
/// codecs whose arms hold different bodies under the same tags have the same set,
/// and a value of one is a value of the other. [`UnknownTag::from_unknown`] relies
/// on that fact, which [`Self::includes`] decides.
///
/// A variant that refuses tags (`<sce:refuse>`, docs/adr/0100 §2.3) leaves out
/// of the set every tag a refusal in force covers: [`Self::refusing`] states
/// the rules, each with whether the build that compiles the codec holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TagSpace {
    max: u64,
    except: u64,
    known: &'static [(u64, u64)],
    refused: &'static [(u64, u64, bool)],
}

impl TagSpace {
    /// The tags from 0 to `max` outside `known`, where `known` lists the arms'
    /// tags as runs `(first, last)`: ascending, each at most `max`, and with a
    /// gap between one run and the next. A run that touches the next is one run.
    ///
    /// Panics when `known` breaks that, which in a constant is a compile error.
    pub const fn new(max: u64, known: &'static [(u64, u64)]) -> Self {
        Self::masked(max, 0, known)
    }

    /// The tags from 0 to `max` that set no bit of `except`, outside `known`:
    /// the space of a tag that leaves the flags whose bits are `except` out
    /// (docs/adr/0100 §1.1). `known` lists the arms' tags as runs `(first,
    /// last)`, each of the domain's tags from `first` to `last`: ascending,
    /// each at most `max`, its ends tags of the domain, and with a tag of the
    /// domain between one run and the next. A run that touches the next within
    /// the domain is one run.
    ///
    /// Panics when `known` breaks that, which in a constant is a compile error.
    /// With `except` 0 it is [`Self::new`].
    ///
    /// The domain is part of the set: a header of 8 bits whose tag leaves bit 7
    /// out admits no tag with it set, so its unknown tag converts into one of a
    /// tag that leaves nothing out and names the same arm:
    ///
    /// ```
    /// use sce_forge_runtime::codec::{Admitted, TagSpace, UnknownTag};
    /// #[derive(Clone, Copy)]
    /// struct Masked(u8);
    /// impl UnknownTag for Masked {
    ///     const SPACE: TagSpace = TagSpace::masked(0xFF, 0x80, &[(0x21, 0x21)]);
    ///     fn widened(self) -> u64 { u64::from(self.0) }
    ///     fn from_admitted(tag: u64, _: Admitted) -> Self { Self(tag as u8) }
    /// }
    /// #[derive(Clone, Copy)]
    /// struct Whole(u8);
    /// impl UnknownTag for Whole {
    ///     const SPACE: TagSpace = TagSpace::new(0xFF, &[(0x21, 0x21)]);
    ///     fn widened(self) -> u64 { u64::from(self.0) }
    ///     fn from_admitted(tag: u64, _: Admitted) -> Self { Self(tag as u8) }
    /// }
    /// fn convert(masked: Masked) -> Whole { Whole::from_unknown(masked) }
    /// # fn main() {
    /// #     assert_eq!(convert(Masked(0x05)).0, 0x05);
    /// #     assert!(Masked::SPACE.admits(0x7F) && !Masked::SPACE.admits(0x85));
    /// # }
    /// ```
    ///
    /// and the other way does not build, since the whole tag admits 0x80:
    ///
    /// ```compile_fail,E0080
    /// use sce_forge_runtime::codec::{Admitted, TagSpace, UnknownTag};
    /// #[derive(Clone, Copy)]
    /// struct Masked(u8);
    /// impl UnknownTag for Masked {
    ///     const SPACE: TagSpace = TagSpace::masked(0xFF, 0x80, &[(0x21, 0x21)]);
    ///     fn widened(self) -> u64 { u64::from(self.0) }
    ///     fn from_admitted(tag: u64, _: Admitted) -> Self { Self(tag as u8) }
    /// }
    /// #[derive(Clone, Copy)]
    /// struct Whole(u8);
    /// impl UnknownTag for Whole {
    ///     const SPACE: TagSpace = TagSpace::new(0xFF, &[(0x21, 0x21)]);
    ///     fn widened(self) -> u64 { u64::from(self.0) }
    ///     fn from_admitted(tag: u64, _: Admitted) -> Self { Self(tag as u8) }
    /// }
    /// fn convert(whole: Whole) -> Masked { Masked::from_unknown(whole) }
    /// # fn main() { convert(Whole(0x80)); }
    /// ```
    pub const fn masked(max: u64, except: u64, known: &'static [(u64, u64)]) -> Self {
        let mut i = 0;
        while i < known.len() {
            let (first, last) = known[i];
            assert!(first <= last, "a known run ends before it starts");
            assert!(last <= max, "a known run is past the largest tag");
            assert!(
                first & except == 0 && last & except == 0,
                "a known run starts or ends on a tag that sets an excepted bit"
            );
            if i + 1 < known.len() {
                let next = known[i + 1].0;
                // The least tag of the domain past `last`, which lies before
                // `next` exactly when a tag of the domain parts the two runs.
                let between = last < next
                    && matches!(Self::next_in(except, last + 1), Some(tag) if tag < next);
                assert!(
                    between,
                    "known runs are not ascending with a gap between them"
                );
            }
            i += 1;
        }
        Self {
            max,
            except,
            known,
            refused: &[],
        }
    }

    /// This space less the tags the rules of `refused` in force cover: each
    /// rule `(mask, value, in_force)` covers the tags `t` with
    /// `t & mask == value`, and is in force where `in_force`, which a codec
    /// writes as `true` for a rule that names no feature and as
    /// `cfg!(feature = "...")` for one that names one, so the space is one
    /// constant per build (docs/adr/0100 §2.3).
    #[must_use]
    pub const fn refusing(self, refused: &'static [(u64, u64, bool)]) -> Self {
        Self { refused, ..self }
    }

    /// Whether the rule `(mask, value)` covers `tag`: `tag & mask == value`.
    /// The one test a refusal of a variant is made by, in a decode's match and
    /// in the space of its default arm's tag.
    #[inline(always)]
    pub const fn rule_covers(tag: u64, mask: u64, value: u64) -> bool {
        tag & mask == value
    }

    /// Whether a rule of `refused` in force covers `tag`.
    const fn refused_by(refused: &[(u64, u64, bool)], tag: u64) -> bool {
        let mut i = 0;
        while i < refused.len() {
            let (mask, value, in_force) = refused[i];
            if in_force && Self::rule_covers(tag, mask, value) {
                return true;
            }
            i += 1;
        }
        false
    }

    /// The largest tag the bits hold.
    pub const fn max(&self) -> u64 {
        self.max
    }

    /// The bits no tag of the space sets: those of the flags the tag leaves
    /// out, 0 for a tag that leaves nothing out.
    pub const fn except(&self) -> u64 {
        self.except
    }

    /// Whether a default arm holds `tag`.
    pub const fn admits(&self, tag: u64) -> bool {
        tag <= self.max
            && tag & self.except == 0
            && !Self::covered(self.known, tag, tag)
            && !Self::refused_by(self.refused, tag)
    }

    /// Whether every tag `other` admits is one `self` admits.
    ///
    /// The tags `other` admits are those of its domain (no bit of
    /// `other.except`, at most `other.max`) in the gaps its known runs leave:
    /// from 0 to before its first run, between two runs, and after its last
    /// run up to `other.max`. Each gap is an interval of integers, and the tags
    /// of the domain in it are those from `lo`, the least of them, to `hi`, the
    /// greatest. `self` admits each of them exactly when
    ///
    /// 1. `hi <= self.max`, since `hi` is the greatest of them;
    /// 2. none sets a bit of `self.except`. Numbering the domain of `other` by
    ///    the bits it keeps (the bits of each tag outside `other.except`, packed
    ///    low) is increasing and one to one, so the tags from `lo` to `hi` are
    ///    the numbers from `lo`'s to `hi`'s, every one of them, and a tag sets
    ///    a bit of `self.except` exactly when its number sets the packed place
    ///    of that bit. The least number from `lo`'s on that sets one is found
    ///    directly, and none does exactly when it is past `hi`'s;
    /// 3. none is in a known run of `self`: for each run, the least tag of the
    ///    domain in both it and the gap is past the end of the two.
    ///
    /// Every tag `other` admits is in one gap, so these hold for every gap
    /// exactly when `self` admits every tag `other` admits.
    ///
    /// A space that refuses tags ([`Self::refusing`]) is held to a fourth
    /// condition, sufficient and not necessary: each rule of `self` in force
    /// covers no tag of `other`'s domain, or lies inside a rule of `other`
    /// in force, whose tags `other` does not admit. The gaps are read without
    /// `other`'s rules, which only leave out tags `self` need not admit. So
    /// a conversion this refuses may be one whose every tag `self` admits,
    /// and none it accepts is one with a tag `self` does not.
    pub const fn includes(&self, other: &TagSpace) -> bool {
        let mut r = 0;
        while r < self.refused.len() {
            let (mask, value, in_force) = self.refused[r];
            if in_force && !other.leaves_out(mask, value) {
                return false;
            }
            r += 1;
        }
        let mut start: Option<u64> = Some(0);
        let mut i = 0;
        while i <= other.known.len() {
            let Some(from) = start else {
                return true;
            };
            // The gap before run `i`, or after the last run up to `other.max`.
            let gap = if i < other.known.len() {
                let (first, last) = other.known[i];
                start = last.checked_add(1);
                if first == 0 {
                    None
                } else {
                    Some((from, first - 1))
                }
            } else if from <= other.max {
                Some((from, other.max))
            } else {
                None
            };
            if matches!(gap, Some((a, b)) if a <= b && !self.admits_every(other.except, a, b)) {
                return false;
            }
            i += 1;
        }
        true
    }

    /// Whether this space admits no tag the rule `(mask, value)` covers, by
    /// the fourth condition of [`Self::includes`]: every such tag sets a bit
    /// of [`Self::except`] or is past [`Self::max`], or the rule lies inside
    /// a rule of this space in force, one that reads a part of its mask and
    /// agrees with its value there.
    const fn leaves_out(&self, mask: u64, value: u64) -> bool {
        if value & mask & self.except != 0 || value > self.max {
            return true;
        }
        let mut i = 0;
        while i < self.refused.len() {
            let (outer, outer_value, in_force) = self.refused[i];
            if in_force && outer & mask == outer && value & outer == outer_value {
                return true;
            }
            i += 1;
        }
        false
    }

    /// Whether `self` admits every tag from `a` to `b` that sets no bit of
    /// `except`: the three conditions [`Self::includes`] proves.
    const fn admits_every(&self, except: u64, a: u64, b: u64) -> bool {
        let Some(lo) = Self::next_in(except, a) else {
            return true;
        };
        let hi = Self::prev_in(except, b);
        if lo > hi {
            return true;
        }
        if hi > self.max {
            return false;
        }
        let kept = !except;
        let places = Self::pack(self.except & kept, kept);
        if places != 0 {
            let (from, to) = (Self::pack(lo, kept), Self::pack(hi, kept));
            if Self::least_setting(from, places) <= to {
                return false;
            }
        }
        let mut i = 0;
        while i < self.known.len() {
            let (first, last) = self.known[i];
            let from = if first > lo { first } else { lo };
            let to = if last < hi { last } else { hi };
            if from <= to && matches!(Self::next_in(except, from), Some(tag) if tag <= to) {
                return false;
            }
            i += 1;
        }
        true
    }

    /// The least tag at least `tag` that sets no bit of `except`, or `None`
    /// where every one past it does. Each step clears the highest excepted
    /// bit `tag` sets, with every bit below it, and carries into the bit
    /// above, so it moves up and ends within 64 steps.
    const fn next_in(except: u64, tag: u64) -> Option<u64> {
        let mut tag = tag;
        loop {
            let set = tag & except;
            if set == 0 {
                return Some(tag);
            }
            let high = 63 - set.leading_zeros();
            let below = if high == 63 {
                u64::MAX
            } else {
                (2u64 << high) - 1
            };
            match (tag | below).checked_add(1) {
                Some(next) => tag = next,
                None => return None,
            }
        }
    }

    /// The greatest tag at most `tag` that sets no bit of `except`: `tag`
    /// with the highest excepted bit it sets cleared and every bit below it
    /// that is not excepted set. No bit above it is excepted, so one step.
    const fn prev_in(except: u64, tag: u64) -> u64 {
        let set = tag & except;
        if set == 0 {
            return tag;
        }
        let high = 63 - set.leading_zeros();
        let through = if high == 63 {
            u64::MAX
        } else {
            (2u64 << high) - 1
        };
        let below = (1u64 << high) - 1;
        (tag & !through) | (below & !except)
    }

    /// The bits of `value` at the places `kept` names, packed low in order.
    const fn pack(value: u64, kept: u64) -> u64 {
        let mut out = 0u64;
        let mut place = 0u32;
        let mut bit = 0u32;
        while bit < 64 {
            if (kept >> bit) & 1 == 1 {
                out |= ((value >> bit) & 1) << place;
                place += 1;
            }
            bit += 1;
        }
        out
    }

    /// The least number at least `from` that sets a bit of `places`, which is
    /// not 0: `from` itself where it sets one, and otherwise, for each bit of
    /// `places`, `from` with that bit set and every bit below it cleared,
    /// the least of them. A number past `u64::MAX` is none, read as the
    /// largest.
    const fn least_setting(from: u64, places: u64) -> u64 {
        if from & places != 0 {
            return from;
        }
        let mut least = u64::MAX;
        let mut bit = 0u32;
        while bit < 64 {
            if (places >> bit) & 1 == 1 {
                // `from` does not set this bit, so setting it and clearing those
                // below gives a larger number that keeps `from`'s higher bits.
                let candidate = ((from >> bit) | 1) << bit;
                if candidate < least {
                    least = candidate;
                }
            }
            bit += 1;
        }
        least
    }

    /// Whether one of `runs` holds every tag from `first` to `last`.
    const fn covered(runs: &[(u64, u64)], first: u64, last: u64) -> bool {
        let mut i = 0;
        while i < runs.len() {
            if runs[i].0 <= first && last <= runs[i].1 {
                return true;
            }
            i += 1;
        }
        false
    }
}

/// The proof [`UnknownTag::from_unknown`] hands [`UnknownTag::from_admitted`]
/// that the tag is one the target admits. Only this crate makes one, so no
/// caller outside it can reach `from_admitted` with a tag nobody checked.
#[derive(Debug)]
pub struct Admitted(());

/// A codec's tag for its default arm: a value of its [`TagSpace`]. Generated, one
/// impl for each codec whose variant has a default arm (`{Codec}UnknownTag`).
pub trait UnknownTag: Copy {
    /// The tags a value of this type can be.
    const SPACE: TagSpace;

    /// The tag, widened to `u64`.
    fn widened(self) -> u64;

    /// `tag` as this type. Reached only through [`Self::from_unknown`], whose
    /// [`Admitted`] says `tag` is in [`Self::SPACE`].
    fn from_admitted(tag: u64, proof: Admitted) -> Self;

    /// `other`'s tag as this type, which cannot fail: the build refuses the call
    /// unless this type admits every tag `other`'s type can be.
    ///
    /// Two codecs whose tags have the same bits and whose arms name the same tags
    /// convert both ways; a codec whose arms name only some of another's tags
    /// receives from it and not the other way. The proof is a constant, so the
    /// conversion costs nothing when it runs.
    ///
    /// A target whose arms name fewer of the tags receives:
    ///
    /// ```
    /// use sce_forge_runtime::codec::{Admitted, TagSpace, UnknownTag};
    /// #[derive(Clone, Copy)]
    /// struct Narrow(u8);
    /// impl UnknownTag for Narrow {
    ///     const SPACE: TagSpace = TagSpace::new(3, &[(0, 2)]);
    ///     fn widened(self) -> u64 { u64::from(self.0) }
    ///     fn from_admitted(tag: u64, _: Admitted) -> Self { Self(tag as u8) }
    /// }
    /// #[derive(Clone, Copy)]
    /// struct Wide(u8);
    /// impl UnknownTag for Wide {
    ///     const SPACE: TagSpace = TagSpace::new(3, &[(0, 1)]);
    ///     fn widened(self) -> u64 { u64::from(self.0) }
    ///     fn from_admitted(tag: u64, _: Admitted) -> Self { Self(tag as u8) }
    /// }
    /// // Wide admits 2 and 3, Narrow only 3.
    /// fn convert(narrow: Narrow) -> Wide { Wide::from_unknown(narrow) }
    /// # fn main() { assert_eq!(convert(Narrow(3)).0, 3); }
    /// ```
    ///
    /// and the same pair the other way does not build:
    ///
    /// ```compile_fail,E0080
    /// use sce_forge_runtime::codec::{Admitted, TagSpace, UnknownTag};
    /// #[derive(Clone, Copy)]
    /// struct Narrow(u8);
    /// impl UnknownTag for Narrow {
    ///     const SPACE: TagSpace = TagSpace::new(3, &[(0, 2)]);
    ///     fn widened(self) -> u64 { u64::from(self.0) }
    ///     fn from_admitted(tag: u64, _: Admitted) -> Self { Self(tag as u8) }
    /// }
    /// #[derive(Clone, Copy)]
    /// struct Wide(u8);
    /// impl UnknownTag for Wide {
    ///     const SPACE: TagSpace = TagSpace::new(3, &[(0, 1)]);
    ///     fn widened(self) -> u64 { u64::from(self.0) }
    ///     fn from_admitted(tag: u64, _: Admitted) -> Self { Self(tag as u8) }
    /// }
    /// // Wide admits 2, which Narrow names as an arm's tag.
    /// fn convert(wide: Wide) -> Narrow { Narrow::from_unknown(wide) }
    /// # fn main() { convert(Wide(2)); }
    /// ```
    fn from_unknown<A: UnknownTag>(other: A) -> Self {
        const {
            assert!(
                Self::SPACE.includes(&A::SPACE),
                "the source can hold a tag the target refuses"
            )
        };
        Self::from_admitted(other.widened(), Admitted(()))
    }
}

// ── Heap-backed sink (alloc-only) ────────────────────────────────

#[cfg(feature = "alloc")]
use alloc::vec::Vec;

/// Heap-backed sink over a caller-owned `&mut Vec<u8>`. The vector
/// grows on demand, so `write_bytes` never returns `BufferOverflow` —
/// the implementation is effectively infallible. The natural sink for
/// std / `no_std + alloc` consumers and the engine behind the
/// generated `encode_to_vec()` facade.
#[cfg(feature = "alloc")]
pub struct VecSink<'a> {
    buf: &'a mut Vec<u8>,
    start_len: usize,
}

#[cfg(feature = "alloc")]
impl<'a> VecSink<'a> {
    /// Wrap `buf` for append-only writes. Records the buffer's
    /// current length so `position()` returns the bytes written by
    /// this sink instance (not the absolute Vec length) — codec emit
    /// stays positionally consistent when the destination is shared
    /// with a coalesced-send prefix.
    pub fn new(buf: &'a mut Vec<u8>) -> Self {
        let start_len = buf.len();
        Self { buf, start_len }
    }
}

#[cfg(feature = "alloc")]
impl<'a> SceSink for VecSink<'a> {
    /// The vector grows; an allocation that fails aborts, as `Vec` does.
    type Error = core::convert::Infallible;

    fn write_bytes(&mut self, bytes: &[u8]) -> Result<(), Self::Error> {
        self.buf.extend_from_slice(bytes);
        Ok(())
    }

    fn write_u8(&mut self, b: u8) -> Result<(), Self::Error> {
        self.buf.push(b);
        Ok(())
    }

    fn position(&self) -> usize {
        self.buf.len() - self.start_len
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The crate is `no_std`; its tests run on the host, whose standard library
    // the source-text helpers below read the crate's own text with.
    extern crate std;
    use std::{format, string::String, vec::Vec};

    /// docs/adr/0138, sixth amendment and amendment of 2026-12-25: a refusal is
    /// one byte and so is its absence, so a read's value and its refusal are a
    /// pair of two scalars, answered in registers.
    ///
    /// Turns red where a variant of `CodecError` holds a field.
    #[test]
    fn a_refusal_and_its_absence_are_one_byte() {
        assert_eq!(
            (
                core::mem::size_of::<CodecError>(),
                core::mem::size_of::<Option<CodecError>>()
            ),
            (1, 1),
            "a variant of CodecError holds a field, so a read's value and its refusal are no pair \
             of two scalars, answered in registers (docs/adr/0138, sixth amendment): keep what the \
             refusal says besides where the frame was read from, as SceCursor::refused_rule is"
        );
    }

    /// The read of a ZInt with nine bytes after it and the loop over a tail
    /// agree on every length, every placement of the flags and the last byte.
    #[test]
    fn a_zint_read_whole_answers_as_the_loop_does() {
        for len in 1..=ZINT_MAX_BYTES {
            for fill in [0x00u8, 0x55, 0x7F] {
                let mut bytes = [0u8; ZINT_MAX_BYTES];
                for (i, b) in bytes.iter_mut().enumerate() {
                    *b = if i + 1 < len {
                        fill | 0x80
                    } else if i + 1 == len {
                        fill
                    } else {
                        0xFF
                    };
                }
                if len == ZINT_MAX_BYTES {
                    bytes[ZINT_MAX_BYTES - 1] = 0xFF;
                }
                let whole = decode_zint_whole(&bytes);
                assert_eq!(Some(whole), decode_zint(&bytes), "len {len} fill {fill:#x}");
                assert_eq!(whole.1, len, "len {len} fill {fill:#x}");
            }
        }
    }

    /// What [`reference_read`] reads at the start of `input`, as a decode
    /// answers it: the value and the bytes it took, or `None` where the input
    /// ends inside the chain.
    fn reference_decode(input: &[u8]) -> Option<(u64, usize)> {
        match reference_read(input, 64) {
            (Ok(value), left) => Some((value, input.len() - left)),
            (Err(_), _) => None,
        }
    }

    /// Both forms of the decode, the loop of the small form and the unrolled
    /// one of the fast form, whichever the build asks for, answer as the
    /// reference on every input: every ZInt of every length cut at every byte
    /// and followed by nothing, a byte, or nine flagged bytes, and every input of
    /// one or two bytes alone and before nine flagged ones.
    #[test]
    fn both_forms_of_the_decode_answer_as_the_reference() {
        let mut inputs: Vec<Vec<u8>> = Vec::new();
        for value in zint_values() {
            for len in shortest_zint_len(value)..=9 {
                let wire = zint_of_len(value, len);
                for cut in 0..=len {
                    inputs.push(wire[..cut].to_vec());
                }
                for trailer in [&[0x00u8][..], &[0xFF; 9][..]] {
                    let mut input = wire[..len].to_vec();
                    input.extend_from_slice(trailer);
                    inputs.push(input);
                }
            }
        }
        for first in 0..=u8::MAX {
            inputs.push(std::vec![first]);
            for second in 0..=u8::MAX {
                inputs.push(std::vec![first, second]);
                let mut long = std::vec![0xFFu8; 11];
                long[0] = first;
                long[1] = second;
                inputs.push(long);
            }
        }
        for input in &inputs {
            let want = reference_decode(input);
            assert_eq!(decode_zint(input), want, "loop on {input:02x?}");
            assert_eq!(
                decode_zint_unrolled(input),
                want,
                "unrolled on {input:02x?}"
            );
        }
    }

    #[test]
    fn empty_cursor_reports_zero_remaining() {
        let c = SceCursor::new(&[]);
        assert_eq!(c.remaining(), 0);
        assert_eq!(c.peek_slice(1), Err(CodecError::NeedMoreBytes));
    }

    #[test]
    fn peek_does_not_advance() {
        let buf = [1, 2, 3, 4];
        let c = SceCursor::new(&buf);
        assert_eq!(c.peek_slice(2), Ok(&buf[..2]));
        assert_eq!(c.peek_slice(2), Ok(&buf[..2]));
        assert_eq!(c.remaining(), 4);
    }

    #[test]
    fn peek_truncated_returns_need_more() {
        let buf = [1, 2];
        let c = SceCursor::new(&buf);
        assert_eq!(c.peek_slice(3), Err(CodecError::NeedMoreBytes));
    }

    /// A count no tail holds is the refusal, at every offset, the end of the
    /// input included: the read of the tail's first `n` bytes has no sum of
    /// the offset and the count to overflow.
    #[test]
    fn a_peek_of_more_than_any_tail_needs_more_bytes() {
        let buf = [1, 2, 3];
        for start in 0..=buf.len() {
            let mut c = SceCursor::new(&buf);
            c.advance(start).unwrap();
            assert_eq!(c.peek_slice(usize::MAX), Err(CodecError::NeedMoreBytes));
            assert_eq!(
                c.peek_slice(buf.len() - start + 1),
                Err(CodecError::NeedMoreBytes)
            );
            assert_eq!(c.peek_slice(buf.len() - start), Ok(&buf[start..]));
        }
    }

    #[test]
    fn advance_then_peek_uses_new_offset() {
        let buf = [1, 2, 3, 4];
        let mut c = SceCursor::new(&buf);
        c.advance(2).unwrap();
        assert_eq!(c.remaining(), 2);
        assert_eq!(c.peek_slice(2), Ok(&buf[2..]));
    }

    #[test]
    fn advance_past_end_errors() {
        let buf = [1, 2];
        let mut c = SceCursor::new(&buf);
        assert_eq!(c.advance(3), Err(CodecError::NeedMoreBytes));
    }

    #[test]
    fn a_peeked_array_is_the_peeked_slice_at_every_offset_and_count() {
        let buf = [10, 20, 30, 40];
        for start in 0..=buf.len() {
            let mut c = SceCursor::new(&buf);
            c.advance(start).unwrap();
            let left = buf.len() - start;
            assert_eq!(c.peek_array::<0>().map(|a| &a[..]), c.peek_slice(0));
            assert_eq!(c.peek_array::<1>().map(|a| &a[..]), c.peek_slice(1));
            assert_eq!(c.peek_array::<2>().map(|a| &a[..]), c.peek_slice(2));
            assert_eq!(c.peek_array::<4>().map(|a| &a[..]), c.peek_slice(4));
            assert_eq!(c.peek_array::<5>(), Err(CodecError::NeedMoreBytes));
            assert_eq!(c.peek_array::<1>().is_ok(), left >= 1, "offset {start}");
            assert_eq!(c.remaining(), left, "a peek does not advance");
        }
    }

    #[test]
    fn a_peeked_array_is_the_next_bytes_and_one_past_the_tail_needs_more() {
        let buf = [1, 2, 3];
        let mut c = SceCursor::new(&buf);
        c.advance(1).unwrap();
        assert_eq!(c.peek_array::<2>(), Ok(&[2, 3]));
        assert_eq!(c.peek_array::<3>(), Err(CodecError::NeedMoreBytes));
        assert_eq!(
            SceCursor::new(&[]).peek_array::<1>(),
            Err(CodecError::NeedMoreBytes)
        );
    }

    #[test]
    fn a_peeked_byte_is_the_next_byte_and_the_end_needs_more() {
        let buf = [7, 9];
        let mut c = SceCursor::new(&buf);
        assert_eq!(c.peek_u8(), Ok(7));
        assert_eq!(c.peek_u8(), Ok(7), "a peek does not advance");
        c.advance(1).unwrap();
        assert_eq!(c.peek_u8(), Ok(9));
        c.advance(1).unwrap();
        assert_eq!(c.peek_u8(), Err(CodecError::NeedMoreBytes));
        assert_eq!(
            SceCursor::new(&[]).peek_u8(),
            Err(CodecError::NeedMoreBytes)
        );
    }

    // ── VLE round-trip oracle vectors (Zenoh ZInt) ───────────────

    #[test]
    fn vle_u64_zero_is_one_byte() {
        let mut c = SceCursor::new(&[0x00]);
        assert_eq!(c.read_vle_u64(), Ok(0));
        assert_eq!(c.remaining(), 0);
    }

    #[test]
    fn vle_u64_127_is_one_byte() {
        let mut c = SceCursor::new(&[0x7F]);
        assert_eq!(c.read_vle_u64(), Ok(127));
    }

    #[test]
    fn vle_u64_128_is_two_bytes() {
        let mut c = SceCursor::new(&[0x80, 0x01]);
        assert_eq!(c.read_vle_u64(), Ok(128));
    }

    #[test]
    fn vle_u64_max_is_nine_bytes() {
        // u64::MAX: eight flagged bytes of seven ones, then a ninth of eight,
        // whose high bit is data and not a flag: the byte after it is not
        // read.
        let buf = [0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x01];
        let mut c = SceCursor::new(&buf);
        assert_eq!(c.read_vle_u64(), Ok(u64::MAX));
        assert_eq!(c.remaining(), 1);
    }

    #[test]
    fn vle_u16_overflow_on_third_byte_with_high_payload() {
        // 0x3FFF | 0x04 << 14 = 0x13FFF, past u16::MAX.
        let buf = [0xFF, 0xFF, 0x04];
        let mut c = SceCursor::new(&buf);
        assert_eq!(c.read_vle_u16(), Err(CodecError::VleWidthOverflow));
    }

    #[test]
    fn vle_u16_overflow_on_a_value_past_its_width() {
        // A fourth byte is read as the ZInt goes on: 0x3FFFFF, past u16::MAX.
        let buf = [0xFF, 0xFF, 0xFF, 0x01];
        let mut c = SceCursor::new(&buf);
        assert_eq!(c.read_vle_u16(), Err(CodecError::VleWidthOverflow));
    }

    // ── The wire is a ZInt64 at every width; the type bounds the value ──

    #[test]
    fn a_narrow_vle_reads_a_padded_encoding_of_a_value_it_holds() {
        // 1 in four bytes: upstream Zenoh reads it, and so does a u16 field.
        let mut c = SceCursor::new(&[0x81, 0x80, 0x80, 0x00]);
        assert_eq!(c.read_vle_u16(), Ok(1));
        assert_eq!(c.remaining(), 0);
        // 1 in nine bytes, the longest a ZInt is, for each width.
        let nine = [0x81, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x00];
        assert_eq!(SceCursor::new(&nine).read_vle_u16(), Ok(1));
        assert_eq!(SceCursor::new(&nine).read_vle_u32(), Ok(1));
        assert_eq!(SceCursor::new(&nine).read_vle_u64(), Ok(1));
    }

    #[test]
    fn a_u16_vle_reads_each_encoding_of_its_boundary_values_alike() {
        let cases: [(&[u8], u16); 6] = [
            (&[0xFF, 0x7F], 0x3FFF),
            (&[0xFF, 0xFF, 0x80, 0x00], 0x3FFF),
            (&[0x80, 0x80, 0x01], 0x4000),
            (&[0x80, 0x80, 0x81, 0x80, 0x00], 0x4000),
            (&[0xFF, 0xFF, 0x03], 0xFFFF),
            (
                &[0xFF, 0xFF, 0x83, 0x80, 0x80, 0x80, 0x80, 0x80, 0x00],
                0xFFFF,
            ),
        ];
        for (wire, value) in cases {
            let mut c = SceCursor::new(wire);
            assert_eq!(c.read_vle_u16(), Ok(value), "{wire:02x?}");
            assert_eq!(c.remaining(), 0, "{wire:02x?} left bytes unread");
        }
    }

    #[test]
    fn a_narrow_vle_refuses_the_first_value_past_its_width() {
        // 65536 = 2^16, three bytes.
        assert_eq!(
            SceCursor::new(&[0x80, 0x80, 0x04]).read_vle_u16(),
            Err(CodecError::VleWidthOverflow)
        );
        // 2^32, five bytes.
        assert_eq!(
            SceCursor::new(&[0x80, 0x80, 0x80, 0x80, 0x10]).read_vle_u32(),
            Err(CodecError::VleWidthOverflow)
        );
        // u32::MAX is held, in five bytes and padded to nine.
        assert_eq!(
            SceCursor::new(&[0xFF, 0xFF, 0xFF, 0xFF, 0x0F]).read_vle_u32(),
            Ok(u32::MAX)
        );
        assert_eq!(
            SceCursor::new(&[0xFF, 0xFF, 0xFF, 0xFF, 0x8F, 0x80, 0x80, 0x80, 0x00]).read_vle_u32(),
            Ok(u32::MAX)
        );
        // A ninth byte with its high bit set is data at every width: past
        // u32::MAX here, and not a flag that asks for a tenth byte.
        let high = [0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80];
        assert_eq!(
            SceCursor::new(&high).read_vle_u32(),
            Err(CodecError::VleWidthOverflow)
        );
        assert_eq!(SceCursor::new(&high).read_vle_u64(), Ok(1 << 63));
    }

    #[test]
    fn a_vle_the_buffer_ends_inside_needs_more_bytes_at_every_width() {
        let short = [0x81, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80];
        assert_eq!(
            SceCursor::new(&short).read_vle_u16(),
            Err(CodecError::NeedMoreBytes)
        );
        assert_eq!(
            SceCursor::new(&short).read_vle_u32(),
            Err(CodecError::NeedMoreBytes)
        );
        assert_eq!(
            SceCursor::new(&short).read_vle_u64(),
            Err(CodecError::NeedMoreBytes)
        );
    }

    #[test]
    fn vle_truncated_returns_need_more() {
        // Continuation set but no next byte.
        let buf = [0x80];
        let mut c = SceCursor::new(&buf);
        assert_eq!(c.read_vle_u32(), Err(CodecError::NeedMoreBytes));
    }

    // ── The ZInt read held to a reference decode ─────────────────

    /// A ZInt read the plain way, one byte at a time as the encoding is
    /// written, then held to `max_bits`: the result and the bytes left after
    /// the read, as every reader of the cursor must give them. An input that
    /// ends inside the chain leaves no byte; a value past the width leaves the
    /// bytes after its ZInt.
    fn reference_read(input: &[u8], max_bits: u32) -> (Result<u64, CodecError>, usize) {
        let mut value: u64 = 0;
        let mut taken = 0;
        loop {
            let Some(&b) = input.get(taken) else {
                return (Err(CodecError::NeedMoreBytes), 0);
            };
            taken += 1;
            if taken == 9 {
                value |= u64::from(b) << 56;
                break;
            }
            value |= u64::from(b & 0x7F) << (7 * (taken - 1));
            if (b & 0x80) == 0 {
                break;
            }
        }
        let left = input.len() - taken;
        if max_bits < 64 && value >> max_bits != 0 {
            (Err(CodecError::VleWidthOverflow), left)
        } else {
            (Ok(value), left)
        }
    }

    /// The bytes of the shortest ZInt of `value`.
    fn shortest_zint_len(value: u64) -> usize {
        (1..9).find(|&len| value >> (7 * len) == 0).unwrap_or(9)
    }

    /// `value` as a ZInt of exactly `len` bytes, at least its shortest, in
    /// the first `len` bytes of the array: the groups past the shortest
    /// encoding are flagged zero groups ended by a zero byte.
    fn zint_of_len(value: u64, len: usize) -> [u8; 9] {
        assert!((shortest_zint_len(value)..=9).contains(&len));
        let mut wire = [0u8; 9];
        for (i, byte) in wire.iter_mut().enumerate().take(len) {
            *byte = if i == 8 {
                (value >> 56) as u8
            } else {
                let group = ((value >> (7 * i)) & 0x7F) as u8;
                if i + 1 < len {
                    group | 0x80
                } else {
                    group
                }
            };
        }
        wire
    }

    /// Every one-byte value, `2^(7k) - 1` and `2^(7k)` for each count `k`
    /// of 7-bit groups, the bounds of each width and the first values past
    /// them, and `u64::MAX`.
    fn zint_values() -> impl Iterator<Item = u64> {
        let groups = (1..=9u32).flat_map(|k| {
            let p = 1u64 << (7 * k);
            [p - 1, p]
        });
        (0..=255u64).chain(groups).chain([
            u64::from(u16::MAX),
            u64::from(u16::MAX) + 1,
            u64::from(u32::MAX),
            u64::from(u32::MAX) + 1,
            u64::MAX,
        ])
    }

    /// Read `input` from `offset` at each width, through the cursor's public
    /// reads, through its one out-of-line read, through the shared body alone
    /// and through the frame reader, and hold the result and the bytes left
    /// after it to [`reference_read`]: every reader of a ZInt is one call of
    /// one body (docs/adr/0138), and each answers what the reference answers.
    fn assert_reads_as_reference(input: &[u8], offset: usize) {
        let tail = &input[offset..];
        for bits in [16u32, 32, 64] {
            let want = reference_read(tail, bits);
            let mut public = SceCursor::new(input);
            public.advance(offset).unwrap();
            let got = match bits {
                16 => public.read_vle_u16().map(u64::from),
                32 => public.read_vle_u32().map(u64::from),
                _ => public.read_vle_u64(),
            };
            assert_eq!(
                (got, public.remaining()),
                want,
                "{bits}-bit read of {tail:02x?}"
            );
            let mut shared = SceCursor::new(input);
            shared.advance(offset).unwrap();
            let got = vle_answer(shared.read_vle_inner(bits));
            assert_eq!(
                (got, shared.remaining()),
                want,
                "cursor's {bits}-bit read on {tail:02x?}"
            );
            // The out-of-line read answers every length alone, a short one
            // included: what the small form and a short tail hand it.
            let mut long = SceCursor::new(input);
            long.advance(offset).unwrap();
            let got = vle_answer(long.read_vle_long(bits));
            assert_eq!(
                (got, long.remaining()),
                want,
                "cursor's out-of-line {bits}-bit read on {tail:02x?}"
            );
            let (got, at) = read_zint(input, offset, bits);
            assert_eq!(
                (got, input.len() - at),
                want,
                "shared {bits}-bit body on {tail:02x?}"
            );
            // The frame reader answers zero for a refusal, records it, and
            // ends its input; a value it reads is consumed as the cursor
            // consumes it.
            let mut reader = SceReader::new(tail);
            let got = match bits {
                16 => u64::from(reader.read_vle_u16()),
                32 => u64::from(reader.read_vle_u32()),
                _ => reader.read_vle_u64(),
            };
            let expected = match want.0 {
                Ok(value) => (value, Ok(()), tail.len() - want.1),
                Err(refused) => (0, Err(refused), tail.len()),
            };
            assert_eq!(
                (got, reader.verdict(), reader.position()),
                expected,
                "reader's {bits}-bit read on {tail:02x?}"
            );
        }
    }

    #[test]
    fn a_zint_reads_as_the_reference_at_every_length_width_and_tail() {
        // After the ZInt: nothing, one byte, and nine flagged bytes, so the
        // read starts both with fewer than nine bytes left and with nine or
        // more, and a byte after the ZInt is never taken into it.
        let trailers: [&[u8]; 3] = [&[], &[0x00], &[0xFF; 9]];
        for value in zint_values() {
            for len in shortest_zint_len(value)..=9 {
                let wire = zint_of_len(value, len);
                for trailer in trailers {
                    for offset in [0, 3] {
                        let mut buf = [0xAAu8; 21];
                        let end = offset + len + trailer.len();
                        buf[offset..offset + len].copy_from_slice(&wire[..len]);
                        buf[offset + len..end].copy_from_slice(trailer);
                        let input = &buf[..end];
                        assert_eq!(
                            reference_read(&input[offset..], 64),
                            (Ok(value), trailer.len()),
                            "the reference misreads {value:#x} in {len} bytes"
                        );
                        assert_reads_as_reference(input, offset);
                    }
                }
            }
        }
    }

    #[test]
    fn a_zint_cut_short_needs_more_bytes_at_every_cut_and_width() {
        for value in zint_values() {
            for len in shortest_zint_len(value)..=9 {
                let wire = zint_of_len(value, len);
                for cut in 0..len {
                    for offset in [0, 3] {
                        let mut buf = [0xAAu8; 12];
                        buf[offset..offset + cut].copy_from_slice(&wire[..cut]);
                        let input = &buf[..offset + cut];
                        assert_eq!(
                            reference_read(&input[offset..], 64),
                            (Err(CodecError::NeedMoreBytes), 0)
                        );
                        assert_reads_as_reference(input, offset);
                    }
                }
            }
        }
    }

    #[test]
    fn every_input_of_one_or_two_bytes_reads_as_the_reference() {
        for first in 0..=u8::MAX {
            assert_reads_as_reference(&[first], 0);
            for second in 0..=u8::MAX {
                assert_reads_as_reference(&[first, second], 0);
                let mut long = [0xFFu8; 11];
                long[0] = first;
                long[1] = second;
                assert_reads_as_reference(&long, 0);
            }
        }
    }

    #[test]
    fn every_placement_of_the_flags_in_nine_bytes_reads_as_the_reference() {
        // Each of the 512 ways to flag nine bytes, over data bits that differ
        // byte to byte, cut at every length and followed by nine more bytes.
        for flags in 0..(1u32 << 9) {
            let mut buf = [0xFFu8; 18];
            for (i, byte) in buf.iter_mut().enumerate().take(9) {
                let data = (0x35 + 11 * i as u8) & 0x7F;
                *byte = if flags & (1 << i) != 0 {
                    data | 0x80
                } else {
                    data
                };
            }
            for end in 0..=buf.len() {
                assert_reads_as_reference(&buf[..end], 0);
            }
        }
    }

    #[test]
    fn a_failed_zint_read_leaves_the_cursor_where_the_chain_stopped() {
        // Cut short: every byte left was a flagged byte of the chain, and the
        // cursor is at the end of the input.
        let mut c = SceCursor::new(&[0x01, 0x80, 0x80]);
        c.advance(1).unwrap();
        assert_eq!(c.read_vle_u64(), Err(CodecError::NeedMoreBytes));
        assert_eq!(c.remaining(), 0);
        let mut c = SceCursor::new(&[]);
        assert_eq!(c.read_vle_u16(), Err(CodecError::NeedMoreBytes));
        assert_eq!(c.remaining(), 0);
        // Past its width: the ZInt was whole and the cursor is past it, both
        // with fewer than nine bytes left at the read and with nine or more.
        let mut c = SceCursor::new(&[0x80, 0x80, 0x04, 0x7F]);
        assert_eq!(c.read_vle_u16(), Err(CodecError::VleWidthOverflow));
        assert_eq!(c.remaining(), 1);
        let mut long = [0x7Fu8; 12];
        long[..5].copy_from_slice(&[0x80, 0x80, 0x80, 0x80, 0x10]);
        let mut c = SceCursor::new(&long);
        assert_eq!(c.read_vle_u32(), Err(CodecError::VleWidthOverflow));
        assert_eq!(c.remaining(), 7);
    }

    // ── Where a ZInt is read and a VLE encoded (docs/adr/0138) ─────

    /// The part of a source file of this crate the compiler builds into the
    /// library: the text before its unit tests.
    fn built(source: &str) -> &str {
        source
            .split("\n#[cfg(test)]\nmod tests {")
            .next()
            .unwrap_or(source)
    }

    /// The text of `source` from `start` to the first `end` after it.
    fn region<'s>(source: &'s str, start: &str, end: &str) -> &'s str {
        let from = source
            .find(start)
            .unwrap_or_else(|| panic!("`{start}` is in the source"));
        let rest = &source[from..];
        let to = rest
            .find(end)
            .unwrap_or_else(|| panic!("`{end}` follows `{start}`"));
        &rest[..to]
    }

    /// The attributes and the text of the function `name` declared in
    /// `text`: the `#[..]` lines among the comments above its signature, and
    /// its lines from the signature to the brace that closes it at the
    /// signature's indentation.
    fn function(text: &str, name: &str) -> (String, String) {
        let lines: Vec<&str> = text.lines().collect();
        let plain = format!("fn {name}(");
        let generic = format!("fn {name}<");
        let at = lines
            .iter()
            .position(|l| l.contains(&plain) || l.contains(&generic))
            .unwrap_or_else(|| panic!("`fn {name}` is declared"));
        let attrs: Vec<&str> = lines[..at]
            .iter()
            .rev()
            .copied()
            .map(str::trim)
            .take_while(|l| l.starts_with("#[") || l.starts_with("//"))
            .filter(|l| l.starts_with("#["))
            .collect();
        let indent = lines[at].len() - lines[at].trim_start().len();
        let close = format!("{}}}", " ".repeat(indent));
        let end = lines[at..]
            .iter()
            .position(|l| *l == close)
            .unwrap_or_else(|| panic!("`fn {name}` is closed"));
        (attrs.join("\n"), lines[at..=at + end].join("\n"))
    }

    #[test]
    fn every_zint_is_read_in_place_or_by_one_call_of_the_one_read() {
        let codec = built(include_str!("codec.rs"));
        let reader = built(include_str!("reader.rs"));
        // The one decode of every ZInt is written once and held inside the one
        // out-of-line ZInt read of the program, so no tuple is answered through
        // memory and the program holds one copy of it (docs/adr/0138, fourth
        // and fifth amendments).
        let (attrs, body) = function(codec, "read_zint");
        assert!(
            attrs.contains("#[inline(always)]") && !attrs.contains("#[cold]"),
            "read_zint is held inside the one ZInt read: {attrs}"
        );
        // One decode for each form the build may ask for, chosen by the one
        // constant, and the width held after it (docs/adr/0138, amendment of
        // 2026-12-13).
        assert!(
            body.contains("if FOR_SIZE {\n        decode_zint(tail)\n    } else {\n        decode_zint_unrolled(tail)\n    };"),
            "read_zint decodes by the one decode of the build's form:\n{body}"
        );
        assert_eq!(
            codec.matches("decode_zint_whole(").count(),
            2,
            "the unrolled decode is declared and called once"
        );
        for decode in ["decode_zint", "decode_zint_unrolled", "decode_zint_whole"] {
            let (attrs, _) = function(codec, decode);
            assert!(
                attrs.contains("#[inline(always)]"),
                "{decode} is held in read_zint: {attrs}"
            );
        }
        let (attrs, _) = function(codec, "read_zint_short");
        assert!(
            attrs.contains("#[inline(always)]"),
            "a short ZInt is answered in place by each read: {attrs}"
        );
        let cursor = region(codec, "impl<'a> SceCursor<'a> {", "\n}\n");
        let frame = region(reader, "impl<'a> SceReader<'a> {", "\n}\n");
        // A field's ZInt read is one call, whatever the ZInt's length: of the
        // reader's shared read, which answers a short ZInt before the decode,
        // in the fast form, and of its long read in the small one
        // (docs/adr/0138, amendment of 2026-12-26).
        for (owner, methods) in [("cursor", cursor), ("reader", frame)] {
            let (attrs, body) = function(methods, "read_vle_inner");
            assert!(
                attrs.contains("#[inline(always)]"),
                "the {owner}'s ZInt read is the call its form makes: {attrs}"
            );
            assert!(
                body.contains("if FOR_SIZE {\n            self.read_vle_long(max_bits)\n        } else {\n            self.read_vle_shared(max_bits)\n        }")
                    && !body.contains("read_zint")
                    && !body.contains("read_vle_held"),
                "a field of the {owner} holds a call and no part of the read:\n{body}"
            );
            let (attrs, _) = function(methods, "read_vle_shared");
            assert!(
                attrs.contains("#[inline(never)]") && !attrs.contains("#[cold]"),
                "the {owner}'s shared ZInt read is out of line and not cold: {attrs}"
            );
        }
        let (_, shared) = function(cursor, "read_vle_shared");
        assert!(
            shared.contains("if let Some(value) = read_zint_short(&mut self.rest) {")
                && shared.contains("self.read_vle_long(max_bits)")
                && !shared.contains("read_zint("),
            "the cursor's shared read answers a short ZInt and calls the decode:\n{shared}"
        );
        let (_, shared) = function(frame, "read_vle_shared");
        assert!(
            shared.contains("self.read_vle_held(max_bits)")
                && !shared.contains("read_zint")
                && !shared.contains("self.read_vle_long("),
            "the reader's shared read is the held read, once:\n{shared}"
        );
        // The cursor's long read is the one ZInt read of the program that runs
        // the decode, out of line and not cold: the frame's sequence number, a
        // ZInt of four or five bytes, is answered there.
        let (attrs, shared) = function(cursor, "read_vle_long");
        assert!(
            attrs.contains("#[inline(never)]") && !attrs.contains("#[cold]"),
            "the one ZInt read is out of line and not cold: {attrs}"
        );
        assert!(
            shared.contains("read_zint(self.rest, 0, max_bits)")
                && !shared.contains("read_zint_short("),
            "the one ZInt read runs the decode and nothing before it:\n{shared}"
        );
        // The frame reader's long read, out of line, calls the cursor's and
        // holds no decode.
        let (attrs, body) = function(frame, "read_vle_long");
        assert!(
            attrs.contains("#[inline(never)]") && !attrs.contains("#[cold]"),
            "the reader's long ZInt read is out of line and not cold: {attrs}"
        );
        assert!(
            body.contains("self.place.read_vle_long(max_bits)")
                && !body.contains("read_zint_short(")
                && !body.contains("read_zint("),
            "the reader's long ZInt read calls the one read:\n{body}"
        );
        // The reads a body on the build's hot path holds answer a short ZInt in
        // place and call the reader's read for a longer one (docs/adr/0140).
        let (held_attrs, held) = function(frame, "read_vle_held");
        assert!(
            held_attrs.contains("#[inline(always)]"),
            "the reader's held read is held in place: {held_attrs}"
        );
        assert!(
            held.contains("read_zint_short(")
                && held.contains("self.read_vle_long(max_bits)")
                && !held.contains("place.read_vle_")
                && !held.contains("self.fail("),
            "the held read holds the short answer and calls for the rest:\n{held}"
        );
        for width in [
            "read_vle_u16_inline",
            "read_vle_u32_inline",
            "read_vle_u64_inline",
        ] {
            let (attrs, body) = function(frame, width);
            assert!(
                attrs.contains("#[inline(always)]"),
                "the reader's {width} is held in place: {attrs}"
            );
            assert!(
                body.contains("self.read_vle_held("),
                "the reader's {width} is the held read:\n{body}"
            );
        }
        // The cursor's one read held in place answers a short ZInt there and
        // calls the one decode for a longer one, and no read of a field is it
        // (docs/adr/0140, amendment of 2026-12-28).
        let (attrs, body) = function(cursor, "read_vle_u64_inline");
        assert!(
            attrs.contains("#[inline(always)]"),
            "the cursor's held read is held in place: {attrs}"
        );
        assert!(
            body.contains("read_zint_short(&mut self.rest)")
                && body.contains("self.read_vle_long(64)")
                && !body.contains("read_vle_shared(")
                && !body.contains("read_zint("),
            "the cursor's held read holds the short answer and calls for the rest:\n{body}"
        );
        for (owner, methods) in [("cursor", cursor), ("reader", frame)] {
            for width in ["read_vle_u16", "read_vle_u32", "read_vle_u64"] {
                let (attrs, body) = function(methods, width);
                assert!(
                    !attrs.contains("inline(always)"),
                    "the {owner}'s {width} asks for no copy at each field: {attrs}"
                );
                assert!(
                    body.contains("self.read_vle_inner(")
                        && !body.contains("match")
                        && !body.contains("if "),
                    "the {owner}'s {width} is a call of its one read:\n{body}"
                );
            }
        }
    }

    /// The four examples of RFC 9000 Appendix A.1, each of its own length, and
    /// the two-byte encoding of 37 the appendix gives beside its one-byte one.
    const QUIC_VECTORS: [(&[u8], u64); 4] = [
        (
            &[0xC2, 0x19, 0x7C, 0x5E, 0xFF, 0x14, 0xE8, 0x8C],
            151_288_809_941_952_652,
        ),
        (&[0x9D, 0x7F, 0x3E, 0x7D], 494_878_333),
        (&[0x7B, 0xBD], 15_293),
        (&[0x25], 37),
    ];

    #[test]
    fn a_quic_varint_reads_and_writes_the_vectors_of_rfc_9000() {
        for (wire, value) in QUIC_VECTORS {
            let mut cursor = SceCursor::new(wire);
            assert_eq!(cursor.read_quic_varint_u64(), Ok(value), "{wire:02x?}");
            assert_eq!(cursor.remaining(), 0, "{wire:02x?}");
            let mut out = [0u8; QUIC_VARINT_MAX_BYTES];
            assert_eq!(encode_quic_varint(value, &mut out), wire, "{value}");
            assert_eq!(quic_varint_len(value), wire.len(), "{value}");
            let mut room = [0u8; QUIC_VARINT_MAX_BYTES];
            let mut sink = SliceSink::new(&mut room);
            sink.write_quic_varint_u64(value)
                .expect("eight bytes hold it");
            assert_eq!(sink.into_written(), wire, "{value}");
            let mut counted = CountSink::new();
            let Ok(()) = counted.write_quic_varint_u64(value);
            assert_eq!(counted.len(), wire.len(), "{value}");
        }
        // A longer encoding of 37 than it needs is read as 37 at every width,
        // and 37 is written in the one byte that is its shortest.
        let padded = [0x40u8, 0x25];
        assert_eq!(SceCursor::new(&padded).read_quic_varint_u8(), Ok(37));
        assert_eq!(SceCursor::new(&padded).read_quic_varint_u16(), Ok(37));
        assert_eq!(SceCursor::new(&padded).read_quic_varint_u32(), Ok(37));
        assert_eq!(SceCursor::new(&padded).read_quic_varint_u64(), Ok(37));
        let mut room = [0u8; QUIC_VARINT_MAX_BYTES];
        let mut sink = SliceSink::new(&mut room);
        sink.write_quic_varint_u8(37).expect("a byte holds it");
        assert_eq!(sink.into_written(), &[0x25u8][..]);
    }

    #[test]
    fn a_quic_varint_the_input_ends_inside_needs_more_bytes_at_every_cut() {
        for (wire, _) in QUIC_VECTORS {
            for cut in 0..wire.len() {
                let bytes = &wire[..cut];
                for bits in [8u32, 16, 32, 64] {
                    let mut cursor = SceCursor::new(bytes);
                    assert_eq!(
                        vle_answer(cursor.read_quic_varint_inner(bits)),
                        Err(CodecError::NeedMoreBytes),
                        "{bytes:02x?} at {bits}"
                    );
                    assert_eq!(cursor.remaining(), 0, "{bytes:02x?} at {bits}");
                }
            }
        }
    }

    #[test]
    fn a_quic_varint_past_its_width_is_refused_and_read_past() {
        // The first value past each narrow width, in the shortest encoding
        // that holds it, then a byte the read leaves.
        let past: [(&[u8], u32); 3] = [
            (&[0x41, 0x00, 0xAA], 8),
            (&[0x80, 0x01, 0x00, 0x00, 0xAA], 16),
            (&[0xC0, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0xAA], 32),
        ];
        for (bytes, bits) in past {
            let mut cursor = SceCursor::new(bytes);
            let read = match bits {
                8 => cursor.read_quic_varint_u8().map(u64::from),
                16 => cursor.read_quic_varint_u16().map(u64::from),
                _ => cursor.read_quic_varint_u32().map(u64::from),
            };
            assert_eq!(read, Err(CodecError::VleWidthOverflow), "{bytes:02x?}");
            assert_eq!(cursor.remaining(), 1, "{bytes:02x?}");
            // The value itself fits the next width.
            assert!(SceCursor::new(bytes).read_quic_varint_u64().is_ok());
        }
        // The largest value of each width is read.
        let widest: [(&[u8], u32, u64); 3] = [
            (&[0x40, 0xFF], 8, 0xFF),
            (&[0x80, 0x00, 0xFF, 0xFF], 16, 0xFFFF),
            (
                &[0xC0, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF],
                32,
                0xFFFF_FFFF,
            ),
        ];
        for (bytes, bits, value) in widest {
            let mut cursor = SceCursor::new(bytes);
            assert_eq!(
                vle_answer(cursor.read_quic_varint_inner(bits)),
                Ok(value),
                "{bytes:02x?}"
            );
        }
    }

    #[test]
    fn a_64_bit_quic_varint_past_62_bits_has_no_encoding() {
        assert_eq!(QUIC_VARINT_MAX, (1u64 << 62) - 1);
        assert_eq!(quic_varint_of(QUIC_VARINT_MAX), Some(QUIC_VARINT_MAX));
        assert_eq!(quic_varint_of(1 << 62), None);
        assert_eq!(quic_varint_of(u64::MAX), None);
        // The largest value is eight bytes, every bit of them set.
        let mut out = [0u8; QUIC_VARINT_MAX_BYTES];
        assert_eq!(
            encode_quic_varint(QUIC_VARINT_MAX, &mut out),
            &[0xFF; 8][..]
        );
        let wire = [0xFFu8; 8];
        assert_eq!(
            SceCursor::new(&wire).read_quic_varint_u64(),
            Ok(QUIC_VARINT_MAX)
        );
        // Each length's first and last value is written in that length.
        for (value, len) in [
            (0u64, 1usize),
            (63, 1),
            (64, 2),
            (16_383, 2),
            (16_384, 4),
            (1_073_741_823, 4),
            (1_073_741_824, 8),
            (QUIC_VARINT_MAX, 8),
        ] {
            assert_eq!(quic_varint_len(value), len, "{value}");
            let mut out = [0u8; QUIC_VARINT_MAX_BYTES];
            let wire = encode_quic_varint(value, &mut out);
            assert_eq!(wire.len(), len, "{value}");
            assert_eq!(
                SceCursor::new(wire).read_quic_varint_u64(),
                Ok(value),
                "{value}"
            );
        }
    }

    #[test]
    fn a_vle_is_encoded_as_the_shortest_zint_and_every_reader_reads_it_back() {
        // Every boundary value at every width it fits: the one encoding is the
        // shortest ZInt, as long as `vle_len` says, and the reference, the
        // shared body and the frame reader each read it back whole.
        for value in zint_values() {
            for bits in [16u32, 32, 64] {
                if bits < u64::BITS && value >> bits != 0 {
                    continue;
                }
                let len = shortest_zint_len(value);
                let shortest = zint_of_len(value, len);
                let mut out = [0xEEu8; ZINT_MAX_BYTES];
                let wire = zint_bytes(&mut out, value);
                assert_eq!(wire, &shortest[..len], "{value:#x} at {bits} bits");
                assert_eq!(
                    wire.len(),
                    vle_len(value, bits),
                    "{value:#x} at {bits} bits"
                );
                assert_eq!(
                    reference_read(wire, bits),
                    (Ok(value), 0),
                    "{value:#x} at {bits} bits"
                );
                assert_eq!(
                    read_zint(wire, 0, bits),
                    (Ok(value), len),
                    "{value:#x} at {bits} bits"
                );
                let mut reader = SceReader::new(wire);
                let read = match bits {
                    16 => u64::from(reader.read_vle_u16()),
                    32 => u64::from(reader.read_vle_u32()),
                    _ => reader.read_vle_u64(),
                };
                assert_eq!(
                    (read, reader.verdict(), reader.position()),
                    (value, Ok(()), len),
                    "{value:#x} at {bits} bits"
                );
            }
        }
        // The widest value is the longest ZInt: eight flagged bytes and a ninth
        // that takes the last eight bits whole, which fills the array.
        let mut out = [0u8; ZINT_MAX_BYTES];
        assert_eq!(encode_zint(&mut out, u64::MAX), ZINT_MAX_BYTES);
        assert_eq!(out, [0xFF; ZINT_MAX_BYTES]);
        // The highest bit alone: eight flagged zero groups and a ninth of 0x80,
        // whose high bit is data and no flag.
        assert_eq!(encode_zint(&mut out, 1 << 63), ZINT_MAX_BYTES);
        assert_eq!(out, [0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80]);
    }

    /// The encoding the runtime had before it had one encoding for every
    /// width, kept here as the reference the one encoding is held to: the VLE of
    /// `value` at `max_bits`, at most `ceil((max_bits - 1) / 7)` bytes, the last
    /// of them carrying what is left, eight bits where the cap is reached.
    fn encode_at_width(value: u64, max_bits: u32) -> ([u8; 10], usize) {
        let len = if value < 0x80 {
            1
        } else {
            let groups = (64 - value.leading_zeros()).div_ceil(7);
            let cap = (max_bits - 1).div_ceil(7);
            groups.min(cap) as usize
        };
        let mut out = [0u8; 10];
        let (encoding, _) = out.split_at_mut(len);
        if let Some((last, lead)) = encoding.split_last_mut() {
            let mut v = value;
            for slot in lead {
                *slot = (v as u8 & 0x7F) | 0x80;
                v >>= 7;
            }
            *last = v as u8;
        }
        (out, len)
    }

    /// Each value a field of `bits` width holds at a boundary: zero, every
    /// `2^(7k)` and its neighbours, every `2^s` and its neighbours, and the
    /// width's largest, which is `u64::MAX` at sixty-four.
    fn width_boundaries(bits: u32) -> impl Iterator<Item = u64> {
        let max = u64::MAX >> (64 - bits);
        let sevens = (1..=9u32).flat_map(|k| {
            let p = 1u64 << (7 * k);
            [p - 1, p, p + 1]
        });
        let powers = (0..64u32).flat_map(|s| {
            let p = 1u64 << s;
            [p - 1, p, p + 1]
        });
        [0, 0x7F, 0x80, max, u64::MAX]
            .into_iter()
            .chain(sevens)
            .chain(powers)
            .filter(move |v| *v <= max)
    }

    #[test]
    fn the_one_encoding_writes_what_each_width_wrote_for_a_value_it_holds() {
        // Every width a generated codec has: the bytes and the length are the
        // width's own, at every boundary the width holds.
        for bits in [16u32, 32, 64] {
            for value in width_boundaries(bits) {
                let (want, n) = encode_at_width(value, bits);
                let mut out = [0xEEu8; ZINT_MAX_BYTES];
                let len = encode_zint(&mut out, value);
                assert_eq!(len, n, "{value:#x} at {bits} bits");
                assert_eq!(&out[..len], &want[..n], "{value:#x} at {bits} bits");
                assert_eq!(vle_len(value, bits), n, "{value:#x} at {bits} bits");
            }
        }
        // Every width up to sixty-four: the two agree but at a width of
        // `7k + 1` bits below sixty-four, where the width's own last byte held
        // eight bits, a value no ZInt reader reads back; there they differ only
        // on a value of all `7k + 1` bits.
        for bits in 1..=64u32 {
            // A width of one bit holds no value of two bytes.
            let own = (bits - 1) % 7 == 0 && (8..64).contains(&bits);
            for value in width_boundaries(bits) {
                let (want, n) = encode_at_width(value, bits);
                let mut out = [0u8; ZINT_MAX_BYTES];
                let len = encode_zint(&mut out, value);
                let same = out[..len] == want[..n];
                let full = 64 - value.leading_zeros() == bits;
                assert_eq!(same, !(own && full), "{value:#x} at {bits} bits");
            }
        }
    }

    #[test]
    fn every_provided_vle_write_is_one_write_of_the_one_encoding() {
        let codec = built(include_str!("codec.rs"));
        // The one encoding: out of line, generic over nothing, and taking no
        // width.
        let (attrs, head) = function(codec, "encode_zint");
        assert!(
            attrs.contains("#[inline(never)]"),
            "encode_zint is out of line: {attrs}"
        );
        assert!(
            head.lines()
                .next()
                .unwrap_or_default()
                .contains("pub fn encode_zint(out: &mut [u8; ZINT_MAX_BYTES], v: u64) -> usize {"),
            "encode_zint is generic over nothing and takes no width:\n{head}"
        );
        assert!(
            head.contains("let more = (v > 0x7F) & (len < ZINT_FLAGGED_BYTES);"),
            "encode_zint goes on by one condition:\n{head}"
        );
        // Its loop is the one statement of the encoding in the library.
        assert_eq!(codec.matches("v >>= 7;").count(), 1, "one encoding loop");
        // The provided write, which a sink of its own compiles, is a call of it
        // and one write; each width is a call of the provided write.
        let sink = region(codec, "pub trait SceSink {", "\n}\n");
        let (attrs, body) = function(sink, "write_vle_inner");
        assert!(
            !attrs.contains("inline"),
            "the provided VLE write asks for no copy at each call: {attrs}"
        );
        assert!(
            body.contains("self.write_bytes(zint_bytes(&mut encoding, value))"),
            "the provided VLE write is one write of the one encoding:\n{body}"
        );
        for width in ["write_vle_u16", "write_vle_u32", "write_vle_u64"] {
            let (attrs, body) = function(sink, width);
            assert!(
                !attrs.contains("inline(always)"),
                "the provided {width} asks for no copy at each call: {attrs}"
            );
            assert!(
                body.contains("self.write_vle_inner("),
                "the provided {width} is a call of the provided VLE write:\n{body}"
            );
        }
        // The bounded sinks' longer VLE is the same write, out of line.
        let bounded = region(
            codec,
            "macro_rules! bounded_slice_sink",
            "\nbounded_slice_sink! {",
        );
        let (attrs, body) = function(bounded, "write_vle_long");
        assert!(
            attrs.contains("#[inline(never)]"),
            "the bounded sinks' longer VLE is out of line: {attrs}"
        );
        assert!(
            body.contains("self.write_bytes(zint_bytes(&mut encoding, value))"),
            "the bounded sinks' longer VLE is one write of the one encoding:\n{body}"
        );
    }

    #[test]
    fn every_quic_varint_is_read_and_written_by_one_function_out_of_line() {
        let codec = built(include_str!("codec.rs"));
        let reader = built(include_str!("reader.rs"));
        // The one encoding, out of line, which the provided write hands to one
        // write, and each width is a call of the provided write
        // (docs/adr/0138, docs/adr/0198).
        let (attrs, _) = function(codec, "encode_quic_varint");
        assert!(
            attrs.contains("#[inline(never)]"),
            "encode_quic_varint is out of line: {attrs}"
        );
        let sink = region(codec, "pub trait SceSink {", "\n}\n");
        let (_, body) = function(sink, "write_quic_varint_inner");
        assert!(
            body.contains("self.write_bytes(encode_quic_varint(value, &mut encoding))"),
            "the provided write is one write of the one encoding:\n{body}"
        );
        let helpers = region(codec, "pub trait SceSinkExt: SceSink {", "\n}\n");
        for width in [
            "write_quic_varint_u8",
            "write_quic_varint_u16",
            "write_quic_varint_u32",
            "write_quic_varint_u64",
        ] {
            let (_, body) = function(helpers, width);
            assert!(
                body.contains("self.write_quic_varint_inner("),
                "the provided {width} is a call of the provided write:\n{body}"
            );
        }
        // The cursor's read is the one decode, out of line; the frame reader's
        // read is a call of it.
        let cursor = region(codec, "impl<'a> SceCursor<'a> {", "\n}\n");
        let (attrs, body) = function(cursor, "read_quic_varint_inner");
        assert!(
            attrs.contains("#[inline(never)]") && body.contains("decode_quic_varint(self.rest)"),
            "the cursor's read is the one decode, out of line:\n{attrs}\n{body}"
        );
        let frame = region(reader, "impl<'a> SceReader<'a> {", "\n}\n");
        let (attrs, body) = function(frame, "read_quic_varint_inner");
        assert!(
            attrs.contains("#[inline(never)]")
                && body.contains("self.place.read_quic_varint_inner(max_bits)")
                && !body.contains("decode_quic_varint("),
            "the reader's read calls the cursor's one read:\n{attrs}\n{body}"
        );
    }

    #[test]
    fn a_frame_is_begun_and_judged_out_of_line_and_only_its_read_is_generic() {
        let reader = built(include_str!("reader.rs"));
        let cursor = region(reader, "impl<'a> SceCursor<'a> {", "\n}\n");
        let frame = region(reader, "impl<'a> SceReader<'a> {", "\n}\n");
        // A frame read from a cursor and a frame within a length: each bracket,
        // generic over the read it is handed, is the call of the read between a
        // start and an end that are one function each, out of line and generic
        // over nothing a decode reads.
        for (methods, bracket, begin, end) in [
            (cursor, "read_frame", "begin_frame", "end_frame"),
            (frame, "within", "begin_within", "end_within"),
        ] {
            let (_, body) = function(methods, bracket);
            assert!(
                body.contains(&format!("self.{begin}(")) && body.contains(&format!("self.{end}(&")),
                "{bracket} is begun by {begin} and ended by {end}:\n{body}"
            );
            assert!(
                !body.contains("SceReader {") && !body.contains("SceReader::new"),
                "{bracket} makes no reader of its own:\n{body}"
            );
            for part in [begin, end] {
                let (attrs, head) = function(methods, part);
                assert!(
                    attrs.contains("#[inline(never)]"),
                    "{part} is out of line: {attrs}"
                );
                assert!(
                    !head
                        .lines()
                        .next()
                        .unwrap_or_default()
                        .contains(&format!("fn {part}<")),
                    "{part} is generic over nothing:\n{head}"
                );
            }
        }
    }

    /// docs/adr/0225, D7, eleventh amendment: the rule a site hands a walk out
    /// of line is the constant its codec states, whole. A rule made of the
    /// parts of another is the same value and no constant, which a compiler
    /// builds in the frame of each site: a downstream consumer's image grew by
    /// 39 to 54 bytes at each of 17 sites and by 263 in a walk with one caller,
    /// which had been folded at its rule. So the runtime writes a rule field
    /// by field in two places, the constant a codec makes it in
    /// (`ChainSiteRule::new`) and the rule of the admission that a site that
    /// reads its last entry in place wraps (`ChainSiteRule::admitting`), whose
    /// walk judges by it (`SoleLast`).
    ///
    /// It reads the source, not an image: that a compiler hands the constant by
    /// its address is the compiler's, and is measured on an image.
    ///
    /// Turns red where `AdmitsEvery` or `AdmitsReading` answers
    /// `Admits::walked` with a rule it makes, or where a rule is made anywhere
    /// else in the runtime.
    #[test]
    fn a_site_hands_its_walk_the_rule_its_codec_states_whole() {
        let chain = built(include_str!("chain.rs"));
        assert_eq!(
            chain.matches("ChainSiteRule {").count(),
            1,
            "a rule is made of the parts of another at one place"
        );
        let last = region(
            chain,
            "impl<T: ChainTables, B: ChainBodies, const ADMIT: u16, const SCAN: u16> Admits",
            "\n}\n",
        );
        assert!(
            last.contains("        rule.admitting(rule.admit.0)\n"),
            "a site that reads its last entry in place makes the rule of the admission it wraps:\n\
             {last}"
        );
        for admission in [
            "impl<T: ChainTables> Admits for AdmitsEvery<T> {",
            "impl<T: ChainTables, B> Admits for AdmitsReading<T, B> {",
        ] {
            let (attrs, body) = function(region(chain, admission, "\n}\n"), "walked");
            assert!(attrs.contains("#[inline(always)]"), "{admission}: {attrs}");
            assert_eq!(
                body.lines().skip(1).map(str::trim).collect::<Vec<_>>(),
                ["rule", "}"],
                "{admission} hands its rule on whole:\n{body}"
            );
        }
        let (_, body) = function(
            region(chain, "impl<A: Admits> ChainSiteRule<A> {", "\n}\n"),
            "walked",
        );
        assert!(
            body.contains("A::walked(self)"),
            "a rule asks its admission for the rule its walk is handed:\n{body}"
        );
    }

    /// A run's length and its write hold in place the match on the run's form
    /// alone, and a walked run's kept length: the loop of each form is one
    /// function out of line, generic over nothing but the sink it writes, so no
    /// reader of a run holds a copy of a loop (docs/adr/0219, D4, amendment of
    /// 2026-12-12).
    #[test]
    fn a_runs_length_and_write_hold_only_the_match_on_its_form_in_place() {
        let layout = built(include_str!("table/layout.rs"));
        let bounded = built(include_str!("bounded.rs"));
        let run = region(layout, "impl<'a> FrameRun<'a> {", "\n}\n");
        let (attrs, body) = function(run, "len");
        assert!(
            attrs.contains("#[inline]"),
            "a run's length is held where it is read: {attrs}"
        );
        assert!(
            body.contains("RunForm::Laid(slices) => laid_len(slices)") && !body.contains("fold("),
            "a run's length calls the count of a run laid out and folds nothing:\n{body}"
        );
        let (attrs, head) = function(layout, "laid_len");
        assert!(
            attrs.contains("#[inline(never)]"),
            "the count of a run laid out is out of line: {attrs}"
        );
        assert!(
            !head
                .lines()
                .next()
                .unwrap_or_default()
                .contains("fn laid_len<"),
            "the count of a run laid out is generic over nothing:\n{head}"
        );
        let write = region(
            bounded,
            "impl ByteRun for crate::table::FrameRun<'_> {",
            "\n}\n",
        );
        let (attrs, body) = function(write, "write_to");
        assert!(
            attrs.contains("#[inline]"),
            "a run's write is held where it is called: {attrs}"
        );
        assert!(
            body.contains("RunForm::Laid(slices) => write_laid(slices, w)")
                && body
                    .contains("RunForm::Walked { walk, len } => write_walked_into(w, walk, len)")
                && !body.contains("for "),
            "a run's write calls the write of its form and loops over nothing:\n{body}"
        );
        // A walked run's sink is presented by one function for each sink, and
        // its slices written by one function for every sink, through the one
        // slot of the presentation's table (docs/adr/0228).
        let (attrs, body) = function(bounded, "write_walked_into");
        assert!(
            attrs.contains("#[inline(never)]")
                && body
                    .lines()
                    .next()
                    .unwrap_or_default()
                    .contains("fn write_walked_into<K: crate::codec::SceSink + ?Sized>(")
                && body.contains("crate::table::ErasedSink::new(w)")
                && body.contains("write_walked(walk, len, &mut erased)")
                && body.contains("erased.into_result()")
                && !body.contains("each("),
            "a walked run's sink is presented out of line, and its walk is not made there:\n{attrs}\n{body}"
        );
        let (attrs, body) = function(bounded, "write_walked");
        assert!(
            attrs.contains("#[inline(never)]")
                && body
                    .lines()
                    .next()
                    .unwrap_or_default()
                    .contains("fn write_walked(")
                && body.contains("w: &mut dyn crate::codec::ByteSink,")
                && body.contains("written = w.put_bytes(slice);"),
            "a walked run's slices are written by one function generic over nothing:\n{attrs}\n{body}"
        );
        let (attrs, head) = function(bounded, "write_laid");
        assert!(
            attrs.contains("#[inline(never)]"),
            "the write of a run laid out is out of line: {attrs}"
        );
        assert!(
            head.lines()
                .next()
                .unwrap_or_default()
                .contains("fn write_laid<K: crate::codec::SceSink + ?Sized>("),
            "the write of a run laid out is generic over the sink alone:\n{head}"
        );
    }

    /// The bytes an `ArrayBytes` holds are read with the length taken at most
    /// the capacity, which the compiler sees, so the read has no branch to an
    /// empty answer and is no larger than its call (docs/adr/0219, D4,
    /// amendment of 2026-12-12).
    #[test]
    fn the_bytes_of_an_array_are_read_with_no_branch_to_an_empty_answer() {
        let storage = built(include_str!("storage.rs"));
        let array = region(storage, "impl<const CAP: usize> ArrayBytes<CAP> {", "\n}\n");
        let (_, body) = function(array, "as_slice");
        assert!(
            body.contains(".get(..usize::from(self.len).min(CAP))"),
            "the length an ArrayBytes is read by is taken at most its capacity:\n{body}"
        );
        // Every length a value can hold reads back as the bytes it holds.
        for held in [&[][..], &[7u8][..], &[1, 2, 3, 4][..]] {
            let bytes = crate::storage::ArrayBytes::<4>::from_slice(held)
                .expect("four bytes hold at most four");
            assert_eq!(bytes.as_slice(), held);
        }
    }

    // ── RFC §synth-5-B string primitive — InvalidUtf8 variant exists and is
    // distinct from the other CodecError variants. The actual UTF-8
    // validation is `text_of`, held to `core`'s by its own tests; this
    // assertion just pins the runtime symbol so a future enum reorder
    // cannot silently collapse it.

    #[test]
    fn invalid_utf8_is_distinct_codec_error() {
        let e = CodecError::InvalidUtf8;
        assert_ne!(e, CodecError::NeedMoreBytes);
        assert_ne!(e, CodecError::VleWidthOverflow);
    }

    // ── BufferOverflow variant pin ───────────────────────────────

    #[test]
    fn buffer_overflow_is_distinct_codec_error() {
        let e = CodecError::BufferOverflow;
        assert_ne!(e, CodecError::NeedMoreBytes);
        assert_ne!(e, CodecError::VleWidthOverflow);
        assert_ne!(e, CodecError::InvalidUtf8);
    }

    // ── SliceSink ─────────────────────────────────────────────────

    #[test]
    fn slice_sink_records_position_after_writes() {
        let mut buf = [0u8; 8];
        let mut s = SliceSink::new(&mut buf);
        s.write_u8(0x11).unwrap();
        s.write_u16_le(0x4433).unwrap();
        s.write_u32_be(0xDEAD_BEEF).unwrap();
        assert_eq!(s.position(), 7);
        assert_eq!(s.remaining(), 1);
        assert_eq!(buf[..7], [0x11, 0x33, 0x44, 0xDE, 0xAD, 0xBE, 0xEF]);
    }

    #[test]
    fn slice_sink_overflow_when_write_exceeds_cap() {
        let mut buf = [0u8; 3];
        let mut s = SliceSink::new(&mut buf);
        s.write_u16_le(0xCAFE).unwrap();
        assert_eq!(s.write_u16_le(0xBABE), Err(CodecError::BufferOverflow));
        assert_eq!(s.position(), 2);
    }

    #[test]
    fn slice_sink_into_written_returns_exact_prefix() {
        let mut buf = [0u8; 16];
        {
            let mut s = SliceSink::new(&mut buf);
            s.write_bytes(b"abcd").unwrap();
            let view = s.into_written();
            assert_eq!(view, b"abcd");
        }
        assert_eq!(&buf[..4], b"abcd");
    }

    #[test]
    fn slice_sink_zero_byte_write_succeeds_at_boundary() {
        // Zero-length write must not advance the cursor and must not
        // raise BufferOverflow even at exact saturation. Codec emit
        // sites pass empty slices for absent optional fields.
        let mut buf = [0u8; 2];
        let mut s = SliceSink::new(&mut buf);
        s.write_u16_le(0xAAAA).unwrap();
        s.write_bytes(&[]).unwrap();
        assert_eq!(s.position(), 2);
    }

    // ── VecSink (alloc-only) ──────────────────────────────────────

    #[cfg(feature = "alloc")]
    #[test]
    fn vec_sink_appends_to_caller_buffer() {
        let mut v: Vec<u8> = Vec::new();
        let mut s = VecSink::new(&mut v);
        s.write_u32_le(0x1234_5678).unwrap();
        s.write_u8(0xAB).unwrap();
        s.write_bytes(b"!").unwrap();
        assert_eq!(v, [0x78, 0x56, 0x34, 0x12, 0xAB, b'!']);
    }

    #[cfg(feature = "alloc")]
    #[test]
    fn vec_sink_position_is_delta_not_absolute() {
        // Critical for coalesced-send: VecSink wrapping a prefilled
        // Vec must report bytes written by THIS sink (delta), not the
        // absolute Vec length. Otherwise DMA-aligned codec padding
        // computes against the wrong baseline and corrupts the wire.
        let mut v: Vec<u8> = alloc::vec![0xAA, 0xBB, 0xCC];
        let mut s = VecSink::new(&mut v);
        assert_eq!(s.position(), 0, "fresh sink starts at delta 0");
        s.write_u32_be(0x11_22_33_44).unwrap();
        assert_eq!(s.position(), 4, "delta after 4-byte write");
        assert_eq!(v, [0xAA, 0xBB, 0xCC, 0x11, 0x22, 0x33, 0x44]);
    }

    #[test]
    fn slice_sink_position_matches_inherent_method() {
        // Pin that the trait-routed position() and the inherent
        // position() return the same value (both should — inherent
        // delegates to the same `pos` field).
        let mut buf = [0u8; 8];
        let mut s = SliceSink::new(&mut buf);
        s.write_u16_be(0xDEAD).unwrap();
        let trait_pos = SceSink::position(&s);
        assert_eq!(trait_pos, s.position());
        assert_eq!(trait_pos, 2);
    }

    #[cfg(feature = "alloc")]
    #[test]
    fn vec_sink_preserves_existing_prefix() {
        // VecSink appends — existing bytes in the destination remain.
        // Critical for coalesced-send paths that write multiple frames
        // into one wire buffer.
        let mut v: Vec<u8> = alloc::vec![0xDE, 0xAD];
        let mut s = VecSink::new(&mut v);
        s.write_u16_be(0xBEEF).unwrap();
        assert_eq!(v, [0xDE, 0xAD, 0xBE, 0xEF]);
    }

    // ── Length without a buffer (docs/adr/0061) ──────────────────

    #[test]
    fn vle_len_is_what_the_sink_writes_at_every_boundary() {
        // Every bit position and its neighbours, the top of each width, and the
        // ninth byte of a u64.
        for shift in 0..64u32 {
            for v in [
                (1u64 << shift) - 1,
                1u64 << shift,
                (1u64 << shift) + 1,
                u64::MAX >> shift,
            ] {
                for bits in [16u32, 32, 64] {
                    let masked = if bits == 64 {
                        v
                    } else {
                        v & ((1u64 << bits) - 1)
                    };
                    let mut buf = [0u8; 10];
                    let mut s = SliceSink::new(&mut buf);
                    s.write_vle_inner(masked, bits).unwrap();
                    assert_eq!(
                        vle_len(masked, bits),
                        s.position(),
                        "{masked:#x} at {bits} bits"
                    );
                    let mut c = CountSink::new();
                    c.write_vle_inner(masked, bits).unwrap();
                    assert_eq!(
                        c.len(),
                        s.position(),
                        "count sink, {masked:#x} at {bits} bits"
                    );
                }
            }
        }
    }

    #[test]
    fn the_slice_sink_writes_the_bytes_of_the_provided_methods() {
        // A sink that implements only the three required methods, so every
        // integer and VLE is written by the provided code: the reference the
        // slice sink's own writes must equal.
        struct Reference {
            bytes: [u8; 64],
            len: usize,
        }
        impl SceSink for Reference {
            type Error = CodecError;

            fn write_bytes(&mut self, b: &[u8]) -> Result<(), CodecError> {
                self.bytes[self.len..self.len + b.len()].copy_from_slice(b);
                self.len += b.len();
                Ok(())
            }
            fn write_u8(&mut self, b: u8) -> Result<(), CodecError> {
                self.bytes[self.len] = b;
                self.len += 1;
                Ok(())
            }
            fn position(&self) -> usize {
                self.len
            }
        }
        fn run<K: SceSink>(k: &mut K, vle: u64, bits: u32) {
            k.write_u8(0xA5).unwrap();
            k.write_u16_le(0x1234).unwrap();
            k.write_u16_be(0x1234).unwrap();
            k.write_u32_le(0x1234_5678).unwrap();
            k.write_u32_be(0x1234_5678).unwrap();
            k.write_u64_le(0x1234_5678_9ABC_DEF0).unwrap();
            k.write_u64_be(0x1234_5678_9ABC_DEF0).unwrap();
            k.write_vle_inner(vle, bits).unwrap();
            k.write_vle_u16(vle as u16).unwrap();
            k.write_vle_u32(vle as u32).unwrap();
            k.write_vle_u64(vle).unwrap();
            k.write_bytes(&[1, 2, 3]).unwrap();
        }
        for shift in 0..64u32 {
            for v in [
                (1u64 << shift) - 1,
                1u64 << shift,
                (1u64 << shift) + 1,
                u64::MAX >> shift,
            ] {
                for bits in [16u32, 32, 64] {
                    let masked = if bits == 64 {
                        v
                    } else {
                        v & ((1u64 << bits) - 1)
                    };
                    let mut want = Reference {
                        bytes: [0; 64],
                        len: 0,
                    };
                    run(&mut want, masked, bits);
                    let mut buf = [0u8; 64];
                    let mut got = SliceSink::new(&mut buf);
                    run(&mut got, masked, bits);
                    assert_eq!(got.position(), want.len, "{masked:#x} at {bits} bits");
                    assert_eq!(
                        &buf[..want.len],
                        &want.bytes[..want.len],
                        "{masked:#x} at {bits} bits"
                    );
                    // The sink that asks to be inlined everywhere is the same
                    // sink: it writes the bytes the other does.
                    let mut window_buf = [0u8; 64];
                    let mut window = WindowSink::new(&mut window_buf);
                    run(&mut window, masked, bits);
                    assert_eq!(window.position(), want.len, "{masked:#x} at {bits} bits");
                    assert_eq!(
                        &window_buf[..want.len],
                        &want.bytes[..want.len],
                        "window sink, {masked:#x} at {bits} bits"
                    );
                }
            }
        }
    }

    #[test]
    fn a_window_sink_refuses_as_a_slice_sink_does() {
        fn refuse<K: SceSink<Error = CodecError>>(k: &mut K) {
            k.write_u8(1).unwrap();
            k.write_u8(2).unwrap();
            assert_eq!(k.write_vle_u64(300), Err(CodecError::BufferOverflow));
            assert_eq!(k.write_bytes(&[9, 9]), Err(CodecError::BufferOverflow));
            assert_eq!(k.position(), 2);
        }
        let mut a = [0xEEu8; 3];
        let mut b = [0xEEu8; 3];
        refuse(&mut SliceSink::new(&mut a));
        refuse(&mut WindowSink::new(&mut b));
        assert_eq!(a, b);
        // A sink object writes a VLE through the one VLE write of its table, and
        // refuses it as the sink's width does.
        let mut c = [0xEEu8; 3];
        let mut slice = SliceSink::new(&mut c);
        let d: &mut dyn SceSink<Error = CodecError> = &mut slice;
        d.write_u8(1).unwrap();
        d.write_u8(2).unwrap();
        assert_eq!(d.write_vle_inner(300, 64), Err(CodecError::BufferOverflow));
        assert_eq!(d.position(), 2);
        assert_eq!(c, a);
    }

    #[test]
    fn a_vle_that_does_not_fit_writes_nothing() {
        let mut buf = [0xEEu8; 3];
        let mut s = SliceSink::new(&mut buf);
        // 300 is two bytes; one byte of room holds neither of them.
        s.write_u8(1).unwrap();
        s.write_u8(2).unwrap();
        assert_eq!(s.write_vle_u64(300), Err(CodecError::BufferOverflow));
        assert_eq!(s.position(), 2, "a refused VLE moved the position");
        assert_eq!(buf, [1, 2, 0xEE], "a refused VLE left a byte");
    }

    // ── Every sink writes a byte and a VLE as the provided writes did ──

    /// The VLE the provided write wrote one byte at a time before it assembled
    /// the encoding: while the value has more than seven bits, and at most
    /// `ceil((max_bits - 1) / 7) - 1` times, a byte of seven data bits with
    /// the flag set, then what is left. The bytes every sink's VLE must equal,
    /// stated apart from the runtime's own encoder.
    fn byte_by_byte_vle(value: u64, max_bits: u32) -> ([u8; 10], usize) {
        let cont_max = (max_bits - 1).div_ceil(7) - 1;
        let mut out = [0u8; 10];
        let mut len = 0;
        let mut v = value;
        while v >= 0x80 && len < cont_max as usize {
            out[len] = (v as u8 & 0x7F) | 0x80;
            v >>= 7;
            len += 1;
        }
        out[len] = v as u8;
        (out, len + 1)
    }

    /// Each value of `bits` width at a boundary of its bits: `2^s - 1`,
    /// `2^s` and `2^s + 1` for every `s` below the width, and the width's
    /// largest.
    fn vle_boundary_values(bits: u32) -> impl Iterator<Item = u64> {
        let max = u64::MAX >> (64 - bits);
        (0..bits)
            .flat_map(|s| {
                let p = 1u64 << s;
                [p - 1, p, p + 1]
            })
            .chain([max])
    }

    /// Write `value` as a VLE of `bits` through the width's own method, or
    /// through `write_vle_inner` when `inner`. A sink of a known type: a
    /// width's own method is no slot of a sink object's table.
    fn write_vle_of<K: SceSink>(
        k: &mut K,
        value: u64,
        bits: u32,
        inner: bool,
    ) -> Result<(), K::Error> {
        if inner {
            return k.write_vle_inner(value, bits);
        }
        match bits {
            16 => k.write_vle_u16(value as u16),
            32 => k.write_vle_u32(value as u32),
            _ => k.write_vle_u64(value),
        }
    }

    /// A sink of bounded room that implements only the required methods, so
    /// its integers and VLEs are the provided writes; a write past its room is
    /// refused whole.
    struct ProvidedOnly<'a> {
        buf: &'a mut [u8],
        len: usize,
    }

    impl SceSink for ProvidedOnly<'_> {
        type Error = CodecError;

        fn write_bytes(&mut self, bytes: &[u8]) -> Result<(), CodecError> {
            let end = self.len + bytes.len();
            let dst = self
                .buf
                .get_mut(self.len..end)
                .ok_or(CodecError::BufferOverflow)?;
            dst.copy_from_slice(bytes);
            self.len = end;
            Ok(())
        }

        fn write_u8(&mut self, b: u8) -> Result<(), CodecError> {
            let slot = self
                .buf
                .get_mut(self.len)
                .ok_or(CodecError::BufferOverflow)?;
            *slot = b;
            self.len += 1;
            Ok(())
        }

        fn position(&self) -> usize {
            self.len
        }
    }

    /// What one sink of bounded room answered, its position after, and its
    /// buffer as the write left it.
    type BoundedRun = (Result<(), CodecError>, usize, [u8; 16]);

    /// A write run on each sink of bounded room: generic over the sink, as a
    /// closure cannot be, so it may call a width's own VLE write, which a sink
    /// object does not have.
    trait BoundedWriteRun {
        fn run<K: SceSink<Error = CodecError>>(&self, k: &mut K) -> Result<(), CodecError>;
    }

    /// The bytes `lead`, each by `write_u8`, then the VLE of `vle` when there
    /// is one: its value, its width and whether it is written through
    /// `write_vle_inner` ([`write_vle_of`]).
    struct LeadThenVle<'l> {
        lead: &'l [u8],
        vle: Option<(u64, u32, bool)>,
    }

    impl BoundedWriteRun for LeadThenVle<'_> {
        fn run<K: SceSink<Error = CodecError>>(&self, k: &mut K) -> Result<(), CodecError> {
            for &b in self.lead {
                k.write_u8(b)?;
            }
            match self.vle {
                Some((value, bits, inner)) => write_vle_of(k, value, bits, inner),
                None => Ok(()),
            }
        }
    }

    /// Run `write` on each sink of bounded room over the first `room` bytes
    /// of a buffer of `0xEE`: the slice sink, the window sink, and a sink
    /// that keeps the provided writes.
    fn on_each_bounded_sink(room: usize, write: &impl BoundedWriteRun) -> [BoundedRun; 3] {
        core::array::from_fn(|kind| {
            let mut buf = [0xEEu8; 16];
            let region = &mut buf[..room];
            let (answer, position) = match kind {
                0 => {
                    let mut k = SliceSink::new(region);
                    let answer = write.run(&mut k);
                    (answer, SceSink::position(&k))
                }
                1 => {
                    let mut k = WindowSink::new(region);
                    let answer = write.run(&mut k);
                    (answer, SceSink::position(&k))
                }
                _ => {
                    let mut k = ProvidedOnly {
                        buf: region,
                        len: 0,
                    };
                    let answer = write.run(&mut k);
                    (answer, k.position())
                }
            };
            (answer, position, buf)
        })
    }

    #[test]
    fn every_sink_writes_the_byte_by_byte_vle_after_a_byte() {
        for bits in [16u32, 32, 64] {
            for value in vle_boundary_values(bits) {
                let (want, n) = byte_by_byte_vle(value, bits);
                for inner in [false, true] {
                    let runs = on_each_bounded_sink(
                        16,
                        &LeadThenVle {
                            lead: &[0x11],
                            vle: Some((value, bits, inner)),
                        },
                    );
                    for (kind, (answer, position, buf)) in runs.into_iter().enumerate() {
                        let at = (kind, value, bits, inner);
                        assert_eq!(answer, Ok(()), "{at:x?}");
                        assert_eq!(position, 1 + n, "{at:x?}");
                        assert_eq!(buf[0], 0x11, "{at:x?}");
                        assert_eq!(&buf[1..1 + n], &want[..n], "{at:x?}");
                        assert!(buf[1 + n..].iter().all(|&b| b == 0xEE), "{at:x?}");
                    }
                    let mut count = CountSink::new();
                    let Ok(()) = count.write_u8(0x11);
                    let Ok(()) = write_vle_of(&mut count, value, bits, inner);
                    assert_eq!(count.len(), 1 + n, "count sink, {value:#x} at {bits} bits");
                }
            }
        }
    }

    #[cfg(feature = "alloc")]
    #[test]
    fn a_vec_sink_writes_the_byte_by_byte_vle_after_a_byte() {
        for bits in [16u32, 32, 64] {
            for value in vle_boundary_values(bits) {
                let (want, n) = byte_by_byte_vle(value, bits);
                for inner in [false, true] {
                    let mut v: Vec<u8> = alloc::vec![0x99];
                    let mut s = VecSink::new(&mut v);
                    let Ok(()) = s.write_u8(0x11);
                    let Ok(()) = write_vle_of(&mut s, value, bits, inner);
                    let position = s.position();
                    assert_eq!(position, 1 + n, "{value:#x} at {bits} bits");
                    assert_eq!(&v[..2], &[0x99, 0x11]);
                    assert_eq!(&v[2..], &want[..n], "{value:#x} at {bits} bits");
                }
            }
        }
    }

    #[test]
    fn a_bounded_sink_writes_a_vle_whole_or_refuses_it_at_every_room() {
        for bits in [16u32, 32, 64] {
            for value in vle_boundary_values(bits) {
                let (want, n) = byte_by_byte_vle(value, bits);
                for inner in [false, true] {
                    // Two bytes before the VLE, so the position a refusal keeps
                    // is not the start; then every room from none left to one
                    // past the VLE.
                    for room in 2..=2 + n + 1 {
                        let runs = on_each_bounded_sink(
                            room,
                            &LeadThenVle {
                                lead: &[0x11, 0x22],
                                vle: Some((value, bits, inner)),
                            },
                        );
                        for (kind, (answer, position, buf)) in runs.into_iter().enumerate() {
                            let at = (kind, value, bits, inner, room);
                            assert_eq!(&buf[..2], &[0x11, 0x22], "{at:x?}");
                            if room >= 2 + n {
                                assert_eq!(answer, Ok(()), "{at:x?}");
                                assert_eq!(position, 2 + n, "{at:x?}");
                                assert_eq!(&buf[2..2 + n], &want[..n], "{at:x?}");
                                assert!(buf[2 + n..].iter().all(|&b| b == 0xEE), "{at:x?}");
                            } else {
                                assert_eq!(answer, Err(CodecError::BufferOverflow), "{at:x?}");
                                assert_eq!(position, 2, "{at:x?}");
                                assert!(buf[2..].iter().all(|&b| b == 0xEE), "{at:x?}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_bounded_sink_writes_a_byte_or_refuses_it_with_its_position_kept() {
        for room in 0..=3 {
            let runs = on_each_bounded_sink(
                room,
                &LeadThenVle {
                    lead: &[0x11, 0x22],
                    vle: None,
                },
            );
            for (kind, (answer, position, buf)) in runs.into_iter().enumerate() {
                let fits = room.min(2);
                let want = if room >= 2 {
                    Ok(())
                } else {
                    Err(CodecError::BufferOverflow)
                };
                assert_eq!(answer, want, "sink {kind}, room {room}");
                assert_eq!(position, fits, "sink {kind}, room {room}");
                assert_eq!(
                    &buf[..fits],
                    &[0x11, 0x22][..fits],
                    "sink {kind}, room {room}"
                );
                assert!(
                    buf[fits..].iter().all(|&b| b == 0xEE),
                    "sink {kind}, room {room}"
                );
            }
        }
    }

    #[test]
    fn vle_len_helpers_name_the_width() {
        assert_eq!(
            (vle_len_u16(0), vle_len_u16(128), vle_len_u16(u16::MAX)),
            (1, 2, 3)
        );
        assert_eq!(
            (vle_len_u32(0), vle_len_u32(1 << 28), vle_len_u32(u32::MAX)),
            (1, 5, 5)
        );
        assert_eq!(
            (
                vle_len_u64(127),
                vle_len_u64(1 << 56),
                vle_len_u64(u64::MAX)
            ),
            (1, 9, 9)
        );
    }

    #[test]
    fn the_width_a_size_adds_is_what_the_sink_writes_at_every_boundary() {
        for bits in [16u32, 32, 64] {
            // Each value the width holds: the sink is handed no wider one.
            let held = [
                0u64,
                0x7F,
                0x80,
                0x3FFF,
                0x4000,
                u64::from(u32::MAX),
                u64::MAX,
            ]
            .into_iter()
            .filter(|value| bits == 64 || *value < 1u64 << bits);
            for value in held {
                let mut count = CountSink::new();
                let Ok(()) = count.write_vle_inner(value, bits);
                assert_eq!(vle_width(value, bits), count.len(), "{value} at {bits}");
            }
        }
    }

    /// A codec by hand: a `vle_u32`, then a byte string with a `vle_u16` length
    /// that is refused over 8 bytes.
    trait PairSource {
        fn number(&self) -> u32;
        fn bytes(&self) -> &[u8];
    }

    struct Pair;

    impl<S: PairSource + ?Sized> SourceWrite<S> for Pair {
        type Error<E> = CodecError;

        fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), CodecError>
        where
            CodecError: From<K::Error>,
        {
            if src.bytes().len() > 8 {
                return Err(CodecError::LengthOutOfRange);
            }
            w.write_vle_u32(src.number())?;
            w.write_vle_u16(src.bytes().len() as u16)?;
            w.write_bytes(src.bytes())?;
            Ok(())
        }
    }

    #[test]
    fn a_length_widens_into_a_64_bit_field_whole() {
        // Every value of the host's `usize` is the same `u64` (docs/adr/0065 §5).
        for n in [
            0usize,
            1,
            255,
            256,
            65_535,
            65_536,
            usize::MAX / 2,
            usize::MAX,
        ] {
            assert_eq!(widen_usize(n), n as u64);
            assert_eq!(usize::try_from(widen_usize(n)), Ok(n));
        }
    }

    /// A codec by hand whose encode is total: the `vle_u32` of [`Pair`] alone.
    struct Number;

    impl<S: PairSource + ?Sized> SourceWrite<S> for Number {
        type Error<E> = E;

        fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error>
        where
            CodecError: From<K::Error>,
        {
            w.write_vle_u32(src.number())
        }
    }

    #[test]
    fn a_total_codec_is_measured_and_counted_with_no_error_to_handle() {
        // The patterns are irrefutable: the count cannot refuse, and the codec
        // has no refusal of its own, so the error types are uninhabited
        // (docs/adr/0065 §4). That this compiles is the test.
        let held = Held(300, b"");
        let Ok(measured) = measure::<Number, _>(&held);
        let mut count = CountSink::new();
        let Ok(()) = Number::write(&held, &mut count);
        assert_eq!(measured.len(), count.len());
        assert_eq!(measured.len(), 2);
        // Into a window, the sink's own error is what remains.
        let mut short = [0u8; 1];
        assert_eq!(
            write_window::<Number, _>(&held, &mut short),
            Err(CodecError::BufferOverflow)
        );
    }

    struct Held(u32, &'static [u8]);

    impl PairSource for Held {
        fn number(&self) -> u32 {
            self.0
        }
        fn bytes(&self) -> &[u8] {
            self.1
        }
    }

    #[test]
    fn measured_len_is_the_bytes_the_window_receives() {
        for (n, b) in [(0u32, &b""[..]), (300, b"abc"), (u32::MAX, b"12345678")] {
            let held = Held(n, b);
            let m = measure::<Pair, _>(&held).unwrap();
            let mut expected = [0u8; 32];
            let mut s = SliceSink::new(&mut expected);
            Pair::write(&held, &mut s).unwrap();
            let want = s.into_written().len();
            assert_eq!(m.len(), want);
            let mut window = [0xEEu8; 32];
            m.write_into(&mut window[..want]);
            assert_eq!(window[..want], expected[..want]);
            assert!(
                window[want..].iter().all(|&x| x == 0xEE),
                "nothing past the window is written"
            );
        }
    }

    #[test]
    fn a_window_is_written_in_one_pass_and_the_length_is_what_was_written() {
        let held = Held(300, b"abc");
        let mut window = [0xEEu8; 16];
        let n = write_window::<Pair, _>(&held, &mut window).unwrap();
        let measured = measure::<Pair, _>(&held).unwrap();
        assert_eq!(n, measured.len());
        let mut exact = [0u8; 16];
        measured.write_into(&mut exact[..n]);
        assert_eq!(window[..n], exact[..n]);
        assert!(
            window[n..].iter().all(|&x| x == 0xEE),
            "nothing past the frame is written"
        );
        // A window a byte short overflows; a refused value is refused.
        let mut short = [0u8; 16];
        assert_eq!(
            write_window::<Pair, _>(&held, &mut short[..n - 1]),
            Err(CodecError::BufferOverflow)
        );
        assert_eq!(
            write_window::<Pair, _>(&Held(1, b"123456789"), &mut window),
            Err(CodecError::LengthOutOfRange)
        );
    }

    /// A codec that chooses the sink its window is written through, and counts
    /// the times it was asked to.
    static CHOSEN_WINDOWS: core::sync::atomic::AtomicUsize =
        core::sync::atomic::AtomicUsize::new(0);

    struct Chosen;

    impl<S: PairSource + ?Sized> SourceWrite<S> for Chosen {
        type Error<E> = CodecError;

        fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), CodecError>
        where
            CodecError: From<K::Error>,
        {
            Pair::write(src, w)
        }

        fn write_window(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {
            CHOSEN_WINDOWS.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
            let mut sink = WindowSink::new(window);
            Self::write(src, &mut sink)?;
            Ok(sink.position())
        }
    }

    #[test]
    fn both_window_writes_go_through_the_sink_the_codec_chooses() {
        use core::sync::atomic::Ordering::Relaxed;
        let held = Held(300, b"abc");
        let mut by_default = [0u8; 16];
        let n = write_window::<Pair, _>(&held, &mut by_default).unwrap();

        let before = CHOSEN_WINDOWS.load(Relaxed);
        let mut chosen = [0u8; 16];
        assert_eq!(write_window::<Chosen, _>(&held, &mut chosen), Ok(n));
        assert_eq!(CHOSEN_WINDOWS.load(Relaxed), before + 1);

        let mut exact = [0u8; 16];
        measure::<Chosen, _>(&held)
            .unwrap()
            .write_into(&mut exact[..n]);
        assert_eq!(CHOSEN_WINDOWS.load(Relaxed), before + 2);
        assert_eq!(by_default[..n], chosen[..n]);
        assert_eq!(by_default[..n], exact[..n]);
    }

    #[test]
    fn a_refused_source_has_no_measure() {
        let held = Held(1, b"123456789");
        assert!(matches!(
            measure::<Pair, _>(&held),
            Err(CodecError::LengthOutOfRange)
        ));
    }

    // The stop panics where debug assertions are on (docs/adr/0219, D2).
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "not the length")]
    fn a_window_of_another_length_panics() {
        let held = Held(1, b"ab");
        let m = measure::<Pair, _>(&held).unwrap();
        let mut window = [0u8; 16];
        m.write_into(&mut window);
    }

    /// A source whose second answer differs from its first: it breaks the law
    /// that a read of a value is a read of the same value.
    struct Lying {
        reads: core::cell::Cell<u32>,
        first: u32,
        later: u32,
    }

    impl PairSource for Lying {
        fn number(&self) -> u32 {
            let n = self.reads.get();
            self.reads.set(n + 1);
            if n == 0 {
                self.first
            } else {
                self.later
            }
        }
        fn bytes(&self) -> &[u8] {
            b""
        }
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "changed between")]
    fn a_source_that_grows_under_the_write_panics_and_never_overruns() {
        let lying = Lying {
            reads: core::cell::Cell::new(0),
            first: 1,
            later: u32::MAX,
        };
        let m = measure::<Pair, _>(&lying).unwrap();
        let mut window = [0u8; 2];
        m.write_into(&mut window);
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "changed between")]
    fn a_source_that_shrinks_under_the_write_panics() {
        let lying = Lying {
            reads: core::cell::Cell::new(0),
            first: u32::MAX,
            later: 1,
        };
        let m = measure::<Pair, _>(&lying).unwrap();
        let mut window = [0u8; 6];
        m.write_into(&mut window);
    }

    // ── Object-safe trait pin ────────────────────────────────────

    #[test]
    fn sce_sink_is_object_safe_via_dyn() {
        // If SceSink ever gains a Self-returning method or a generic
        // param, this line stops compiling. The pin protects the
        // documented object-safety guarantee; the sink's error is named,
        // as an associated type of a trait object is.
        let mut buf = [0u8; 4];
        let mut s = SliceSink::new(&mut buf);
        let d: &mut dyn SceSink<Error = CodecError> = &mut s;
        d.write_u32_le(0x0102_0304).unwrap();
        assert_eq!(buf, [0x04, 0x03, 0x02, 0x01]);
    }

    /// The names of the methods `text` declares at a trait's indentation, in
    /// the order they are declared.
    fn methods(text: &str) -> Vec<&str> {
        text.lines()
            .filter_map(|line| line.strip_prefix("    fn "))
            .map(|rest| rest.split(['(', '<']).next().unwrap_or(rest))
            .collect()
    }

    /// The face a body made once for every sink writes through has one slot,
    /// the write of bytes, which is all the write of a run's slices calls: a
    /// slot is linked for every sink presented whether a body calls it or
    /// not, so a second one would put that write of every such sink in every
    /// image (docs/adr/0228). Turns red where `ByteSink` gains a method.
    #[test]
    fn the_face_a_body_for_every_sink_writes_through_has_one_slot() {
        let codec = built(include_str!("codec.rs"));
        let face = region(codec, "pub(crate) trait ByteSink {", "\n}\n");
        assert_eq!(methods(face), ["put_bytes"], "the slots of a sink's face");
    }

    /// The one encoder of every table writes through that face alone: no
    /// sink's own write is named by the walker, so no table of a sink's slots
    /// is linked for it, and a number is encoded where it is written and
    /// handed over as bytes (docs/adr/0228, amending docs/adr/0180 D3). Turns
    /// red where the walker takes a `SceSink` again, or writes a number
    /// through a write of the sink's own.
    #[test]
    fn the_encoder_of_every_table_writes_through_the_one_slot_face_alone() {
        let walker = include_str!("table/walker.rs");
        assert!(
            !walker.contains("SceSink"),
            "the table encoder names a sink's own trait"
        );
        let (_, encode) = function(walker, "encode");
        assert!(
            encode.contains("sink: &mut dyn ByteSink,"),
            "the table encoder takes its sink by the one-slot face:\n{encode}"
        );
        let (_, row) = function(walker, "emit_row");
        assert!(
            row.contains("put_vle(sink, number)") && row.contains("put_quic_varint(sink, number)"),
            "a row's number is encoded where it is written:\n{row}"
        );
    }

    /// A number written through the one-slot face is the bytes a sink's own
    /// write of it writes: a ZInt and a QUIC variable-length integer of every
    /// length, each by one write. Turns red where `put_vle` or
    /// `put_quic_varint` encodes otherwise than `encode_zint` or
    /// `encode_quic_varint`, or hands the bytes over in more than one write.
    #[test]
    fn a_number_put_through_the_face_is_the_bytes_a_sinks_own_write_writes() {
        /// A face that keeps what it is handed and counts the writes.
        struct Kept {
            bytes: [u8; 16],
            len: usize,
            writes: usize,
        }
        impl ByteSink for Kept {
            fn put_bytes(&mut self, bytes: &[u8]) -> Result<(), SinkRefused> {
                let end = self.len + bytes.len();
                self.bytes[self.len..end].copy_from_slice(bytes);
                self.len = end;
                self.writes += 1;
                Ok(())
            }
        }
        let fresh = || Kept {
            bytes: [0; 16],
            len: 0,
            writes: 0,
        };
        let values: [u64; 9] = [
            0,
            0x7F,
            0x80,
            0x3FFF,
            0x4000,
            0x3FFF_FFFF,
            0x4000_0000,
            QUIC_VARINT_MAX,
            u64::MAX,
        ];
        for value in values {
            let mut put = fresh();
            assert_eq!(put_vle(&mut put, value), Ok(()));
            let mut room = [0u8; 16];
            let mut own = SliceSink::new(&mut room);
            own.write_vle_inner(value, 64).unwrap();
            let written = own.position();
            assert_eq!(
                &put.bytes[..put.len],
                &room[..written],
                "the ZInt of {value:#x}"
            );
            assert_eq!(put.writes, 1, "the ZInt of {value:#x} is one write");

            let value = value & QUIC_VARINT_MAX;
            let mut put = fresh();
            assert_eq!(put_quic_varint(&mut put, value), Ok(()));
            let mut room = [0u8; 16];
            let mut own = SliceSink::new(&mut room);
            own.write_quic_varint_inner(value).unwrap();
            let written = own.position();
            assert_eq!(
                &put.bytes[..put.len],
                &room[..written],
                "the QUIC variable-length integer of {value:#x}"
            );
            assert_eq!(put.writes, 1, "the QUIC integer of {value:#x} is one write");
        }
    }

    #[test]
    fn a_sink_table_holds_only_the_writes_a_sink_may_write_for_itself() {
        // Each method of `SceSink` but one that asks for `Self: Sized` is a slot
        // of every `dyn SceSink` table, which a library built
        // position-independent relocates when it loads. The trait holds the
        // writes a sink may write for itself; the writes made of them alone are
        // `SceSinkExt`'s, made where they are called.
        let codec = built(include_str!("codec.rs"));
        let sink = region(codec, "pub trait SceSink {", "\n}\n");
        assert_eq!(
            methods(sink),
            [
                "write_bytes",
                "position",
                "write_u8",
                "write_vle_inner",
                "write_vle_u16",
                "write_vle_u32",
                "write_vle_u64",
                "write_quic_varint_inner",
            ],
            "the methods of a sink"
        );
        // The widths of a VLE, which a sink may write for itself, are no slot of
        // a sink object's table: each asks for a sink of a known type, and a sink
        // object writes a VLE through `write_vle_inner` (docs/adr/0061, amendment
        // of 2026-12-13).
        let sized: Vec<&str> = methods(sink)
            .into_iter()
            .filter(|name| {
                let (_, text) = function(sink, name);
                let head = text.split('{').next().unwrap_or_default();
                head.contains("where\n        Self: Sized,")
            })
            .collect();
        assert_eq!(
            sized,
            ["write_vle_u16", "write_vle_u32", "write_vle_u64"],
            "the methods of a sink that are no slot of its table"
        );
        let helpers = region(codec, "pub trait SceSinkExt: SceSink {", "\n}\n");
        assert_eq!(
            methods(helpers),
            [
                "write_u16_le",
                "write_u16_be",
                "write_u32_le",
                "write_u32_be",
                "write_u64_le",
                "write_u64_be",
                "write_quic_varint_u8",
                "write_quic_varint_u16",
                "write_quic_varint_u32",
                "write_quic_varint_u64",
            ],
            "the writes made of a sink's own"
        );
        // One implementation covers every sink, a sink object among them, so
        // no sink writes one of these for itself.
        assert!(
            codec.contains("\nimpl<S: SceSink + ?Sized> SceSinkExt for S {}\n"),
            "every sink has the writes made of its own"
        );
    }

    // ── Tags a default arm holds ─────────────────────────────────

    /// Whether `wide` includes `narrow`, found by asking each tag up to the
    /// larger max: the definition `includes` decides by runs.
    fn includes_by_every_tag(wide: &TagSpace, narrow: &TagSpace) -> bool {
        (0..=wide.max().max(narrow.max())).all(|t| !narrow.admits(t) || wide.admits(t))
    }

    #[test]
    fn a_tag_space_admits_the_tags_its_bits_hold_and_no_arm_names() {
        let space = TagSpace::new(31, &[(0, 7), (26, 26)]);
        for tag in 0..=40 {
            let expected = matches!(tag, 8..=25 | 27..=31);
            assert_eq!(space.admits(tag), expected, "tag {tag}");
        }
    }

    #[test]
    fn a_tag_space_includes_another_exactly_when_every_tag_of_it_says_so() {
        let spaces = [
            TagSpace::new(3, &[(0, 2)]),
            TagSpace::new(3, &[(0, 1)]),
            TagSpace::new(3, &[(1, 2)]),
            TagSpace::new(3, &[]),
            TagSpace::new(7, &[(0, 2)]),
            TagSpace::new(7, &[(0, 2), (4, 7)]),
            TagSpace::new(31, &[(0, 7), (26, 26)]),
            TagSpace::new(31, &[(0, 7), (26, 31)]),
            TagSpace::new(255, &[(0, 2)]),
        ];
        for wide in &spaces {
            for narrow in &spaces {
                assert_eq!(
                    wide.includes(narrow),
                    includes_by_every_tag(wide, narrow),
                    "{wide:?} includes {narrow:?}"
                );
            }
        }
        // The pairs the definition is about, stated directly.
        assert!(spaces[0].includes(&TagSpace::new(3, &[(0, 2)])));
        assert!(spaces[1].includes(&spaces[0]));
        assert!(!spaces[0].includes(&spaces[1]));
        assert!(spaces[4].includes(&spaces[0]));
        assert!(!spaces[0].includes(&spaces[4]));
        assert!(spaces[0].includes(&spaces[5]));
    }

    #[test]
    fn the_largest_tag_space_is_decided_without_overflow() {
        let all = TagSpace::new(u64::MAX, &[(0, 2)]);
        let top = TagSpace::new(u64::MAX, &[(0, u64::MAX - 1)]);
        assert!(all.includes(&top));
        assert!(!top.includes(&all));
        assert!(all.admits(u64::MAX));
    }

    #[test]
    #[should_panic(expected = "known runs are not ascending with a gap between them")]
    fn runs_that_touch_are_refused_as_one_run_written_twice() {
        let _ = TagSpace::new(7, &[(0, 1), (2, 3)]);
    }

    #[test]
    #[should_panic(expected = "a known run is past the largest tag")]
    fn a_run_past_the_largest_tag_is_refused() {
        let _ = TagSpace::new(3, &[(0, 4)]);
    }

    #[test]
    fn a_masked_tag_space_admits_the_tags_of_its_domain_no_arm_names() {
        // An 8-bit header whose tag leaves bit 7 out, with three arms.
        let space = TagSpace::masked(0xFF, 0x80, &[(0x21, 0x21), (0x33, 0x33), (0x42, 0x42)]);
        assert_eq!(space.except(), 0x80);
        for tag in 0..=0x1FF {
            let expected = tag <= 0xFF && tag & 0x80 == 0 && !matches!(tag, 0x21 | 0x33 | 0x42);
            assert_eq!(space.admits(tag), expected, "tag {tag:#x}");
        }
    }

    #[test]
    fn a_tag_space_with_no_bit_left_out_is_the_unmasked_one() {
        assert_eq!(
            TagSpace::masked(7, 0, &[(0, 2)]),
            TagSpace::new(7, &[(0, 2)])
        );
    }

    #[test]
    fn masked_tag_spaces_include_one_another_exactly_when_every_tag_says_so() {
        let spaces = [
            TagSpace::new(15, &[(0, 2)]),
            TagSpace::new(15, &[(0, 7)]),
            TagSpace::masked(15, 0x8, &[(0, 2)]),
            TagSpace::masked(15, 0x8, &[(0, 7)]),
            TagSpace::masked(15, 0x8, &[]),
            TagSpace::masked(15, 0x4, &[(0, 1)]),
            TagSpace::masked(15, 0xC, &[(1, 1)]),
            TagSpace::masked(15, 0x1, &[(2, 2), (6, 6)]),
            TagSpace::masked(15, 0x6, &[(0, 0), (8, 9)]),
            TagSpace::masked(7, 0x2, &[(0, 0)]),
            TagSpace::masked(31, 0x10, &[(0, 7)]),
            TagSpace::masked(31, 0x5, &[(2, 10)]),
        ];
        for wide in &spaces {
            for narrow in &spaces {
                assert_eq!(
                    wide.includes(narrow),
                    includes_by_every_tag(wide, narrow),
                    "{wide:?} includes {narrow:?}"
                );
            }
        }
        // The domain decides: the whole tag admits 8, which the masked one
        // leaves out, so only the whole one includes the other.
        assert!(spaces[0].includes(&spaces[2]));
        assert!(!spaces[2].includes(&spaces[0]));
    }

    /// docs/adr/0100 §2.3: a tag a refusal in force covers is not a tag of
    /// the default arm, and a rule out of force refuses nothing. Turns red
    /// where `admits` stops reading `refused_by`, or reads a rule whose
    /// `in_force` is false.
    #[test]
    fn a_tag_space_leaves_out_the_tags_a_refusal_in_force_covers() {
        let strict = TagSpace::masked(0x7F, 0, &[(0x21, 0x21), (0x33, 0x33), (0x42, 0x42)])
            .refusing(&[(0x60, 0x60, true), (0x10, 0x10, true)]);
        let lenient = TagSpace::masked(0x7F, 0, &[(0x21, 0x21), (0x33, 0x33), (0x42, 0x42)])
            .refusing(&[(0x60, 0x60, true), (0x10, 0x10, false)]);
        for tag in 0..=0x7F {
            let named = matches!(tag, 0x21 | 0x33 | 0x42);
            let reserved = tag & 0x60 == 0x60;
            let marked = tag & 0x10 == 0x10;
            assert_eq!(
                strict.admits(tag),
                !named && !reserved && !marked,
                "{tag:#x}"
            );
            assert_eq!(lenient.admits(tag), !named && !reserved, "{tag:#x}");
        }
        assert!(TagSpace::rule_covers(0x75, 0x60, 0x60));
        assert!(!TagSpace::rule_covers(0x25, 0x60, 0x60));
    }

    /// The inclusion of two spaces that refuse tags is never wider than the
    /// definition: a conversion it accepts holds every tag in the target.
    /// Turns red where `includes` stops holding `self`'s rules against
    /// `other`, or `leaves_out` accepts a rule that covers a tag `other`
    /// admits.
    #[test]
    fn a_tag_space_that_refuses_includes_another_only_where_every_tag_says_so() {
        let spaces = [
            TagSpace::new(15, &[(0, 2)]),
            TagSpace::new(15, &[(0, 2)]).refusing(&[(0xC, 0xC, true)]),
            TagSpace::new(15, &[(0, 2)]).refusing(&[(0x8, 0x8, true)]),
            TagSpace::new(15, &[(0, 2)]).refusing(&[(0x8, 0x8, false)]),
            TagSpace::masked(15, 0x8, &[(0, 2)]).refusing(&[(0x4, 0x4, true)]),
            TagSpace::new(7, &[(0, 2)]).refusing(&[(0x8, 0x8, true)]),
        ];
        for wide in &spaces {
            for narrow in &spaces {
                if wide.includes(narrow) {
                    assert!(
                        includes_by_every_tag(wide, narrow),
                        "{wide:?} includes {narrow:?}"
                    );
                }
            }
        }
        // A rule inside one of the source's, and a rule over tags past the
        // source's domain, take nothing the source admits.
        assert!(spaces[1].includes(&spaces[2]));
        assert!(!spaces[2].includes(&spaces[1]));
        assert!(spaces[2].includes(&spaces[4]));
        assert!(spaces[5].includes(&TagSpace::new(7, &[(0, 2)])));
        // A rule out of force is no rule.
        assert!(spaces[3].includes(&spaces[0]));
        assert!(spaces[0].includes(&spaces[3]));
    }

    #[test]
    fn the_largest_masked_tag_space_is_decided_without_overflow() {
        let top = 1u64 << 63;
        let masked = TagSpace::masked(u64::MAX, top, &[(0, 2)]);
        let whole = TagSpace::new(u64::MAX, &[(0, 2)]);
        assert!(masked.admits(top - 1));
        assert!(!masked.admits(u64::MAX));
        assert!(whole.includes(&masked));
        assert!(!masked.includes(&whole));
        // Every even tag is an arm's, so this space admits none: every space
        // includes it, and it includes none that admits a tag.
        let none = TagSpace::masked(u64::MAX, 1, &[(0, u64::MAX - 1)]);
        assert!(!(0..=64).any(|t| none.admits(t)) && !none.admits(u64::MAX));
        assert!(masked.includes(&none));
        assert!(!none.includes(&masked));
    }

    #[test]
    #[should_panic(expected = "known runs are not ascending with a gap between them")]
    fn runs_that_touch_within_the_domain_are_refused_as_one_run_written_twice() {
        // 4 to 7 set bit 2, which the tag leaves out: 3 and 8 are neighbours.
        let _ = TagSpace::masked(15, 0x4, &[(0, 3), (8, 8)]);
    }

    #[test]
    #[should_panic(expected = "a known run starts or ends on a tag that sets an excepted bit")]
    fn a_run_on_a_tag_outside_the_domain_is_refused() {
        let _ = TagSpace::masked(15, 0x8, &[(8, 8)]);
    }
}
