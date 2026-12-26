// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The MCU frame instrument of a codec's lent decode, and of a reply's encode,
//! from a value and from a byte string its sender walks.
//!
//! Each entry point below calls the lent `decode_into`, or the `encode`, of one
//! committed codec golden, so that code exists in an object for the target and
//! its frame can be read from its prologue (`scripts/codec_frame_probe.sh`,
//! through `tools/mcu_stack`). Three are the shapes a group's elements take
//! where its arm holds them (docs/adr/0065 §6, amendment of 2026-11-05): a
//! chain whose kinds decide the arm (`chain`), a bare entry's chain placed at
//! its first entry of the kind (`placed`), and two lists of one count
//! (`paired`). Two are a reply (`reply`): a response whose variant's arm holds a
//! body that holds a chain and a variant of its own, decoded lent into a value
//! the caller holds and encoded from one by reference, at a deployment's
//! profile, since the protocol states no bound of its chains (docs/adr/0077
//! §7, note of 2026-11-05 on a lent reply decode). The value lives behind the
//! caller's pointer in both, so a frame of either holds only what the code
//! itself keeps.
//!
//! What a frame is held to is computed here, not written in the script: each
//! `SCE_CODEC_FRAME_<SHAPE>_LIST` is a symbol as many bytes long as one inline
//! list of that codec, as its storage profile holds it on this target. A frame
//! that holds a whole list is at least that long, so the script refuses a frame
//! that is not shorter. `nm --print-size` reads the length without running
//! anything. A reply's arm holds a list as long as the response's own, so a
//! frame that holds the arm, or the value, is refused by the same length.
//!
//! Three more write a gated list where a value holds it (`maybe`), through the
//! three `Maybe` writes generated code calls on one: `get_or_insert_with` of
//! the runtime's `Unfilled`, the empty chain a read installs before it fills
//! it, and `insert` and `set`. A write that took the list through its own
//! frame, on the way in or out, holds a whole list there.
//!
//! One more encodes an extension entry of a reply whose byte body its sender
//! walks (`reply`, `walked_encode`): the attachment of a cached sample, held
//! in a chain of chunks and lent as `FrameRun::walked` (docs/adr/0204). The
//! encode calls through the walker in one function of the runtime, and this
//! crate's walker, [`Chained`], is the implementation that call reaches in
//! the image, so the script states the call and reads the stack below it:
//! the write's own frames, the walker's and the write of each slice it
//! hands. A frame of that chain is held to the reply's list, as the other
//! encode's are.
//!
//! One more writes the same chain of chunks through the write of a run a
//! cold body makes (`cold::put_run`) into a counter (`cold_run_count`), a
//! second sink type a walked run is written into. It is no root of a stack
//! reading: the script reads the image's symbols for it, and holds that the
//! slices of a walked run are written by one function for both sinks, that
//! the cold write of a run is one function for its one sink, and that no
//! sink's write of a QUIC variable-length integer or of a fixed-width integer
//! is in the image, since no codec of its set writes one (docs/adr/0228).
//!
//! One more writes a value by its table (`table_encode`), through the one
//! encoder of every table (docs/adr/0180, D3): a value of a ZInt and a QUIC
//! variable-length integer, its table stated here as generated code states a
//! codec's. The encoder writes through the one-slot face a sink is presented
//! by and encodes each number where it writes it, so the script holds that the
//! image, which now writes a table and a QUIC field, still holds no sink's
//! write of a QUIC variable-length integer, and holds the encoding of one
//! (`codec::encode_quic_varint`) once (docs/adr/0228). The encoder is one body
//! for every table and holds the write of every form, so a set whose tables
//! hold no QUIC field holds the same: the encoding once, no sink's write of it.
//!
//! Two more entry points take a lent value into an owned one
//! (`try_into_owned_in`), the chain codec's and the paired one's, and are read
//! for the calls they reach rather than for their frames: the projection walks
//! a list by value and stops part way where an entry does not fit, and the
//! walk's drop of the entries it did not reach must hold no bounds check
//! (docs/adr/0180, D2). The script refuses a projection that reaches the
//! bounds-check panic, after a control that indexes a slice has shown the
//! reading finds one.
//!
//! One more calls an algorithm, the committed `algorithm_bytes_equal` golden,
//! whose loop reads two indexes the interval analysis proved in range
//! (`algorithm`, `bytes_equal`). The script reads every entry point for a call
//! of any panic entry point and refuses one that reaches it (docs/adr/0219,
//! D5): a stop of the runtime panics only where debug assertions are on, and
//! this crate is built for release. It also refuses an algorithm that reaches
//! the runtime's stop, the call a proven read's bounds test makes where it
//! stays: the generated Rust compares each index with the length of the slice
//! it reads in `usize`, so the release build removes the test wherever it
//! copies the read (docs/adr/0219, D7), and whether it copies it is its
//! optimization level's to decide (D4 as amended). A control reads a slice by
//! `proven::at` at an index nothing bounds and must reach the stop.
//!
//! Four more read the views of the bodies set (`bodies`, docs/adr/0225, D7,
//! fourth amendment of 2026-12-20): over each of two entry codecs, a chain
//! that reads the body of a known identity by a codec and one that reads
//! none, each stating its admission, all handed one hook, [`Lender`], which
//! is shown each entry and lent the view of each body a codec reads. They are
//! no root of a stack reading: the script reads the image's symbols for them,
//! and holds that the chains over each entry codec are walked by one instance
//! of the runtime's walker for each hook, beside one judgement of an
//! admission and one read of a body out of the walk for the set's bodies, and
//! prints the bytes of the walks and the judgement.
//!
//! Two more read the two chains that read a body handed [`Quiet`], a hook
//! whose `BodyHook`s are empty, as a consumer's are (`bodies`, `quiet`,
//! docs/adr/0225, D7, fifth amendment of 2026-12-20). The script holds that
//! the image holds no read of a body generic over that hook, and one judgement
//! of a body for the set's bodies, generic over no hook. It reads the image's
//! bytes by section at the profile this crate states for a consumer's x86_64
//! image, too (`consumer`), and holds the data of the chains' site rules to
//! none at both.
//!
//! Two more read the same two chains by the document's own set, an admission
//! the read names as a type (`ByDocument`, docs/adr/0225, D7, ninth
//! amendment), handed [`Documented`], a hook as empty as [`Quiet`]
//! (`bodies`, `by_document`). The script holds that the chains over each
//! entry codec are walked by one instance of the straight read for that hook
//! and by no instance of the walker, and that neither entry point reaches the
//! walker or the judgement of a set, which the reads handed [`Quiet`]
//! reach.
//!
//! Sixteen more read the chains of the walks set (`walks`, the same
//! amendment), the shapes a consumer's chains take: twelve chains over one
//! entry codec and four over another, which hands each entry one input, each
//! ruled by its entries' mark and reserving an encoding, most reading no body,
//! some keeping entries in slots, one noting a kind and one held to a law. Of
//! the twelve, two keep the body of the stamp as its view, one keeps the body
//! of the origin, and nine keep none. All are handed [`Observer`], which reads
//! each entry's header and body and stores them, and whose `BodyHook`s are
//! empty. The script holds that the twelve are walked by one instance of the
//! walker, whatever bodies their views keep (docs/adr/0225, D7, amendment of
//! 2026-12-25), that the four, whose walks are types of their chains, are
//! walked by two once equal functions are folded, and that the image holds no
//! read of a body generic over the hook, and prints each instance of
//! the walker, the judgements and the reads of a body, with their bytes, at
//! both profiles, and their disassembly where it is asked for.
//!
//! Four more read one chain that knows one identity (`sole`, docs/adr/0173,
//! decision 4, amendment of 2026-12-25), the shape a message's one extension
//! it may leave out takes: its entry kept, its body read by a codec. No golden
//! holds a site its build reads in place, so the chain is stated here as
//! generated code states a set's, over the walks set's entry codec and the
//! set's bodies: at a site read out of line, by the walker and by the
//! straight read; at the site of a chain its build names, which reads its one
//! last entry in place and any other frame by that straight read
//! (`SoleLast`, docs/adr/0225, D7, fifteenth amendment); and at a site that
//! holds the straight read's loop (`Straight`). The script holds that the
//! last three reach no walker and no judgement of a set and that the last
//! reaches no walk out of line, and prints the four with their bytes, and
//! their disassembly where it is asked for.
//!
//! Two more read one message of many chains (`message`, docs/adr/0225, D7,
//! eleventh amendment): one dispatch over eight codecs of the walks set, each
//! with a chain and a table of identities of its own, generated with a build's
//! lists by the tree's generator and not staged from a golden, since no golden
//! holds a codec on a build's hot path or a chain its build names. Two of the
//! codecs are hot, a third has the last entry of its chain read in place, and
//! five are cold.
//! Both are handed [`MessageObserver`], and one reads by the document's own
//! set. The script holds that its chains are walked by one instance out of
//! line, that no more loops stand in the reads by the document than the build
//! names, and the bytes of the reads, the walk and the judgement of a body to
//! the figures of `message.budget`, at both profiles.
//!
//! The entry points are `#[no_mangle] extern "C"` so that neither the linker
//! nor LTO removes them and their names reach the disassembly unmangled.

#![no_std]
#![allow(dead_code)]

use core::ffi::c_void;
use core::mem::{align_of, offset_of, size_of};

use sce_forge_runtime::codec::{
    codec_number, places_of, Admits, AdmitsReading, BodyHook, Bounded, ByDocument, ChainAdmit,
    ChainBodies, ChainBodiesShown, ChainEnd, ChainHook, ChainRules, ChainScanTable, ChainSite,
    ChainSiteRule, ChainTable, ChainTables, CodecError, Copying, CountSink, EntryRefused, FrameRun,
    HoldsBytes, HoldsList, Kept, Lent, Maybe, OnBytes, Repeat, RunWalk, SceBytes, SceCursor,
    SceReader, SliceSink, SoleLast, Span, Straight, Unfilled, NO_PLACE, NO_PLACES,
};
use sce_forge_runtime::table::{
    CodecRow, CodecTable, Form, StatedScalar, TableForm, TableKey, TableType,
};

// The committed goldens, staged here by `scripts/codec_frame_probe.sh`: the
// codecs and the algorithm the entry points below name, and every sibling they
// reach. Each names the codecs it holds as siblings (`use super::<codec>`), and
// the module of the set's shared bodies the codecs its bodies read
// (docs/adr/0225, D6), so all of them are modules of the crate root, declared
// by the script as it stages them. The set of the message is a tree of its own,
// the module `message` beside them.
include!("staged_modules.rs");

use codec_bodies_entry_one::CodecBodiesEntryOneView;
use codec_bodies_entry_two::CodecBodiesEntryTwoView;
use codec_bodies_one_plain::CodecBodiesOnePlainView;
use codec_bodies_one_reading::CodecBodiesOneReadingView;
use codec_bodies_two_plain::CodecBodiesTwoPlainView;
use codec_bodies_two_reading::CodecBodiesTwoReadingView;
use codec_chain_has_envelope::{
    CodecChainHasEnvelope, CodecChainHasEnvelopeExtensionsField, CodecChainHasEnvelopeOwned,
};
use codec_chain_has_marker::{CodecChainHasMarker, CodecChainHasMarkerExtensionsField};
use codec_repeat_elem::CodecRepeatElem;
use codec_repeat_unconditional_count::{
    CodecRepeatUnconditionalCount, CodecRepeatUnconditionalCountLinksField,
    CodecRepeatUnconditionalCountOwned,
};
use codec_walks_entry::{
    CodecWalksEntryHook, CodecWalksEntryView, CodecWalksEntryViewVariant, CodecWalksEntryWalk,
};
use codec_walks_handed_entry::{CodecWalksHandedEntryView, CodecWalksHandedEntryViewVariant};
use codec_zenoh_err::CodecZenohErrExtensionsField;
use codec_zenoh_ext_entry::{
    CodecZenohExtEntryEnvelopeParts, CodecZenohExtEntryIn, CodecZenohExtEntryWire,
};
use codec_zenoh_ext_zbuf::CodecZenohExtZbufParts;
use codec_zenoh_reply::CodecZenohReplyExtensionsField;
use codec_zenoh_response::{CodecZenohResponseExtensionsField, CodecZenohResponseIn};
use message::codec_walks_message::CodecWalksMessageView;
use shared_bodies::SetBodies;

/// The profile every entry point decodes at: bytes borrowed from the frame,
/// lists inline at the bound each document states.
type Profile = Lent<'static>;

/// The list of extension entries each chain codec holds, as the profile holds it.
type ChainList = <Profile as HoldsList<CodecChainHasEnvelopeExtensionsField>>::List<
    CodecZenohExtEntryIn<Profile>,
>;
type PlacedList =
    <Profile as HoldsList<CodecChainHasMarkerExtensionsField>>::List<CodecZenohExtEntryIn<Profile>>;
/// The first of the two lists of one count, as the profile holds it.
type PairedList =
    <Profile as HoldsList<CodecRepeatUnconditionalCountLinksField>>::List<CodecRepeatElem>;

/// The entries a deployment holds of each extension chain of a reply. The
/// protocol states no depth for them, so `Inline` holds none, and a reply is
/// decoded at a deployment, as a bare-metal client decodes one (docs/adr/0077
/// §7). Sixteen is a capacity such a client may give, and makes a list long
/// enough that a frame holding one stands well apart from one holding none.
const KIT_EXTENSIONS: usize = 16;

/// A deployment of the probe's own, as a deployment's file declares one: the
/// extension chains of a response, a reply and an error, each held inline at
/// [`KIT_EXTENSIONS`] entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kit;

/// The list [`Kit`] holds each extension chain in: the language's list, held in
/// the value, as every list a profile holds a codec's list in is.
type KitList<T> =
    sce_forge_runtime::codec::BoundedList<T, KIT_EXTENSIONS, sce_forge_runtime::portable::Inline>;

impl HoldsList<CodecZenohResponseExtensionsField> for Kit {
    type List<T>
        = KitList<T>
    where
        T: Default + core::fmt::Debug + Clone + PartialEq;
}

impl HoldsList<CodecZenohReplyExtensionsField> for Kit {
    type List<T>
        = KitList<T>
    where
        T: Default + core::fmt::Debug + Clone + PartialEq;
}

impl HoldsList<CodecZenohErrExtensionsField> for Kit {
    type List<T>
        = KitList<T>
    where
        T: Default + core::fmt::Debug + Clone + PartialEq;
}

/// The profile a reply is decoded at: bytes borrowed from the frame, lists as
/// [`Kit`] holds them.
type KitProfile = Lent<'static, Kit>;
/// A response, the value a lent reply decode fills and an encode reads.
type Response = CodecZenohResponseIn<KitProfile>;
/// The response's own extension chain, as the deployment holds it.
type ResponseList = <KitProfile as HoldsList<CodecZenohResponseExtensionsField>>::List<
    CodecZenohExtEntryIn<KitProfile>,
>;

/// The entries [`Owner`] holds of every list, the chain codec's bound.
const OWNED_ENTRIES: usize = 4;

/// The bytes [`Owner`] holds of every byte string.
const OWNED_BYTES: usize = 16;

/// A deployment of the probe's own that an owned value of the chain codec is
/// held at: every list inline at [`OWNED_ENTRIES`] and every byte string
/// inline at [`OWNED_BYTES`]. `Inline` holds an extension's byte body at the
/// bound the protocol states, which no 32-bit target has room for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Owner;

/// The list [`Owner`] holds every list in.
type OwnedList<T> =
    sce_forge_runtime::codec::BoundedList<T, OWNED_ENTRIES, sce_forge_runtime::portable::Inline>;

impl<Tag> HoldsList<Tag> for Owner {
    type List<T>
        = OwnedList<T>
    where
        T: Default + core::fmt::Debug + Clone + PartialEq;
}

impl<Tag> HoldsBytes<Tag> for Owner {
    type Bytes = SceBytes<OWNED_BYTES, sce_forge_runtime::portable::Inline>;
}

impl Copying for Owner {}

/// One inline chain list's length in bytes, as the length of this symbol.
#[no_mangle]
#[used]
pub static SCE_CODEC_FRAME_CHAIN_LIST: [u8; size_of::<ChainList>()] = [0; size_of::<ChainList>()];

/// One inline list of the bare entry's chain, as the length of this symbol.
#[no_mangle]
#[used]
pub static SCE_CODEC_FRAME_PLACED_LIST: [u8; size_of::<PlacedList>()] =
    [0; size_of::<PlacedList>()];

/// One inline list of the two of one count, as the length of this symbol.
#[no_mangle]
#[used]
pub static SCE_CODEC_FRAME_PAIRED_LIST: [u8; size_of::<PairedList>()] =
    [0; size_of::<PairedList>()];

/// A gated extension chain as a response holds it: the place a lent reply
/// decode fills, and the `maybe` entry points write.
type GatedList = Maybe<ResponseList>;

/// A gated extension chain of one entry or more, as a reply holds it: the
/// place a lent reply decode installs a chain in and fills it.
type GatedChain = Maybe<Bounded<ResponseList, { usize::MAX }, 1>>;

/// One inline list a gated list holds, as the length of this symbol: the
/// ceiling of each write of a gated list.
#[no_mangle]
#[used]
pub static SCE_CODEC_FRAME_MAYBE_LIST: [u8; size_of::<ResponseList>()] =
    [0; size_of::<ResponseList>()];

/// One inline extension chain of a reply, as the length of this symbol: the
/// ceiling of the reply's decode and of its encode alike.
#[no_mangle]
#[used]
pub static SCE_CODEC_FRAME_REPLY_LIST: [u8; size_of::<ResponseList>()] =
    [0; size_of::<ResponseList>()];

/// A staticlib for a bare target names what happens on panic. This crate is
/// compiled and disassembled, never run, and `panic = "abort"` keeps the
/// unwinder out of the frames read.
#[panic_handler]
fn on_panic(_info: &core::panic::PanicInfo) -> ! {
    loop {}
}

fn outcome(decoded: Result<(), CodecError>) -> i32 {
    match decoded {
        Ok(()) => 0,
        Err(_) => 1,
    }
}

/// Decode `len` bytes at `bytes` into the `codec_chain_has_envelope` value at
/// `out`, through its lent `decode_into`.
///
/// # Safety
///
/// `bytes` points at `len` readable bytes that outlive every read of the value
/// at `out`, and `out` at a value of `CodecChainHasEnvelope`.
#[no_mangle]
pub unsafe extern "C" fn sce_codec_frame_chain_decode_into(
    bytes: *const u8,
    len: usize,
    out: *mut c_void,
) -> i32 {
    let frame: &'static [u8] = core::slice::from_raw_parts(bytes, len);
    let out = &mut *out.cast::<CodecChainHasEnvelope<'static>>();
    outcome(CodecChainHasEnvelope::decode_into(
        &mut SceCursor::new(frame),
        out,
    ))
}

/// Decode into a `codec_chain_has_marker` value, as
/// [`sce_codec_frame_chain_decode_into`] does into its codec.
///
/// # Safety
///
/// As [`sce_codec_frame_chain_decode_into`], `out` pointing at a value of
/// `CodecChainHasMarker`.
#[no_mangle]
pub unsafe extern "C" fn sce_codec_frame_placed_decode_into(
    bytes: *const u8,
    len: usize,
    out: *mut c_void,
) -> i32 {
    let frame: &'static [u8] = core::slice::from_raw_parts(bytes, len);
    let out = &mut *out.cast::<CodecChainHasMarker<'static>>();
    outcome(CodecChainHasMarker::decode_into(
        &mut SceCursor::new(frame),
        out,
    ))
}

/// Decode into a `codec_repeat_unconditional_count` value, as
/// [`sce_codec_frame_chain_decode_into`] does into its codec.
///
/// # Safety
///
/// As [`sce_codec_frame_chain_decode_into`], `out` pointing at a value of
/// `CodecRepeatUnconditionalCount`.
#[no_mangle]
pub unsafe extern "C" fn sce_codec_frame_paired_decode_into(
    bytes: *const u8,
    len: usize,
    out: *mut c_void,
) -> i32 {
    let frame: &'static [u8] = core::slice::from_raw_parts(bytes, len);
    let out = &mut *out.cast::<CodecRepeatUnconditionalCount<'static>>();
    outcome(CodecRepeatUnconditionalCount::decode_into(
        &mut SceCursor::new(frame),
        out,
    ))
}

/// Decode into a `codec_zenoh_response` value at the deployment [`Kit`], as
/// [`sce_codec_frame_chain_decode_into`] does into its codec: a lent reply
/// decode, whose variant installs the arm the frame names and decodes the
/// reply's chain and push body where the arm holds them.
///
/// # Safety
///
/// As [`sce_codec_frame_chain_decode_into`], `out` pointing at a value of
/// `CodecZenohResponseIn<Lent<'static, Kit>>`.
#[no_mangle]
pub unsafe extern "C" fn sce_codec_frame_reply_decode_into(
    bytes: *const u8,
    len: usize,
    out: *mut c_void,
) -> i32 {
    let frame: &'static [u8] = core::slice::from_raw_parts(bytes, len);
    let out = &mut *out.cast::<Response>();
    outcome(Response::decode_into(&mut SceCursor::new(frame), out))
}

/// Encode the `codec_zenoh_response` value at `value` into the `len` bytes at
/// `window`, through its `encode` over a [`SliceSink`]: the write a bare-metal
/// client makes of a value it holds, read by reference. Answers the bytes
/// written, or -1 where the window is too short.
///
/// # Safety
///
/// `value` points at a value of `CodecZenohResponseIn<Lent<'static, Kit>>`
/// whose borrowed bytes are readable, and `window` at `len` writable bytes that
/// alias nothing the value borrows.
#[no_mangle]
pub unsafe extern "C" fn sce_codec_frame_reply_encode(
    value: *const c_void,
    window: *mut u8,
    len: usize,
) -> isize {
    let value = &*value.cast::<Response>();
    let mut sink = SliceSink::new(core::slice::from_raw_parts_mut(window, len));
    match value.encode(&mut sink) {
        Ok(()) => sink.position() as isize,
        Err(_) => -1,
    }
}

/// The bytes one chunk of a chain holds at most.
const CHUNK_BYTES: usize = 32;

/// One chunk of the chain a sender holds a byte string in: its bytes, how
/// many of them are the string's, and the chunk after it.
#[repr(C)]
pub struct Chunk {
    /// The chunk after this one; none at the chain's end.
    next: Option<&'static Chunk>,
    /// How many of `bytes` are the string's.
    used: usize,
    /// The chunk's room.
    bytes: [u8; CHUNK_BYTES],
}

impl Chunk {
    /// The bytes of the string this chunk holds: its whole room where `used`
    /// says more than that.
    fn held(&self) -> &[u8] {
        self.bytes.get(..self.used).unwrap_or(&self.bytes)
    }
}

/// A byte string that lies in a chain of chunks, as its sender walks it
/// (docs/adr/0204): no array of the chunks' slices is laid out, so the string
/// lies in any number of chunks. It is the walker an encode of this image
/// reaches through a run's `&dyn RunWalk`.
pub struct Chained {
    /// The first chunk; none for a string of no byte.
    first: Option<&'static Chunk>,
}

impl RunWalk for Chained {
    fn len(&self) -> usize {
        let mut bytes = 0usize;
        let mut at = self.first;
        while let Some(chunk) = at {
            bytes = bytes.saturating_add(chunk.held().len());
            at = chunk.next;
        }
        bytes
    }

    fn each(&self, mut f: OnBytes<'_>) {
        let mut at = self.first;
        while let Some(chunk) = at {
            f.call(chunk.held());
            at = chunk.next;
        }
    }
}

/// Encode an extension entry of a reply whose byte body lies in the chain of
/// chunks that starts at `first`, with the header `header`, into the `len`
/// bytes at `window`, through the entry of the byte-body arm over a
/// [`SliceSink`]: the write a bare-metal client makes of a cached sample's
/// attachment from the chunks that hold it. The body is lent as a run its
/// sender walks ([`FrameRun::walked`] over [`Chained`]), so the length
/// prefix is the chain's bytes together and each chunk is one write. Answers
/// the bytes written, or -1 where the window is too short.
///
/// # Safety
///
/// `first` is null or points at a [`Chunk`] whose chain ends, every chunk of
/// it readable for the whole call, and `window` at `len` writable bytes that
/// alias no chunk.
#[no_mangle]
pub unsafe extern "C" fn sce_codec_frame_reply_walked_encode(
    header: u8,
    first: *const c_void,
    window: *mut u8,
    len: usize,
) -> isize {
    let chain = Chained {
        first: first.cast::<Chunk>().as_ref(),
    };
    let Some(value) = Bounded::new(FrameRun::walked(&chain)) else {
        return -1;
    };
    let mut sink = SliceSink::new(core::slice::from_raw_parts_mut(window, len));
    let written = CodecZenohExtEntryWire::encode_codec_zenoh_ext_zbuf(
        &CodecZenohExtEntryEnvelopeParts { header },
        &CodecZenohExtZbufParts { value },
        &mut sink,
    );
    match written {
        Ok(()) => sink.position() as isize,
        Err(_) => -1,
    }
}

/// Count the bytes of the byte string that lies in the chain of chunks that
/// starts at `first`, written by the write of a run a cold body makes
/// (`cold::put_run`) into a [`CountSink`]: a sink type of its own beside the
/// [`SliceSink`] of [`sce_codec_frame_reply_walked_encode`], so the image
/// holds a walked run's write for two sinks, which the script reads off its
/// symbols (docs/adr/0228).
///
/// # Safety
///
/// `first` is null or points at a chain of chunks, each readable, that ends.
#[no_mangle]
pub unsafe extern "C" fn sce_codec_frame_cold_run_count(first: *const c_void) -> usize {
    let chain = Chained {
        first: first.cast::<Chunk>().as_ref(),
    };
    let mut count = CountSink::new();
    match sce_forge_runtime::cold::put_run(&mut count, &chain) {
        Ok(()) => count.len(),
        Err(never) => match never {},
    }
}

/// A value written by its table (docs/adr/0180, D3): a ZInt and a QUIC
/// variable-length integer, the two numbers whose encoding the one encoder of
/// every table makes where it writes them (docs/adr/0228).
#[repr(C)]
pub struct Tabled {
    /// A ZInt held to 32 bits.
    id: u32,
    /// A QUIC variable-length integer held to 64 bits.
    stream: u64,
}

/// The rows of [`Tabled`]'s table, one per field in wire order.
const TABLED_ROWS: [CodecRow; 2] = [
    CodecRow::new(
        offset_of!(Tabled, id),
        Form::ZInt {
            bits: 32,
            into: Some(<u32 as StatedScalar>::SCALAR),
        },
    ),
    CodecRow::new(
        offset_of!(Tabled, stream),
        Form::QuicVarint {
            bits: 64,
            into: Some(<u64 as StatedScalar>::SCALAR),
        },
    ),
];

impl sce_forge_runtime::__private::Sealed for Tabled {}

// SAFETY: each row's offset is its field's own (`offset_of!`), the place of
// each field is the integer its row's form writes, and every field is a row;
// the size and the alignment are the type's own, which `CodecTable::new` and
// `LAID_OUT` hold the table to.
unsafe impl TableType for Tabled {
    const TABLE: &'static CodecTable = &CodecTable::new(
        TableKey {
            document: 0,
            codec: "tabled",
            form: TableForm::Owned { profile: "inline" },
        },
        size_of::<Tabled>(),
        align_of::<Tabled>(),
        &TABLED_ROWS,
    );
}

/// Encode the [`Tabled`] at `value` by its table into the `len` bytes at
/// `window`, through the one encoder of every table over a [`SliceSink`]
/// (`table::write`). Answers the bytes written, or -1 where the window is
/// too short or the encode refuses the value.
///
/// # Safety
///
/// `value` points at a readable `Tabled`, and `window` at `len` writable
/// bytes that do not alias it.
#[no_mangle]
pub unsafe extern "C" fn sce_codec_frame_table_encode(
    value: *const c_void,
    window: *mut u8,
    len: usize,
) -> isize {
    let value = &*value.cast::<Tabled>();
    let mut sink = SliceSink::new(core::slice::from_raw_parts_mut(window, len));
    match sce_forge_runtime::table::write(value, &mut sink) {
        Ok(()) => sink.position() as isize,
        Err(_) => -1,
    }
}

/// Install an empty chain in the gated chain at `out` where it holds none, as
/// a generated read does before it fills the chain where it lies
/// (`get_or_insert_with(Unfilled::unfilled)`), and answer its length. A chain
/// holds one entry or more, so its `Default` is a list of one entry, which an
/// install that made it would build whole in this frame and move.
///
/// # Safety
///
/// `out` points at a gated chain of a reply at the deployment [`Kit`].
#[no_mangle]
pub unsafe extern "C" fn sce_codec_frame_maybe_fill(out: *mut c_void) -> usize {
    let out = &mut *out.cast::<GatedChain>();
    out.get_or_insert_with(Unfilled::unfilled).len()
}

/// Hold an empty list in the gated list at `out`, the list it held dropped,
/// as a generated projection does (`insert(Default::default())`), and answer
/// its length.
///
/// # Safety
///
/// As [`sce_codec_frame_maybe_fill`].
#[no_mangle]
pub unsafe extern "C" fn sce_codec_frame_maybe_insert(out: *mut c_void) -> usize {
    let out = &mut *out.cast::<GatedList>();
    out.insert(Default::default()).len()
}

/// Hold an empty list in the gated list at `out`, the list it held dropped.
///
/// # Safety
///
/// As [`sce_codec_frame_maybe_fill`].
#[no_mangle]
pub unsafe extern "C" fn sce_codec_frame_maybe_set(out: *mut c_void) {
    let out = &mut *out.cast::<GatedList>();
    out.set(Default::default());
}

/// Take the lent `codec_chain_has_envelope` value at `value` into an owned one
/// at [`Owner`], written to `out`: `try_collect_held` drains the chain's list
/// where the arm holds it, and where an entry's projection fails or the owned list is full
/// it stops and drops the entries it did not reach. Answers 0, or 1 where the
/// projection refused the value.
///
/// # Safety
///
/// `value` points at a value of `CodecChainHasEnvelope<'static>` whose
/// borrowed bytes are readable, which the call takes: the caller neither uses
/// nor drops it after. `out` points at writable room for a
/// `CodecChainHasEnvelopeOwned<Owner>` that holds no value.
#[no_mangle]
pub unsafe extern "C" fn sce_codec_frame_chain_try_into_owned(
    value: *const c_void,
    out: *mut c_void,
) -> i32 {
    let lent = core::ptr::read(value.cast::<CodecChainHasEnvelope<'static>>());
    match lent.try_into_owned_in::<Owner>() {
        Ok(owned) => {
            out.cast::<CodecChainHasEnvelopeOwned<Owner>>().write(owned);
            0
        }
        Err(_) => 1,
    }
}

/// Take the lent `codec_repeat_unconditional_count` value at `value` into an
/// owned one at the inline profile, written to `out`, as
/// [`sce_codec_frame_chain_try_into_owned`] does: each of its lists is drained
/// into the owned one where it stands (`try_collect_bounded`), the two of one
/// count where their pair holds them (`try_collect_aligned`).
///
/// # Safety
///
/// As [`sce_codec_frame_chain_try_into_owned`], `value` pointing at a value
/// of `CodecRepeatUnconditionalCount<'static>` and `out` at room for a
/// `CodecRepeatUnconditionalCountOwned<Inline>`.
#[no_mangle]
pub unsafe extern "C" fn sce_codec_frame_paired_try_into_owned(
    value: *const c_void,
    out: *mut c_void,
) -> i32 {
    let lent = core::ptr::read(value.cast::<CodecRepeatUnconditionalCount<'static>>());
    match lent.try_into_owned_in::<sce_forge_runtime::codec::Inline>() {
        Ok(owned) => {
            out.cast::<CodecRepeatUnconditionalCountOwned<sce_forge_runtime::codec::Inline>>()
                .write(owned);
            0
        }
        Err(_) => 1,
    }
}

/// Whether the `len_a` bytes at `a` and the `len_b` bytes at `b` are the
/// same, by the `algorithm_bytes_equal` golden: a loop that reads both at an
/// index the interval analysis proved below their lengths. Answers 1 or 0.
///
/// # Safety
///
/// `a` points at `len_a` readable bytes and `b` at `len_b`.
#[no_mangle]
pub unsafe extern "C" fn sce_codec_frame_algorithm_bytes_equal(
    a: *const u8,
    len_a: usize,
    b: *const u8,
    len_b: usize,
) -> u8 {
    let a = core::slice::from_raw_parts(a, len_a);
    let b = core::slice::from_raw_parts(b, len_b);
    u8::from(algorithm_bytes_equal::bytes_equal(a, b))
}

/// The hook every read of the bodies set is handed: shown each entry of both
/// entry codecs' chains and lent the view of each body a codec reads, by one
/// `BodyHook` for every view. It counts what it is shown, so no read of it is
/// one the build may leave out.
#[derive(Default)]
pub struct Lender {
    /// What the hook was shown, folded into one number.
    shown: u32,
}

impl<'f, B: ?Sized> BodyHook<'f, B> for Lender {
    const SHOWS: bool = true;

    fn body(
        &mut self,
        _site: ChainSite,
        id: u64,
        _body: &B,
        bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        self.shown = self
            .shown
            .wrapping_add(id as u32)
            .wrapping_add(bytes.len() as u32);
        Ok(())
    }
}

impl<'f> ChainHook<'f, CodecBodiesEntryOneView> for Lender {
    fn entry(
        &mut self,
        _site: ChainSite,
        _entry: &CodecBodiesEntryOneView,
        bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        self.shown = self.shown.wrapping_add(bytes.len() as u32);
        Ok(())
    }
}

impl<'f> ChainHook<'f, CodecBodiesEntryTwoView> for Lender {
    fn entry(
        &mut self,
        _site: ChainSite,
        _entry: &CodecBodiesEntryTwoView,
        bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        self.shown = self.shown.wrapping_add(bytes.len() as u32);
        Ok(())
    }
}

/// The hook of a consumer whose `BodyHook`s are all empty: shown each entry
/// of both entry codecs' chains, as [`Lender`] is, and no body, its
/// `BodyHook` of every view stating `SHOWS` false and no method. The chains
/// handed it judge each body by its codec alone, so the image holds no read
/// of a body generic over it (docs/adr/0225, D7, fifth amendment).
#[derive(Default)]
pub struct Quiet {
    /// What the hook was shown, folded into one number.
    shown: u32,
}

impl<'f, B: ?Sized> BodyHook<'f, B> for Quiet {
    const SHOWS: bool = false;
}

impl<'f> ChainHook<'f, CodecBodiesEntryOneView> for Quiet {
    fn entry(
        &mut self,
        _site: ChainSite,
        _entry: &CodecBodiesEntryOneView,
        bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        self.shown = self.shown.wrapping_add(bytes.len() as u32);
        Ok(())
    }
}

impl<'f> ChainHook<'f, CodecBodiesEntryTwoView> for Quiet {
    fn entry(
        &mut self,
        _site: ChainSite,
        _entry: &CodecBodiesEntryTwoView,
        bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        self.shown = self.shown.wrapping_add(bytes.len() as u32);
        Ok(())
    }
}

/// The hook of a consumer whose every read is by the document's own set
/// (`ByDocument`, docs/adr/0225, D7, ninth amendment): as [`Quiet`], shown
/// each entry of both entry codecs' chains and no body, a type of its own so
/// that the instances of the walks of the reads handed it are told apart.
#[derive(Default)]
pub struct Documented {
    /// What the hook was shown, folded into one number.
    shown: u32,
}

impl<'f, B: ?Sized> BodyHook<'f, B> for Documented {
    const SHOWS: bool = false;
}

impl<'f> ChainHook<'f, CodecBodiesEntryOneView> for Documented {
    fn entry(
        &mut self,
        _site: ChainSite,
        _entry: &CodecBodiesEntryOneView,
        bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        self.shown = self.shown.wrapping_add(bytes.len() as u32);
        Ok(())
    }
}

impl<'f> ChainHook<'f, CodecBodiesEntryTwoView> for Documented {
    fn entry(
        &mut self,
        _site: ChainSite,
        _entry: &CodecBodiesEntryTwoView,
        bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        self.shown = self.shown.wrapping_add(bytes.len() as u32);
        Ok(())
    }
}

/// What a read of the bodies set answers: what its hook was shown, `shown`,
/// or -1 where the read refused the frame.
fn lent<T, E>(read: Result<T, E>, shown: u32) -> i64 {
    match read {
        Ok(_) => i64::from(shown),
        Err(_) => -1,
    }
}

/// Read the `len` bytes at `bytes` as a `codec_bodies_one_reading` view,
/// through its `decode_with` handed a [`Lender`]: its chain over
/// `codec_bodies_entry_one` reads the body of the identity 0x1 by
/// `codec_bodies_byte`. Answers what [`lent`] answers.
///
/// # Safety
///
/// `bytes` points at `len` readable bytes.
#[no_mangle]
pub unsafe extern "C" fn sce_codec_frame_bodies_one_reading_decode(
    bytes: *const u8,
    len: usize,
) -> i64 {
    let frame: &'static [u8] = core::slice::from_raw_parts(bytes, len);
    let mut lender = Lender::default();
    let mut view = CodecBodiesOneReadingView::new();
    let read =
        CodecBodiesOneReadingView::decode_with(&mut SceCursor::new(frame), &mut view, &mut lender);
    lent(read, lender.shown)
}

/// Read as a `codec_bodies_one_plain` view, as
/// [`sce_codec_frame_bodies_one_reading_decode`] reads its codec: its chain
/// over `codec_bodies_entry_one` reads the body of none of its identities.
///
/// # Safety
///
/// As [`sce_codec_frame_bodies_one_reading_decode`].
#[no_mangle]
pub unsafe extern "C" fn sce_codec_frame_bodies_one_plain_decode(
    bytes: *const u8,
    len: usize,
) -> i64 {
    let frame: &'static [u8] = core::slice::from_raw_parts(bytes, len);
    let mut lender = Lender::default();
    let mut view = CodecBodiesOnePlainView::new();
    let read =
        CodecBodiesOnePlainView::decode_with(&mut SceCursor::new(frame), &mut view, &mut lender);
    lent(read, lender.shown)
}

/// Read as a `codec_bodies_two_reading` view, as
/// [`sce_codec_frame_bodies_one_reading_decode`] reads its codec: its chain
/// over `codec_bodies_entry_two` reads the body of the identity 0x2 by
/// `codec_bodies_word`.
///
/// # Safety
///
/// As [`sce_codec_frame_bodies_one_reading_decode`].
#[no_mangle]
pub unsafe extern "C" fn sce_codec_frame_bodies_two_reading_decode(
    bytes: *const u8,
    len: usize,
) -> i64 {
    let frame: &'static [u8] = core::slice::from_raw_parts(bytes, len);
    let mut lender = Lender::default();
    let mut view = CodecBodiesTwoReadingView::new();
    let read =
        CodecBodiesTwoReadingView::decode_with(&mut SceCursor::new(frame), &mut view, &mut lender);
    lent(read, lender.shown)
}

/// Read as a `codec_bodies_two_plain` view, as
/// [`sce_codec_frame_bodies_one_reading_decode`] reads its codec: its chain
/// over `codec_bodies_entry_two` reads the body of none of its identities.
///
/// # Safety
///
/// As [`sce_codec_frame_bodies_one_reading_decode`].
#[no_mangle]
pub unsafe extern "C" fn sce_codec_frame_bodies_two_plain_decode(
    bytes: *const u8,
    len: usize,
) -> i64 {
    let frame: &'static [u8] = core::slice::from_raw_parts(bytes, len);
    let mut lender = Lender::default();
    let mut view = CodecBodiesTwoPlainView::new();
    let read =
        CodecBodiesTwoPlainView::decode_with(&mut SceCursor::new(frame), &mut view, &mut lender);
    lent(read, lender.shown)
}

/// Read as a `codec_bodies_one_reading` view, as
/// [`sce_codec_frame_bodies_one_reading_decode`] reads it, handed a [`Quiet`]:
/// the body of the identity 0x1 is judged by `codec_bodies_byte` and shown to
/// no hook.
///
/// # Safety
///
/// As [`sce_codec_frame_bodies_one_reading_decode`].
#[no_mangle]
pub unsafe extern "C" fn sce_codec_frame_bodies_one_quiet_decode(
    bytes: *const u8,
    len: usize,
) -> i64 {
    let frame: &'static [u8] = core::slice::from_raw_parts(bytes, len);
    let mut quiet = Quiet::default();
    let mut view = CodecBodiesOneReadingView::new();
    let read =
        CodecBodiesOneReadingView::decode_with(&mut SceCursor::new(frame), &mut view, &mut quiet);
    lent(read, quiet.shown)
}

/// Read as a `codec_bodies_two_reading` view, as
/// [`sce_codec_frame_bodies_two_reading_decode`] reads it, handed a [`Quiet`]:
/// the body of the identity 0x2 is judged by `codec_bodies_word` and shown to
/// no hook.
///
/// # Safety
///
/// As [`sce_codec_frame_bodies_one_reading_decode`].
#[no_mangle]
pub unsafe extern "C" fn sce_codec_frame_bodies_two_quiet_decode(
    bytes: *const u8,
    len: usize,
) -> i64 {
    let frame: &'static [u8] = core::slice::from_raw_parts(bytes, len);
    let mut quiet = Quiet::default();
    let mut view = CodecBodiesTwoReadingView::new();
    let read =
        CodecBodiesTwoReadingView::decode_with(&mut SceCursor::new(frame), &mut view, &mut quiet);
    lent(read, quiet.shown)
}

/// Read as a `codec_bodies_one_reading` view, as
/// [`sce_codec_frame_bodies_one_quiet_decode`] reads it, by the document's own
/// set, an admission the read names as a type (`ByDocument`, docs/adr/0225,
/// D7, ninth amendment), handed a [`Documented`]: its chain is walked by the
/// straight read, and the entry point reaches no walker and no judgement of a
/// set.
///
/// # Safety
///
/// As [`sce_codec_frame_bodies_one_reading_decode`].
#[no_mangle]
pub unsafe extern "C" fn sce_codec_frame_bodies_one_by_document_decode(
    bytes: *const u8,
    len: usize,
) -> i64 {
    let frame: &'static [u8] = core::slice::from_raw_parts(bytes, len);
    let mut documented = Documented::default();
    let mut view = CodecBodiesOneReadingView::new();
    let read = SceCursor::new(frame).read_frame_by(ByDocument, &mut documented, |reader, hook| {
        CodecBodiesOneReadingView::read_into_with(reader, &mut view, hook)
    });
    lent(read, documented.shown)
}

/// Read as a `codec_bodies_two_reading` view, as
/// [`sce_codec_frame_bodies_two_quiet_decode`] reads it, by the document's own
/// set, as [`sce_codec_frame_bodies_one_by_document_decode`] reads its view.
///
/// # Safety
///
/// As [`sce_codec_frame_bodies_one_reading_decode`].
#[no_mangle]
pub unsafe extern "C" fn sce_codec_frame_bodies_two_by_document_decode(
    bytes: *const u8,
    len: usize,
) -> i64 {
    let frame: &'static [u8] = core::slice::from_raw_parts(bytes, len);
    let mut documented = Documented::default();
    let mut view = CodecBodiesTwoReadingView::new();
    let read = SceCursor::new(frame).read_frame_by(ByDocument, &mut documented, |reader, hook| {
        CodecBodiesTwoReadingView::read_into_with(reader, &mut view, hook)
    });
    lent(read, documented.shown)
}

/// The hook of a consumer that observes what its chains admit, as a
/// consumer's admission observer does: shown each entry of both entry codecs
/// of the walks set, it reads the entry's header and the number its body
/// holds and stores them by the entry's identity, and its `BodyHook` of every
/// view states `SHOWS` false and no method (docs/adr/0225, D7, fifth
/// amendment of 2026-12-20). The chains handed it judge each body they read by
/// its codec alone.
#[derive(Default)]
pub struct Observer {
    /// The codec of the chain the last entry was shown at.
    site: &'static str,
    /// The identities seen, one bit each.
    seen: u16,
    /// The identities seen marked mandatory, one bit each.
    mandatory: u16,
    /// The encoding of the last entry of each identity.
    encodings: [u8; 16],
    /// The number the body of the last entry of each identity holds: its
    /// count, or the length of its run; 0 for an empty body.
    numbers: [u64; 16],
    /// The entries shown.
    entries: u32,
    /// The bytes of the entries shown.
    bytes: u32,
}

impl Observer {
    /// Store what an entry of `site` with `header`, whose body holds
    /// `number`, in `bytes` says: the identity (bits 0..4), its mark (bit 4)
    /// and its encoding (bits 5..7), the header the two entry codecs share.
    fn observe(&mut self, site: ChainSite, header: u8, number: u64, bytes: &[u8]) {
        let identity = usize::from(header & 0x0f);
        let bit = 1u16 << identity;
        self.site = site.codec;
        self.seen |= bit;
        if header & 0x10 != 0 {
            self.mandatory |= bit;
        }
        self.encodings[identity] = (header >> 5) & 0x03;
        self.numbers[identity] = number;
        self.entries = self.entries.wrapping_add(1);
        self.bytes = self.bytes.wrapping_add(bytes.len() as u32);
    }
}

impl<'f, B: ?Sized> BodyHook<'f, B> for Observer {
    const SHOWS: bool = false;
}

impl<'f> ChainHook<'f, CodecWalksEntryView<'f>> for Observer {
    fn entry(
        &mut self,
        site: ChainSite,
        entry: &CodecWalksEntryView<'f>,
        bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        let number = match &entry.body {
            CodecWalksEntryViewVariant::CodecWalksCount(count) => count.value,
            CodecWalksEntryViewVariant::CodecWalksRun(run) => run.value_len,
            _ => 0,
        };
        self.observe(site, entry.header, number, bytes);
        Ok(())
    }
}

impl<'f> ChainHook<'f, CodecWalksHandedEntryView<'f>> for Observer {
    fn entry(
        &mut self,
        site: ChainSite,
        entry: &CodecWalksHandedEntryView<'f>,
        bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        let number = match &entry.body {
            CodecWalksHandedEntryViewVariant::CodecWalksCount(count) => count.value,
            _ => 0,
        };
        self.observe(site, entry.header, number, bytes);
        Ok(())
    }
}

/// An entry point `$name` that reads the `len` bytes at `bytes` as the view
/// `$view` of a chain of the walks set, through its `decode_with` handed an
/// [`Observer`], and answers what [`lent`] answers of the entries the observer
/// was shown.
macro_rules! walks_decode {
    ($name:ident, $view:ty, $doc:literal) => {
        #[doc = $doc]
        ///
        /// Handed an [`Observer`], it answers what [`lent`] answers of the
        /// entries the observer was shown.
        ///
        /// # Safety
        ///
        /// `bytes` points at `len` readable bytes.
        #[no_mangle]
        pub unsafe extern "C" fn $name(bytes: *const u8, len: usize) -> i64 {
            let frame: &'static [u8] = core::slice::from_raw_parts(bytes, len);
            let mut observer = Observer::default();
            let mut view = <$view>::new();
            let read = <$view>::decode_with(&mut SceCursor::new(frame), &mut view, &mut observer);
            lent(read, observer.entries)
        }
    };
}

walks_decode!(
    sce_codec_frame_walks_one_a_decode,
    codec_walks_one_a::CodecWalksOneAView,
    "Read as a `codec_walks_one_a` view, its chain over `codec_walks_entry`."
);
walks_decode!(
    sce_codec_frame_walks_one_b_decode,
    codec_walks_one_b::CodecWalksOneBView,
    "Read as a `codec_walks_one_b` view, its chain over `codec_walks_entry`."
);
walks_decode!(
    sce_codec_frame_walks_one_c_decode,
    codec_walks_one_c::CodecWalksOneCView,
    "Read as a `codec_walks_one_c` view, its chain over `codec_walks_entry`."
);
walks_decode!(
    sce_codec_frame_walks_one_d_decode,
    codec_walks_one_d::CodecWalksOneDView,
    "Read as a `codec_walks_one_d` view, its chain over `codec_walks_entry`."
);
walks_decode!(
    sce_codec_frame_walks_one_e_decode,
    codec_walks_one_e::CodecWalksOneEView,
    "Read as a `codec_walks_one_e` view, its chain over `codec_walks_entry`."
);
walks_decode!(
    sce_codec_frame_walks_one_f_decode,
    codec_walks_one_f::CodecWalksOneFView,
    "Read as a `codec_walks_one_f` view, its chain over `codec_walks_entry`."
);
walks_decode!(
    sce_codec_frame_walks_one_g_decode,
    codec_walks_one_g::CodecWalksOneGView,
    "Read as a `codec_walks_one_g` view, its chain over `codec_walks_entry`."
);
walks_decode!(
    sce_codec_frame_walks_one_h_decode,
    codec_walks_one_h::CodecWalksOneHView,
    "Read as a `codec_walks_one_h` view, its chain over `codec_walks_entry`."
);
walks_decode!(
    sce_codec_frame_walks_one_i_decode,
    codec_walks_one_i::CodecWalksOneIView,
    "Read as a `codec_walks_one_i` view, its chain over `codec_walks_entry`."
);
walks_decode!(
    sce_codec_frame_walks_one_j_decode,
    codec_walks_one_j::CodecWalksOneJView,
    "Read as a `codec_walks_one_j` view, its chain over `codec_walks_entry`."
);
walks_decode!(
    sce_codec_frame_walks_one_k_decode,
    codec_walks_one_k::CodecWalksOneKView,
    "Read as a `codec_walks_one_k` view, its chain over `codec_walks_entry`."
);
walks_decode!(
    sce_codec_frame_walks_one_l_decode,
    codec_walks_one_l::CodecWalksOneLView,
    "Read as a `codec_walks_one_l` view, its chain over `codec_walks_entry`."
);
walks_decode!(
    sce_codec_frame_walks_two_a_decode,
    codec_walks_two_a::CodecWalksTwoAView,
    "Read as a `codec_walks_two_a` view, its chain over `codec_walks_handed_entry`."
);
walks_decode!(
    sce_codec_frame_walks_two_b_decode,
    codec_walks_two_b::CodecWalksTwoBView,
    "Read as a `codec_walks_two_b` view, its chain over `codec_walks_handed_entry`."
);
walks_decode!(
    sce_codec_frame_walks_two_c_decode,
    codec_walks_two_c::CodecWalksTwoCView,
    "Read as a `codec_walks_two_c` view, its chain over `codec_walks_handed_entry`."
);
walks_decode!(
    sce_codec_frame_walks_two_d_decode,
    codec_walks_two_d::CodecWalksTwoDView,
    "Read as a `codec_walks_two_d` view, its chain over `codec_walks_handed_entry`."
);

/// The tables of the set of the one chain below, as the module of a set's
/// shared bodies states its own: the scan of a chain that ends on its entry's
/// flag; the admission of the one identity 0x4F, its mandatory mark (bit 4)
/// clear, whose entry holds its body by a length, the encoding 0b11 reserved, its body read by the
/// codec the set numbers for [`STAMP_AT`]; and the one slot its view keeps
/// that entry in.
pub struct SoleChains;

impl ChainTables for SoleChains {
    const SCANS: &'static [ChainScanTable] = &[ChainScanTable::new(
        ChainTable::new(ChainEnd::Flag, None, Span::range(7, 1), &[], 0),
        0,
    )];
    const ADMITS: &'static [ChainAdmit] = &[ChainAdmit::new(
        &[(0x4F, Repeat::Last)],
        Span {
            shift: 0,
            mask: 0x7F,
        },
        Span::range(4, 1),
    )
    .ruled(&ChainRules::new().reserving(Span::range(5, 2), 0x3))
    .reading(STAMP_AT, 1)];
    const PLACES: &'static [u8] =
        &places_of::<1>(&[&Self::ADMITS[0].kept_by_rank::<1>(&[(0x4F, 0)])]);
}

/// Where the table of the bodies of the walks set numbers `codec_walks_stamp`,
/// a body that holds its length and a value of that many bytes: the run of
/// numbers of an admission of one identity whose body that codec reads.
const STAMP_AT: u16 = {
    let numbers = <SetBodies as ChainBodies>::NUMBERS;
    let stamp = codec_number(<SetBodies as ChainBodies>::CODECS, "codec_walks_stamp");
    assert!(stamp != NO_PLACE, "the set's bodies read the stamp");
    let mut at = 0;
    while numbers[at] != stamp {
        at += 1;
    }
    at as u16
};

/// The site of the chain of one identity.
const SOLE_SITE: ChainSite = ChainSite {
    codec: "sole",
    field: "extensions",
};

/// What the chain of one identity admits.
const SOLE_ADMITS: AdmitsReading<SoleChains, SetBodies> =
    AdmitsReading::new(0).placing(0, NO_PLACES);

/// The rule of the chain's site in a build that does not name the chain, which
/// is walked by the instance every such site shares.
const SOLE_SHARED: ChainSiteRule<AdmitsReading<SoleChains, SetBodies>> =
    ChainSiteRule::new(&SOLE_SITE, 0, SOLE_ADMITS);

/// The rule of the chain's site in a build that names the chain for its last
/// entry to be read in place (docs/adr/0225, D7, fifteenth amendment).
const SOLE_LAST: ChainSiteRule<SoleLast<SoleChains, SetBodies, 0, 0>> =
    ChainSiteRule::new(&SOLE_SITE, 0, SoleLast::new().placing(0, NO_PLACES));

/// The rule of a site of the chain that holds the loop of its straight read,
/// which the bytes of the entry read in place are read against.
const SOLE_NAMED: ChainSiteRule<Straight<AdmitsReading<SoleChains, SetBodies>>> =
    ChainSiteRule::new(&SOLE_SITE, 0, Straight::of(SOLE_ADMITS));

/// The hook of the reads of the chain of one identity: shown each entry and no
/// body, a type of its own so that the walks of the reads handed it are told
/// apart.
#[derive(Default)]
pub struct Sole {
    /// What the hook was shown, folded into one number.
    shown: u32,
}

impl<'f, B: ?Sized> BodyHook<'f, B> for Sole {
    const SHOWS: bool = false;
}

impl<'f> ChainHook<'f, CodecWalksEntryView<'f>> for Sole {
    fn entry(
        &mut self,
        _site: ChainSite,
        _entry: &CodecWalksEntryView<'f>,
        bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        self.shown = self.shown.wrapping_add(bytes.len() as u32);
        Ok(())
    }
}

/// A message whose one extension it may leave out, as a view of it holds it.
pub struct SoleView<'a> {
    header: u8,
    id: u64,
    entries: u32,
    kept: Maybe<CodecWalksEntryView<'a>>,
}

/// Read the message from `reader` into `out`, as a generated view's read into
/// place reads one: its header, its number, and where the header says so its
/// chain, by the site rule `rule`, walked through `hook`.
#[inline(always)]
fn sole<'f, A, H>(
    reader: &mut SceReader<'f>,
    out: &mut SoleView<'f>,
    hook: &mut H,
    rule: ChainSiteRule<A>,
) where
    A: Admits,
    A::Bodies: ChainBodiesShown<'f, H>,
    H: ChainHook<'f, CodecWalksEntryView<'f>> + CodecWalksEntryHook<'f>,
{
    let header = reader.take_array::<1>()[0];
    out.header = header;
    out.id = reader.read_vle_u64();
    out.entries = 0;
    out.kept = Maybe::none();
    if header & 0x80 != 0 {
        let mut slots = [&mut out.kept];
        let mut keep = Kept::new([]).keeping(&mut slots);
        out.entries = hook.walk::<CodecWalksEntryWalk, _, 0>(reader, rule, &mut keep);
    }
}

/// Read the message of one extension at `bytes` into `out`, its chain walked by
/// the walker every site shares, and answer what [`lent`] answers of what the
/// hook was shown.
///
/// # Safety
///
/// `bytes` points at `len` readable bytes, which outlive every use of `out`,
/// and `out` at a [`SoleView`] this call may write.
#[no_mangle]
pub unsafe extern "C" fn sce_codec_frame_sole_walked_decode(
    bytes: *const u8,
    len: usize,
    out: *mut c_void,
) -> i64 {
    let frame: &'static [u8] = core::slice::from_raw_parts(bytes, len);
    let out = &mut *out.cast::<SoleView<'static>>();
    let mut hook = Sole::default();
    let read = SceCursor::new(frame).read_frame(|reader| sole(reader, out, &mut hook, SOLE_SHARED));
    lent(read, hook.shown)
}

/// [`sce_codec_frame_sole_walked_decode`] by the document's own set
/// (`ByDocument`), at the site of a chain no build names: it is walked by the
/// straight read out of line.
///
/// # Safety
///
/// As [`sce_codec_frame_sole_walked_decode`].
#[no_mangle]
pub unsafe extern "C" fn sce_codec_frame_sole_by_document_decode(
    bytes: *const u8,
    len: usize,
    out: *mut c_void,
) -> i64 {
    let frame: &'static [u8] = core::slice::from_raw_parts(bytes, len);
    let out = &mut *out.cast::<SoleView<'static>>();
    let mut hook = Sole::default();
    let read = SceCursor::new(frame).read_frame_by(ByDocument, &mut hook, |reader, hook| {
        sole(reader, out, hook, SOLE_SHARED)
    });
    lent(read, hook.shown)
}

/// [`sce_codec_frame_sole_by_document_decode`] at the site of a chain a build
/// names: the one last entry of the chain is read here, and any other frame by
/// the straight read out of line.
///
/// # Safety
///
/// As [`sce_codec_frame_sole_walked_decode`].
#[no_mangle]
pub unsafe extern "C" fn sce_codec_frame_sole_last_decode(
    bytes: *const u8,
    len: usize,
    out: *mut c_void,
) -> i64 {
    let frame: &'static [u8] = core::slice::from_raw_parts(bytes, len);
    let out = &mut *out.cast::<SoleView<'static>>();
    let mut hook = Sole::default();
    let read = SceCursor::new(frame).read_frame_by(ByDocument, &mut hook, |reader, hook| {
        sole(reader, out, hook, SOLE_LAST)
    });
    lent(read, hook.shown)
}

/// [`sce_codec_frame_sole_by_document_decode`] at a site that holds the loop of
/// its straight read.
///
/// # Safety
///
/// As [`sce_codec_frame_sole_walked_decode`].
#[no_mangle]
pub unsafe extern "C" fn sce_codec_frame_sole_straight_decode(
    bytes: *const u8,
    len: usize,
    out: *mut c_void,
) -> i64 {
    let frame: &'static [u8] = core::slice::from_raw_parts(bytes, len);
    let out = &mut *out.cast::<SoleView<'static>>();
    let mut hook = Sole::default();
    let read = SceCursor::new(frame).read_frame_by(ByDocument, &mut hook, |reader, hook| {
        sole(reader, out, hook, SOLE_NAMED)
    });
    lent(read, hook.shown)
}

/// The hook of the reads of the message: what [`Observer`] stores of each entry,
/// over the entry codec of the message's own set, a type of its own so that the
/// functions of the reads handed it are told apart.
#[derive(Default)]
pub struct MessageObserver(Observer);

impl<'f, B: ?Sized> BodyHook<'f, B> for MessageObserver {
    const SHOWS: bool = false;
}

impl<'f> ChainHook<'f, message::codec_walks_entry::CodecWalksEntryView<'f>> for MessageObserver {
    fn entry(
        &mut self,
        site: ChainSite,
        entry: &message::codec_walks_entry::CodecWalksEntryView<'f>,
        bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        use message::codec_walks_entry::CodecWalksEntryViewVariant as Body;
        let number = match &entry.body {
            Body::CodecWalksCount(count) => count.value,
            Body::CodecWalksRun(run) => run.value_len,
            _ => 0,
        };
        self.0.observe(site, entry.header, number, bytes);
        Ok(())
    }
}

/// Read the message at `bytes` into `out`, each chain walked by the walker its
/// sites share, and answer what [`lent`] answers of the entries the observer
/// was shown.
///
/// # Safety
///
/// `bytes` points at `len` readable bytes, which outlive every use of `out`,
/// and `out` at a [`CodecWalksMessageView`] this call may write.
#[no_mangle]
pub unsafe extern "C" fn sce_codec_frame_message_walked_decode(
    bytes: *const u8,
    len: usize,
    out: *mut c_void,
) -> i64 {
    let frame: &'static [u8] = core::slice::from_raw_parts(bytes, len);
    let out = &mut *out.cast::<CodecWalksMessageView<'static>>();
    let mut observer = MessageObserver::default();
    let read = CodecWalksMessageView::decode_with(&mut SceCursor::new(frame), out, &mut observer);
    lent(read, observer.0.entries)
}

/// [`sce_codec_frame_message_walked_decode`] by the document's own set
/// (`ByDocument`): the last entry of the chain the build names is read where
/// the chain is, and every other chain by the straight read out of line.
///
/// # Safety
///
/// As [`sce_codec_frame_message_walked_decode`].
#[no_mangle]
pub unsafe extern "C" fn sce_codec_frame_message_by_document_decode(
    bytes: *const u8,
    len: usize,
    out: *mut c_void,
) -> i64 {
    let frame: &'static [u8] = core::slice::from_raw_parts(bytes, len);
    let out = &mut *out.cast::<CodecWalksMessageView<'static>>();
    let mut observer = MessageObserver::default();
    let read = SceCursor::new(frame).read_frame_by(ByDocument, &mut observer, |reader, hook| {
        CodecWalksMessageView::read_into_with(reader, out, hook)
    });
    lent(read, observer.0.entries)
}

/// The control of the projections' reading: an index into a slice whose
/// length the caller gives, which nothing in the call bounds, so the bounds
/// check stays and calls its panic. The script trusts the reading of the
/// projections only where it finds that call here.
///
/// # Safety
///
/// `bytes` points at `len` readable bytes.
#[no_mangle]
pub unsafe extern "C" fn sce_codec_frame_control_index(
    bytes: *const u8,
    len: usize,
    at: usize,
) -> u8 {
    core::slice::from_raw_parts(bytes, len)[at]
}

/// The control of the algorithm's reading: a proven read of a slice whose
/// length the caller gives at an index nothing in the call bounds, so its
/// bounds test stays and calls the runtime's stop. The script trusts a reading
/// of the algorithm that finds no stop only where it finds that call here
/// (docs/adr/0219, D7).
///
/// # Safety
///
/// `bytes` points at `len` readable bytes.
#[no_mangle]
pub unsafe extern "C" fn sce_codec_frame_control_proven_read(
    bytes: *const u8,
    len: usize,
    at: u32,
) -> u8 {
    sce_forge_runtime::algorithm::proven::at(core::slice::from_raw_parts(bytes, len), at as i128)
}
