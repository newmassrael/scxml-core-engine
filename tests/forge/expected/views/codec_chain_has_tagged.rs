#![doc = "SCE-MAP: codec_chain_has_tagged:11 :: _forge_body"]
// SCE-MAP: codec_chain_has_tagged:11 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

use sce_forge_runtime::codec::{CodecError, SceCursor, SceReader, SceSink};
// RFC §synth-5-B: `VecSink` and the heap-backed `encode_to_vec` facade
// exist where the runtime is built with its `alloc` feature (see
// `backends/rust/forge-runtime/src/codec.rs`). MCU / `no_std` consumers see
// only the sink-based primary `encode` + `SliceSink` paths. The runtime's
// `with_alloc!` reads that choice where the runtime is built, so this unit
// names no feature of the crate that includes it (docs/adr/0053, amendment
// of 2026-12-07).
sce_forge_runtime::with_alloc! {
    use sce_forge_runtime::__private::Vec;
    use sce_forge_runtime::codec::VecSink;
}

use super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntry;

use sce_forge_runtime::codec::{Bounded, ListView};

// pub API: codecs are intended for cross-crate consumption (SCE_FORGE.md
// §6 codec). The kind-agnostic conformance harness only references a
// subset of fixtures, so unused-but-pub fields/methods would otherwise
// trigger dead_code on every codec build.
/// The field `entries` of `CodecChainHasTagged`, which a storage profile
/// answers for by this type.
#[allow(dead_code)]
pub struct CodecChainHasTaggedEntriesField;

impl ::sce_forge_runtime::codec::HoldsList<CodecChainHasTaggedEntriesField> for ::sce_forge_runtime::codec::Inline {
    type List<T> = ::sce_forge_runtime::codec::BoundedList<T, 3, ::sce_forge_runtime::portable::Inline> where T: Default + ::core::fmt::Debug + Clone + PartialEq;
}


/// What `CodecChainHasTaggedIn` and the codecs it holds ask of a storage profile.
#[allow(dead_code)]
pub trait CodecChainHasTaggedStorage: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecChainHasTaggedEntriesField> {}

impl<S: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecChainHasTaggedEntriesField>> CodecChainHasTaggedStorage for S {}

/// What `CodecChainHasTaggedIn<Lent<'a, D>>` asks of the profile `D`: how it holds
/// the lists of `CodecChainHasTagged` and of the codecs it holds, since the lent
/// form borrows every byte string and text from the frame (docs/adr/0077 §7).
#[allow(dead_code)]
pub trait CodecChainHasTaggedLentStorage: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecChainHasTaggedEntriesField> {}

impl<D: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecChainHasTaggedEntriesField>> CodecChainHasTaggedLentStorage for D {}

/// What a decode of a frame of the lifetime `'f` asks of a storage profile
/// beside CodecChainHasTaggedStorage: how it stores each field of that frame.
/// Where the build reads the value by its table, the profile also states
/// itself (CodecChainHasTaggedStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecChainHasTaggedFrom<'f>: CodecChainHasTaggedStorage {
    /// Read a `CodecChainHasTaggedIn` through `cursor` in the form the build
    /// gives it: by its table, or by its printed body.
    #[doc(hidden)]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecChainHasTaggedIn<Self>
    where
        Self: Sized;

    /// [`Self::read_by_form`] into `out`, which the read writes over.
    #[doc(hidden)]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecChainHasTaggedIn<Self>)
    where
        Self: Sized;
}

impl<'f, S: CodecChainHasTaggedStorage> CodecChainHasTaggedFrom<'f> for S {
    #[inline]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecChainHasTaggedIn<S> {
        CodecChainHasTaggedIn::<S>::read(cursor)
    }

    #[inline]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecChainHasTaggedIn<S>) {
        CodecChainHasTaggedIn::<S>::read_into(cursor, out);
    }
}

/// What a table of `CodecChainHasTaggedIn`, or of a codec it holds, asks of a
/// storage profile beside CodecChainHasTaggedStorage: that the profile and the
/// container of each field state their layouts (docs/adr/0180, D2). The impls
/// that read and write a value by its table ask it, and no public signature
/// does; the profile holds every codec its build keeps printed without it.
#[allow(dead_code)]
pub trait CodecChainHasTaggedStated: CodecChainHasTaggedStorage + ::sce_forge_runtime::table::StatedProfile + ::sce_forge_runtime::table::StatesList<CodecChainHasTaggedEntriesField> {}

impl<S: CodecChainHasTaggedStorage + ::sce_forge_runtime::table::StatedProfile + ::sce_forge_runtime::table::StatesList<CodecChainHasTaggedEntriesField>> CodecChainHasTaggedStated for S {}

/// What an encode of `CodecChainHasTaggedIn` asks of a storage profile beside
/// CodecChainHasTaggedStorage: that each codec it holds is written at the profile
/// too, and where the build writes the value by its table, that the profile
/// states itself (CodecChainHasTaggedStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecChainHasTaggedWrite: CodecChainHasTaggedStorage {
    /// Write `value` into `w` in the form the build gives it: by its table,
    /// or by its printed body, with the flags a parent sets where the codec
    /// has any (docs/adr/0180, D5).
    #[doc(hidden)]
    fn write_by_form<K: SceSink>(value: &CodecChainHasTaggedIn<Self>, w: &mut K) -> Result<(), K::Error>
    where
        Self: Sized;
}

impl<S: CodecChainHasTaggedStorage> CodecChainHasTaggedWrite for S {
    #[inline]
    fn write_by_form<K: SceSink>(value: &CodecChainHasTaggedIn<S>, w: &mut K) -> Result<(), K::Error> {
        CodecChainHasTaggedWire::write_printed(value, w)
    }
}
/// The group `CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide` as `CodecChainHasTaggedOwned` holds it, in the storage
/// profile `S`.
#[allow(dead_code)]
pub type CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWideOwned<S> = CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide<<S as ::sce_forge_runtime::codec::HoldsList<CodecChainHasTaggedEntriesField>>::List<CodecChainHasTaggedEntry>>;

// `CodecChainHasTaggedIn<S>` is the one value this codec has, at the storage
// profile `S` (docs/adr/0077 §7). `CodecChainHasTagged<'a>` is it on `Lent`, which
// borrows bytes and text from the frame, and `CodecChainHasTaggedOwned<S>` names it
// at a profile that holds them.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
pub struct CodecChainHasTaggedIn<S: CodecChainHasTaggedStorage> {
    pub header: u8,
    pub entries_has_0x7_has_0x9_header_wide: CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWideOwned<S>,
}

/// The eager form: bytes and text borrowed from the frame, lists held inline.
#[allow(dead_code)]
pub type CodecChainHasTagged<'a> = CodecChainHasTaggedIn<::sce_forge_runtime::codec::Lent<'a>>;

/// The value at a profile that holds its bytes and text.
#[allow(dead_code)]
pub type CodecChainHasTaggedOwned<S = ::sce_forge_runtime::codec::DefaultStorage> = CodecChainHasTaggedIn<S>;

impl<S: CodecChainHasTaggedStorage> Default for CodecChainHasTaggedIn<S> {
    fn default() -> Self {
        Self {
            header: Default::default(),
            entries_has_0x7_has_0x9_header_wide: Default::default(),
        }
    }
}

// `CodecChainHasTagged` is not a table of its value's layout (docs/adr/0180, D1):
// a gate decides a group of its fields, which no table states, so every build reads and writes it by its printed body.

/// How the chain `entries` is read (docs/adr/0136): where it ends, and
/// how each entry is read, what it carries to the next and the kinds the
/// gates ask of it, each a part of this type, so the runtime's read of the
/// chain calls each by name.
#[allow(dead_code)]
pub struct CodecChainHasTaggedEntriesChain;

impl ::sce_forge_runtime::codec::ChainEnds for CodecChainHasTaggedEntriesChain {
    const END: ::sce_forge_runtime::codec::ChainEnd = ::sce_forge_runtime::codec::ChainEnd::Flag;
    const DEPTH: Option<u32> = Some(3);
}

impl<'f> ::sce_forge_runtime::codec::ChainRule<'f, CodecChainHasTaggedEntry, 0> for CodecChainHasTaggedEntriesChain {
    type Kinds = Self;

    #[inline]
    fn read(_r: &mut SceReader<'f>, _a: &[u8; 0]) -> CodecChainHasTaggedEntry {
        CodecChainHasTaggedEntry::read(_r)
    }

    fn follows(_e: &CodecChainHasTaggedEntry) -> bool {
        _e.more()
    }
}

impl ::sce_forge_runtime::codec::EntryKinds<CodecChainHasTaggedEntry> for CodecChainHasTaggedEntriesChain {
    const COUNT: usize = 2;

    fn is(_e: &CodecChainHasTaggedEntry, kind: usize) -> bool {
        match kind {
            0 => u64::from(_e.entry_type) == 7u64,
            1 => u64::from(_e.entry_type) == 9u64,
            _ => false,
        }
    }
}

#[allow(dead_code)]
impl<S: CodecChainHasTaggedStorage> CodecChainHasTaggedIn<S> {
    /// Construct an instance with every field at its own type's
    /// [`Default`]. Generated procedure_l2 code stores codec instances
    /// as owned members and needs an infallible constructor to
    /// initialize them before any `encode()` or `decode()` call. An
    /// enum-typed field starts at the first variant its document
    /// declares, not at the carrier's zero: a closed set does not hold
    /// a value it never declared.
    pub fn new() -> Self {
        Self::default()
    }

    /// Decode the next frame from `cursor`. On success the cursor advances
    /// past the consumed bytes; on a refusal it does not move, so a caller that
    /// receives `NeedMoreBytes` reads the frame again from the same place once
    /// more bytes have arrived (RFC §synth-5-B, docs/adr/0128).
    pub fn decode<'f>(cursor: &mut SceCursor<'f>) -> Result<Self, CodecError> where S: CodecChainHasTaggedFrom<'f> {
        let mut _out = Self::default();
        Self::decode_into(cursor, &mut _out)?;
        Ok(_out)
    }

    /// Decode the next frame from `cursor` into `_out`: the bytes, the bounds
    /// and the errors of [`Self::decode`], with each bounded list and embedded
    /// body built in the field where it will live.
    ///
    /// `decode` returns its value, and an inline list moves by copying its
    /// whole declared capacity, so every hop a decoded list takes on the way
    /// up (the struct literal, `Ok(..)`, a variant wrapper, the caller's own
    /// binding) copies the declared maximum however few entries the wire held.
    /// A caller on a path where that shows decodes into a destination it owns.
    ///
    /// A field past what the profile holds is read on and not held, and the
    /// frame is refused with `CapacityExceeded` only once it is read whole and
    /// every refusal of its own has had its turn (docs/adr/0077 §7), so this
    /// node and one that holds more refuse a malformed frame alike. On `Err`,
    /// `_out` holds the fields decoded so far and is not to be read; each of
    /// them holds what its type says.
    pub fn decode_into<'f>(cursor: &mut SceCursor<'f>, _out: &mut Self) -> Result<(), CodecError> where S: CodecChainHasTaggedFrom<'f> {
        cursor.read_frame(|cursor| Self::read_into(cursor, _out))
    }

    /// Read the frame through `cursor`, the frame's reader, into `_out`: every
    /// read total, each refusal recorded in the reader and the first of them
    /// the frame's verdict, which the reader says once the frame is read
    /// (docs/adr/0128). A codec that embeds or dispatches to this one reads it
    /// through its own reader, so one frame has one verdict, and through this
    /// one function, out of line where the set reads it from two sites or more
    /// so that no site holds a copy (docs/adr/0136, docs/adr/0137).
    pub fn read_into<'f>(cursor: &mut SceReader<'f>, _out: &mut Self) where S: CodecChainHasTaggedFrom<'f> {
        // Streaming decode (SSOT selection: `needs_streaming`).
        // The positional `raw[byte_off]` path is valid only when every
        // field's absolute offset is fixed at codegen time; this branch
        // handles every codec where it is not — present-if-gated fields
        // (runtime presence), VLE / repeat / TLV-chain / embed fields
        // (runtime width), string fields (UTF-8 decode), and a fixed field
        // after a variable-length payload (offset depends on the payload
        // length). Each field reads its own bytes from the reader and
        // consumes exactly what it read. Per-field `is_repeat` /
        // `is_tlv_chain` / `is_embed` route to their dedicated helpers;
        // every other field flows through `present_if_decode_stmt`, whose
        // non-gated arm covers plain fixed / tail / length-ref / VLE reads.
        let header = {
            let raw = cursor.take_array::<1>();
            raw[0]
        };
        // The arm is installed before its chain is read, and the chain read
        // where the arm holds it; a chain of other kinds is read again into
        // the arm they name. Past what the profile holds the chain keeps an
        // entry of each kind it read while it has room for one of each, and
        // the decode reads on (docs/adr/0077 §7).
        let _entries_at = cursor.mark();
        let mut _has_entries_7 = false;
        let mut _has_entries_9 = false;
        let mut _entries_first = true;
        loop {
            let mut _found_entries = [false; 2];
            let mut _entries_fill = |_vec: &mut <S as ::sce_forge_runtime::codec::HoldsList<CodecChainHasTaggedEntriesField>>::List<CodecChainHasTaggedEntry>| -> Result<(), CodecError> {
            ::sce_forge_runtime::codec::read_chain_into::<CodecChainHasTaggedEntriesChain, _, 0>(cursor, _vec, [], &mut _found_entries)
        };
            let (_entries_settled, _entries_full) = match (_has_entries_7, _has_entries_9, (header & 0x01u8) != 0) { (true, true, true) => { let _read = ::sce_forge_runtime::codec::decode_chain_in(&mut _out.entries_has_0x7_has_0x9_header_wide, |_c| CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9Wide { entries: _c, priority: Default::default() }, |_g| match _g { CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9Wide { entries: _c, .. } => Some(_c), _ => None }, &mut _entries_fill); cursor.settle(_read) }, (true, true, false) => { let _read = ::sce_forge_runtime::codec::decode_chain_in(&mut _out.entries_has_0x7_has_0x9_header_wide, |_c| CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9 { entries: _c, priority: Default::default() }, |_g| match _g { CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9 { entries: _c, .. } => Some(_c), _ => None }, &mut _entries_fill); cursor.settle(_read) }, (true, false, true) => { let _read = ::sce_forge_runtime::codec::decode_chain_in(&mut _out.entries_has_0x7_has_0x9_header_wide, |_c| CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Wide { entries: _c, priority: Default::default(), checksum: Default::default() }, |_g| match _g { CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Wide { entries: _c, .. } => Some(_c), _ => None }, &mut _entries_fill); cursor.settle(_read) }, (false, true, true) => { let _read = ::sce_forge_runtime::codec::decode_chain_in(&mut _out.entries_has_0x7_has_0x9_header_wide, |_c| CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9Wide { entries: _c, priority: Default::default() }, |_g| match _g { CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9Wide { entries: _c, .. } => Some(_c), _ => None }, &mut _entries_fill); cursor.settle(_read) }, (true, false, false) => { let _read = ::sce_forge_runtime::codec::decode_chain_in(&mut _out.entries_has_0x7_has_0x9_header_wide, |_c| CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7 { entries: _c, priority: Default::default(), checksum: Default::default() }, |_g| match _g { CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7 { entries: _c, .. } => Some(_c), _ => None }, &mut _entries_fill); cursor.settle(_read) }, (false, true, false) => { let _read = ::sce_forge_runtime::codec::decode_chain_in(&mut _out.entries_has_0x7_has_0x9_header_wide, |_c| CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9 { entries: _c }, |_g| match _g { CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9 { entries: _c, .. } => Some(_c), _ => None }, &mut _entries_fill); cursor.settle(_read) }, (false, false, true) => { let _read = ::sce_forge_runtime::codec::decode_chain_in(&mut _out.entries_has_0x7_has_0x9_header_wide, |_c| CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Wide { entries: _c, priority: Default::default(), checksum: Default::default() }, |_g| match _g { CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Wide { entries: _c, .. } => Some(_c), _ => None }, &mut _entries_fill); cursor.settle(_read) }, (false, false, false) => { let _read = ::sce_forge_runtime::codec::decode_chain_in(&mut _out.entries_has_0x7_has_0x9_header_wide, |_c| CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Neither { entries: _c, checksum: Default::default() }, |_g| match _g { CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Neither { entries: _c, .. } => Some(_c), _ => None }, &mut _entries_fill); cursor.settle(_read) }, };
            _has_entries_7 = _found_entries[0];
            _has_entries_9 = _found_entries[1];
            if _entries_settled || cursor.failed() {
                if _entries_full {
                    cursor.note_capacity();
                }
                break;
            }
            if !_entries_first {
                // Read again into the arm its kinds name, the chain holds them
                // all unless it had no room for one of each: the value cannot
                // hold the arm the frame names, and is left at its default
                // while the decode reads on to the frame's end, so a frame
                // malformed past the chain is refused for that.
                if _entries_full {
                    cursor.note_capacity();
                    break;
                }
                cursor.fail(CodecError::PresentIfMismatch);
                break;
            }
            _entries_first = false;
            cursor.rewind(_entries_at);
        }
        let priority = if _has_entries_7 || (header & 0x01u8) != 0 {
            let raw = cursor.take_array::<1>();
            Some(raw[0])
        } else {
            None
        };
        let checksum = if !_has_entries_9 {
            let raw = cursor.take_array::<2>();
            Some(((raw[0] as u16) << 8) | raw[1] as u16)
        } else {
            None
        };
        _out.header = header;
        match &mut _out.entries_has_0x7_has_0x9_header_wide {
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9Wide { priority: _p_priority, .. } => {
            *_p_priority = priority.unwrap_or_default();
            }
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9 { priority: _p_priority, .. } => {
            *_p_priority = priority.unwrap_or_default();
            }
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Wide { priority: _p_priority, checksum: _p_checksum, .. } => {
            *_p_priority = priority.unwrap_or_default(); *_p_checksum = checksum.unwrap_or_default();
            }
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9Wide { priority: _p_priority, .. } => {
            *_p_priority = priority.unwrap_or_default();
            }
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7 { priority: _p_priority, checksum: _p_checksum, .. } => {
            *_p_priority = priority.unwrap_or_default(); *_p_checksum = checksum.unwrap_or_default();
            }
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Wide { priority: _p_priority, checksum: _p_checksum, .. } => {
            *_p_priority = priority.unwrap_or_default(); *_p_checksum = checksum.unwrap_or_default();
            }
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Neither { checksum: _p_checksum, .. } => {
            *_p_checksum = checksum.unwrap_or_default();
            }
            _ => {}
        }

    }

    /// [`Self::read_into`] of a value of its own: a list's entry, which the
    /// list then holds.
    pub fn read<'f>(cursor: &mut SceReader<'f>) -> Self where S: CodecChainHasTaggedFrom<'f> {
        let mut _out = Self::default();
        Self::read_into(cursor, &mut _out);
        _out
    }

    // RFC §synth-5-B flags primitive: per-bit-range accessors over
    // the carrier field. Single-bit (width=1) reads as bool; multi-bit
    // (width>=2) reads as the smallest unsigned integer that fits the
    // range. Setters mask + shift on the way in so out-of-range
    // callers can't corrupt sibling bits. Wire layout is unchanged —
    // the carrier still occupies its declared bytes.
    pub fn wide(&self) -> bool {
        (self.header & 0x01) != 0
    }

    pub fn set_wide(&mut self, v: bool) {
        if v {
            self.header |= 0x01;
        } else {
            self.header &= !0x01;
        }
    }

    /// The largest frame of this codec: no value encodes to more bytes.
    /// What `encode_to_vec` reserves, and the size of a caller-owned
    /// `SliceSink` that holds every frame.
    pub const MAX_ENCODED_BYTES: usize = 13;

    /// Encode `self` into the caller-owned sink. Every value has a frame
    /// (docs/adr/0065), so the only error is the sink's own:
    /// `CodecError::BufferOverflow` from a bounded sink when the destination
    /// has insufficient remaining capacity, and none from a sink that cannot
    /// refuse (`VecSink`, `CountSink`).
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> where S: CodecChainHasTaggedWrite {
        CodecChainHasTaggedWire::encode_form(self, w)
    }

    sce_forge_runtime::with_alloc! {
        /// Heap-backed convenience facade. Pre-reserves
        /// `MAX_ENCODED_BYTES` so the worst-case write path performs at
        /// most one allocation, then delegates to `encode` over a
        /// `VecSink`, and returns the freshly-encoded bytes: the encode refuses
        /// no value and the vector cannot run out of room. Callers targeting
        /// zero-alloc hot paths should call `encode` directly against a
        /// caller-owned sink.
        ///
        /// Present exactly where `sce-forge-runtime` is built with its `alloc`
        /// feature, as `VecSink` is: the runtime's `with_alloc!` reads that
        /// choice, so the crate that includes this unit declares nothing for it
        /// (docs/adr/0053, amendment of 2026-12-07). `no_std` builds without
        /// `alloc` see only the sink-based primary `encode`.
        pub fn encode_to_vec(&self) -> Vec<u8> where S: CodecChainHasTaggedWrite {
            let mut _sce_v: Vec<u8> = Vec::with_capacity(Self::MAX_ENCODED_BYTES);
            let Ok(()) = self.encode(&mut VecSink::new(&mut _sce_v));
            _sce_v
        }
    }
}

/// The fields `entries.has(0x7)`, `entries.has(0x9)`, `header.wide` decide (docs/adr/0065 §6 R4b, R4c): a value holds the
/// ones of one arm, and `CodecChainHasTagged` derives the gates from which.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide<Entries> {
    /// While `entries.has(0x7)` holds and `entries.has(0x9)` holds and `header.wide` holds.
    Has0x7Has0x9Wide {
        /// The `entries` field.
        entries: ::sce_forge_runtime::codec::Chain<Entries, (CodecChainHasTaggedEntriesHas0x7Key, CodecChainHasTaggedEntriesHas0x9Key), (), 3, 1>,
        /// The `priority` field.
        priority: u8,
    },
    /// While `entries.has(0x7)` holds and `entries.has(0x9)` holds and `header.wide` does not hold.
    Has0x7Has0x9 {
        /// The `entries` field.
        entries: ::sce_forge_runtime::codec::Chain<Entries, (CodecChainHasTaggedEntriesHas0x7Key, CodecChainHasTaggedEntriesHas0x9Key), (), 3, 1>,
        /// The `priority` field.
        priority: u8,
    },
    /// While `entries.has(0x7)` holds and `entries.has(0x9)` does not hold and `header.wide` holds.
    Has0x7Wide {
        /// The `entries` field.
        entries: ::sce_forge_runtime::codec::Chain<Entries, (CodecChainHasTaggedEntriesHas0x7Key,), (CodecChainHasTaggedEntriesHas0x9Key,), 3, 1>,
        /// The `priority` field.
        priority: u8,
        /// The `checksum` field.
        checksum: u16,
    },
    /// While `entries.has(0x7)` does not hold and `entries.has(0x9)` holds and `header.wide` holds.
    Has0x9Wide {
        /// The `entries` field.
        entries: ::sce_forge_runtime::codec::Chain<Entries, (CodecChainHasTaggedEntriesHas0x9Key,), (CodecChainHasTaggedEntriesHas0x7Key,), 3, 1>,
        /// The `priority` field.
        priority: u8,
    },
    /// While `entries.has(0x7)` holds and `entries.has(0x9)` does not hold and `header.wide` does not hold.
    Has0x7 {
        /// The `entries` field.
        entries: ::sce_forge_runtime::codec::Chain<Entries, (CodecChainHasTaggedEntriesHas0x7Key,), (CodecChainHasTaggedEntriesHas0x9Key,), 3, 1>,
        /// The `priority` field.
        priority: u8,
        /// The `checksum` field.
        checksum: u16,
    },
    /// While `entries.has(0x7)` does not hold and `entries.has(0x9)` holds and `header.wide` does not hold.
    Has0x9 {
        /// The `entries` field.
        entries: ::sce_forge_runtime::codec::Chain<Entries, (CodecChainHasTaggedEntriesHas0x9Key,), (CodecChainHasTaggedEntriesHas0x7Key,), 3, 1>,
    },
    /// While `entries.has(0x7)` does not hold and `entries.has(0x9)` does not hold and `header.wide` holds.
    Wide {
        /// The `entries` field.
        entries: ::sce_forge_runtime::codec::Chain<Entries, (), (CodecChainHasTaggedEntriesHas0x7Key, CodecChainHasTaggedEntriesHas0x9Key), 3, 1>,
        /// The `priority` field.
        priority: u8,
        /// The `checksum` field.
        checksum: u16,
    },
    /// While `entries.has(0x7)` does not hold and `entries.has(0x9)` does not hold and `header.wide` does not hold.
    Neither {
        /// The `entries` field.
        entries: ::sce_forge_runtime::codec::Chain<Entries, (), (CodecChainHasTaggedEntriesHas0x7Key, CodecChainHasTaggedEntriesHas0x9Key), 3, 1>,
        /// The `checksum` field.
        checksum: u16,
    },
}

impl<Entries> Default for CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide<Entries>
where
    ::sce_forge_runtime::codec::Bounded<Entries, 3, 1>: Default,
    Entries: ::sce_forge_runtime::codec::Entries + ::sce_forge_runtime::codec::OfKind<CodecChainHasTaggedEntriesHas0x7Key> + ::sce_forge_runtime::codec::OfKind<CodecChainHasTaggedEntriesHas0x9Key>,
{
    /// The chain's default, in the arm its entries' kinds select with every
    /// other gate clear, each field at its type's default.
    fn default() -> Self {
        let _list = <::sce_forge_runtime::codec::Bounded<Entries, 3, 1> as Default>::default().into_inner();
        match (<Entries as ::sce_forge_runtime::codec::OfKind<CodecChainHasTaggedEntriesHas0x7Key>>::first_of_kind(&_list).is_some(), <Entries as ::sce_forge_runtime::codec::OfKind<CodecChainHasTaggedEntriesHas0x9Key>>::first_of_kind(&_list).is_some(),) {
            (true, true,) => Self::Has0x7Has0x9 { entries: ::sce_forge_runtime::codec::Chain::new(_list).expect("the default entries are of the kinds found"), priority: Default::default() },
            (true, false,) => Self::Has0x7 { entries: ::sce_forge_runtime::codec::Chain::new(_list).expect("the default entries are of the kinds found"), priority: Default::default(), checksum: Default::default() },
            (false, true,) => Self::Has0x9 { entries: ::sce_forge_runtime::codec::Chain::new(_list).expect("the default entries are of the kinds found") },
            (false, false,) => Self::Neither { entries: ::sce_forge_runtime::codec::Chain::new(_list).expect("the default entries are of the kinds found"), checksum: Default::default() },
        }
    }
}

/// The kind of entry `entries.has(0x7)` names: an entry whose identifier is
/// 0x7, which a value holds where it stands (docs/adr/0065 §6 R6b).
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecChainHasTaggedEntriesHas0x7Key;

impl<E: super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntryForm> ::sce_forge_runtime::codec::Key<E> for CodecChainHasTaggedEntriesHas0x7Key {
    fn matches(entry: &E) -> bool {
        u64::from(super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntryForm::entry_type(entry)) == 7u64
    }
}

impl ::sce_forge_runtime::codec::NotedKey for CodecChainHasTaggedEntriesHas0x7Key {
    const AT: usize = 0;
}

/// The kind of entry `entries.has(0x9)` names: an entry whose identifier is
/// 0x9, which a value holds where it stands (docs/adr/0065 §6 R6b).
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecChainHasTaggedEntriesHas0x9Key;

impl<E: super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntryForm> ::sce_forge_runtime::codec::Key<E> for CodecChainHasTaggedEntriesHas0x9Key {
    fn matches(entry: &E) -> bool {
        u64::from(super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntryForm::entry_type(entry)) == 9u64
    }
}

impl ::sce_forge_runtime::codec::NotedKey for CodecChainHasTaggedEntriesHas0x9Key {
    const AT: usize = 1;
}

// ── Form (docs/adr/0180, D5) ─────────────────────────────────────────
/// The forms of `CodecChainHasTagged` its printed body writes, each read through these
/// accessors and written by the form the build gives the codec. A length,
/// a count or the flag a gated field is announced by is not among them;
/// the encode computes those from what is.
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecChainHasTaggedSource`], by filling the
/// parts ([`CodecChainHasTaggedParts::of`]).
#[doc(hidden)]
pub trait CodecChainHasTaggedForm: ::sce_forge_runtime::__private::Form {
    /// The `header` field.
    fn header(&self) -> u8;
    /// The fields `entries.has(0x7) || entries.has(0x9) || header.wide` decides, held together (docs/adr/0065 §6 R4).
    fn entries_has_0x7_has_0x9_header_wide(&self) -> CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntryForm> + Clone, 3>>;

    /// Write the value into `w` by the form the build gives the codec: its
    /// printed body, or its table. A parent writes a value it holds
    /// through this, whatever form the value is in.
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error>;
}

impl<T: CodecChainHasTaggedForm + ?Sized> CodecChainHasTaggedForm for &T {
    fn header(&self) -> u8 {
        (**self).header()
    }
    fn entries_has_0x7_has_0x9_header_wide(&self) -> CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntryForm> + Clone, 3>> {
        (**self).entries_has_0x7_has_0x9_header_wide()
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        (**self).write_form(w)
    }
}

// ── Source (ADR 0058) ────────────────────────────────────────────────
/// What a value of `CodecChainHasTagged` says: its presented fields, each in the type
/// its parts hold it in.
/// A consumer's type implements it, and its value reaches the encode through
/// the parts it fills ([`CodecChainHasTaggedParts::of`]), the one way in. A length, a count or
/// the flag a gated field is announced by is not among them; the encode
/// computes those from what is.
pub trait CodecChainHasTaggedSource {
    /// The `header` field.
    fn header(&self) -> u8;
    /// The fields `entries.has(0x7) || entries.has(0x9) || header.wide` decides, held together (docs/adr/0065 §6 R4).
    fn entries_has_0x7_has_0x9_header_wide(&self) -> CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWideParts<'_>;
}

/// The group `CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide` as `CodecChainHasTaggedParts` holds it.
#[allow(dead_code)]
pub type CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWideParts<'a> = CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide<&'a [super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntryParts]>;

/// A value of `CodecChainHasTagged` held in the types a caller already has, which the
/// encode alone reads (docs/adr/0180, D5): each list a slice of its
/// entries' parts within its bound, each body its own parts in place and
/// each byte string a run of slices. A consumer's value is read into it
/// by [`Self::of`], the one way it reaches the encode.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecChainHasTaggedParts<'a> {
    /// The `header` field.
    pub header: u8,
    /// The fields `entries.has(0x7) || entries.has(0x9) || header.wide` decides, held together (docs/adr/0065 §6 R4).
    pub entries_has_0x7_has_0x9_header_wide: CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWideParts<'a>,
}

impl<'a> ::sce_forge_runtime::__private::Form for CodecChainHasTaggedParts<'a> {}

impl<'a> CodecChainHasTaggedForm for CodecChainHasTaggedParts<'a> {
    fn entries_has_0x7_has_0x9_header_wide(&self) -> CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntryForm> + Clone, 3>> {
        match &self.entries_has_0x7_has_0x9_header_wide {
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9Wide { entries, priority } => CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9Wide { entries: entries.iter(), priority: *priority },
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9 { entries, priority } => CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9 { entries: entries.iter(), priority: *priority },
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Wide { entries, priority, checksum } => CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Wide { entries: entries.iter(), priority: *priority, checksum: *checksum },
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9Wide { entries, priority } => CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9Wide { entries: entries.iter(), priority: *priority },
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7 { entries, priority, checksum } => CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7 { entries: entries.iter(), priority: *priority, checksum: *checksum },
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9 { entries } => CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9 { entries: entries.iter() },
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Wide { entries, priority, checksum } => CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Wide { entries: entries.iter(), priority: *priority, checksum: *checksum },
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Neither { entries, checksum } => CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Neither { entries: entries.iter(), checksum: *checksum },
        }
    }
    fn header(&self) -> u8 {
        self.header
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecChainHasTaggedWire::write_printed(self, w)
    }
}

#[allow(dead_code)]
impl<'a> CodecChainHasTaggedParts<'a> {
    /// The parts of what `src` says, each accessor of [`CodecChainHasTaggedSource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecChainHasTaggedSource + ?Sized>(src: &'a S) -> Self {
        Self {
            header: src.header(),
            entries_has_0x7_has_0x9_header_wide: src.entries_has_0x7_has_0x9_header_wide(),
        }
    }

    /// Encode the parts into the caller-owned sink: the bytes the codec's
    /// `encode` writes for the value they hold, by the form the build gives
    /// the codec.
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecChainHasTaggedWire::encode_form(self, w)
    }
}

impl<S: CodecChainHasTaggedWrite> ::sce_forge_runtime::__private::Form for CodecChainHasTaggedOwned<S> {}

impl<S: CodecChainHasTaggedWrite> CodecChainHasTaggedForm for CodecChainHasTaggedOwned<S> {
    fn entries_has_0x7_has_0x9_header_wide(&self) -> CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntryForm> + Clone, 3>> {
        match &self.entries_has_0x7_has_0x9_header_wide {
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9Wide { entries, priority } => CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9Wide { entries: entries.list_iter(), priority: *priority },
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9 { entries, priority } => CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9 { entries: entries.list_iter(), priority: *priority },
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Wide { entries, priority, checksum } => CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Wide { entries: entries.list_iter(), priority: *priority, checksum: *checksum },
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9Wide { entries, priority } => CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9Wide { entries: entries.list_iter(), priority: *priority },
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7 { entries, priority, checksum } => CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7 { entries: entries.list_iter(), priority: *priority, checksum: *checksum },
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9 { entries } => CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9 { entries: entries.list_iter() },
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Wide { entries, priority, checksum } => CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Wide { entries: entries.list_iter(), priority: *priority, checksum: *checksum },
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Neither { entries, checksum } => CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Neither { entries: entries.list_iter(), checksum: *checksum },
        }
    }
    fn header(&self) -> u8 {
        self.header
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecChainHasTaggedWire::write_printed(self, w)
    }
}

impl<'a> ::sce_forge_runtime::__private::Form for CodecChainHasTaggedView<'a> {}

impl<'a> CodecChainHasTaggedForm for CodecChainHasTaggedView<'a> {
    fn entries_has_0x7_has_0x9_header_wide(&self) -> CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntryForm> + Clone, 3>> {
        match &self.entries_has_0x7_has_0x9_header_wide {
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9Wide { entries, priority } => CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9Wide { entries: entries.iter(), priority: *priority },
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9 { entries, priority } => CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9 { entries: entries.iter(), priority: *priority },
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Wide { entries, priority, checksum } => CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Wide { entries: entries.iter(), priority: *priority, checksum: *checksum },
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9Wide { entries, priority } => CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9Wide { entries: entries.iter(), priority: *priority },
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7 { entries, priority, checksum } => CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7 { entries: entries.iter(), priority: *priority, checksum: *checksum },
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9 { entries } => CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9 { entries: entries.iter() },
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Wide { entries, priority, checksum } => CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Wide { entries: entries.iter(), priority: *priority, checksum: *checksum },
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Neither { entries, checksum } => CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Neither { entries: entries.iter(), checksum: *checksum },
        }
    }
    fn header(&self) -> u8 {
        self.header
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecChainHasTaggedWire::write_printed(self, w)
    }
}

/// The codec `CodecChainHasTagged` itself: what writes a form of its value (its value,
/// its view or its parts, [`CodecChainHasTaggedParts`]), holding no value and naming no
/// storage profile. A parent and every form write through it, so a
/// profile that cannot hold some field is never asked for here
/// (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecChainHasTaggedWire;

#[allow(dead_code)]
impl CodecChainHasTaggedWire {
    /// Encode the value `src` holds into the caller-owned sink: the bytes
    /// `CodecChainHasTagged::encode` writes for it. A length, a count or a gate flag is
    /// computed from what
    /// `src` holds. Every value `src` can hold has a frame, so the
    /// only error is the sink's (docs/adr/0065).
    pub fn encode_form<S: CodecChainHasTaggedForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed(src, w)
    }

    /// [`Self::encode_form`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_printed<S: CodecChainHasTaggedForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        let (_m_entries, _m_priority, _m_checksum) = match src.entries_has_0x7_has_0x9_header_wide() {
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9Wide { entries, priority } => (Some(entries.into_inner()), Some(priority), None),
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9 { entries, priority } => (Some(entries.into_inner()), Some(priority), None),
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Wide { entries, priority, checksum } => (Some(entries.into_inner()), Some(priority), Some(checksum)),
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9Wide { entries, priority } => (Some(entries.into_inner()), Some(priority), None),
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7 { entries, priority, checksum } => (Some(entries.into_inner()), Some(priority), Some(checksum)),
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9 { entries } => (Some(entries.into_inner()), None, None),
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Wide { entries, priority, checksum } => (Some(entries.into_inner()), Some(priority), Some(checksum)),
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Neither { entries, checksum } => (Some(entries.into_inner()), None, Some(checksum)),
        };
        let _k_entries: usize = _m_entries.clone().map_or(0, |_l| _l.len());
        let _d_header_wide: bool = matches!(src.entries_has_0x7_has_0x9_header_wide(), CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9Wide { .. } | CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Wide { .. } | CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9Wide { .. } | CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Wide { .. });
        let _c_header: u8 = (src.header() & !0x1) | u8::from(_d_header_wide);
        w.write_u8(_c_header)?;
        if let Some(_v) = _m_entries.clone() {
            for (_i, _e) in _v.enumerate() {
                super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntryForm::write_form_in(&_e, w, &super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntryOverrides::ctl_more(_i + 1 < _k_entries))?;
            }
        }
        if let Some(_v) = _m_priority {
            w.write_u8(_v)?;
        }
        if let Some(_v) = _m_checksum {
            w.write_u8((_v >> 8 & 0xFF) as u8)?;
            w.write_u8((_v & 0xFF) as u8)?;
        }
        Ok(())
    }

    /// The bytes [`Self::encode_form`] writes for `src`, found without
    /// writing them: the sum of the widths of its fields, each codec it
    /// holds by its own `size_of` (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    pub fn size_of<S: CodecChainHasTaggedForm + ?Sized>(src: &S) -> usize {
        let mut _n: usize = 0;
        let (_m_entries, _m_priority, _m_checksum) = match src.entries_has_0x7_has_0x9_header_wide() {
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9Wide { entries, priority } => (Some(entries.into_inner()), Some(priority), None),
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9 { entries, priority } => (Some(entries.into_inner()), Some(priority), None),
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Wide { entries, priority, checksum } => (Some(entries.into_inner()), Some(priority), Some(checksum)),
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9Wide { entries, priority } => (Some(entries.into_inner()), Some(priority), None),
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7 { entries, priority, checksum } => (Some(entries.into_inner()), Some(priority), Some(checksum)),
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9 { entries } => (Some(entries.into_inner()), None, None),
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Wide { entries, priority, checksum } => (Some(entries.into_inner()), Some(priority), Some(checksum)),
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Neither { entries, checksum } => (Some(entries.into_inner()), None, Some(checksum)),
        };
        let _k_entries: usize = _m_entries.clone().map_or(0, |_l| _l.len());
        let _d_header_wide: bool = matches!(src.entries_has_0x7_has_0x9_header_wide(), CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9Wide { .. } | CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Wide { .. } | CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9Wide { .. } | CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Wide { .. });
        let _c_header: u8 = (src.header() & !0x1) | u8::from(_d_header_wide);
        _n += 1;
        if let Some(_v) = _m_entries.clone() {
            for (_i, _e) in _v.enumerate() {
                _n += super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntryWire::size_of_in(&_e, &super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntryOverrides::ctl_more(_i + 1 < _k_entries));
            }
        }
        if let Some(_v) = _m_priority {
            _n += 1;
        }
        if let Some(_v) = _m_checksum {
            _n += 2;
        }
        _n
    }
}

impl<S: CodecChainHasTaggedForm + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S> for CodecChainHasTaggedWire {
    type Error<E> = E;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> where CodecError: From<K::Error> {
        <S as CodecChainHasTaggedForm>::write_form(src, w)
    }

    #[inline]
    fn size(src: &S) -> Result<usize, Self::Error<::core::convert::Infallible>> {
        Ok(Self::size_of(src))
    }
}

#[allow(dead_code)]
impl CodecChainHasTaggedWire {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: CodecChainHasTaggedForm + ?Sized>(src: &S) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: CodecChainHasTaggedForm + ?Sized>(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        <S as CodecChainHasTaggedForm>::write_form(src, &mut sink)?;
        Ok(sink.position())
    }
}


// ── View (ADR 0049) ──────────────────────────────────────────────────
/// What a read of `CodecChainHasTaggedView` asks of the hook it shows each chain entry to
/// (docs/adr/0171): a `ChainHook` of the entry of every chain the read reaches, this
/// codec's and those of every codec it reads. Every type that is all of them is one,
/// `()` among them. The view's table shows each entry it reads to the `ChainHook` of
/// the entry's type, which the trait answers (docs/adr/0180, D4).
#[allow(dead_code)]
pub trait CodecChainHasTaggedHook<'f>: ::sce_forge_runtime::codec::ChainHook<'f, super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntryView> + super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntryHook<'f> {
    /// Whether the `ChainHook` of the type of `entry`, an entry the view's table
    /// reads, judges the entries of a chain by what it admits; `None` for an entry
    /// of a type no chain the read reaches holds.
    #[doc(hidden)]
    fn table_admits(&self, entry: &'static ::sce_forge_runtime::table::TableKey) -> Option<bool> {
        if let Some(admits) = <Self as super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntryHook<'f>>::table_admits(self, entry) {
            return Some(admits);
        }
        None
    }

    /// Show `entry`, an entry of the chain `site` the view's table read, to the
    /// `ChainHook` of its type; `None` for an entry of a type no chain the read
    /// reaches holds.
    #[doc(hidden)]
    fn show_table_entry(
        &mut self,
        site: ::sce_forge_runtime::codec::ChainSite,
        bytes: &'f [u8],
        entry: ::sce_forge_runtime::table::ShownEntry<'_, 'f>,
    ) -> Option<Result<(), ::sce_forge_runtime::codec::EntryRefused>> {
        if let Some(shown) = <Self as super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntryHook<'f>>::show_table_entry(self, site, bytes, entry) {
            return Some(shown);
        }
        None
    }

    /// The set of rules the `ChainHook` of the type of `entry` judges the entries
    /// of the chain `site` by (docs/adr/0199, D1); `None` for an entry of a type no
    /// chain the read reaches holds.
    #[doc(hidden)]
    fn table_admission(
        &self,
        entry: &'static ::sce_forge_runtime::table::TableKey,
        site: ::sce_forge_runtime::codec::ChainSite,
    ) -> Option<&'static ::sce_forge_runtime::codec::AdmissionSet> {
        if let Some(set) = <Self as super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntryHook<'f>>::table_admission(self, entry, site) {
            return Some(set);
        }
        None
    }

    /// Hand `refused`, the entry of the chain `site` its admission refused, to the
    /// `ChainHook` of the type of `entry` (docs/adr/0199, D5); false for an entry of
    /// a type no chain the read reaches holds.
    #[doc(hidden)]
    fn table_refused(
        &mut self,
        entry: &'static ::sce_forge_runtime::table::TableKey,
        site: ::sce_forge_runtime::codec::ChainSite,
        refused: ::sce_forge_runtime::codec::RefusedEntry,
    ) -> bool {
        <Self as super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntryHook<'f>>::table_refused(self, entry, site, refused)
    }
}

impl<'f, H: ?Sized> CodecChainHasTaggedHook<'f> for H where H: ::sce_forge_runtime::codec::ChainHook<'f, super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntryView> + super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntryHook<'f> {}

/// A `CodecChainHasTaggedHook` as the hook the table of `CodecChainHasTaggedView` shows each chain entry to
/// (docs/adr/0180, D4): each entry is shown to the `ChainHook` of its type, as the
/// printed read shows it, and judged by what its chain admits where that hook reads
/// as a participant.
#[allow(dead_code)]
pub struct CodecChainHasTaggedTableHook<'h, H: ?Sized>(pub &'h mut H);

impl<'f, H: ?Sized + CodecChainHasTaggedHook<'f>> ::sce_forge_runtime::table::TableHook<'f> for CodecChainHasTaggedTableHook<'_, H> {
    fn admits(&self, entry: &'static ::sce_forge_runtime::table::TableKey) -> bool {
        <H as CodecChainHasTaggedHook<'f>>::table_admits(self.0, entry).unwrap_or(true)
    }

    fn entry(
        &mut self,
        site: ::sce_forge_runtime::codec::ChainSite,
        bytes: &'f [u8],
        entry: ::sce_forge_runtime::table::ShownEntry<'_, 'f>,
    ) -> Result<(), ::sce_forge_runtime::codec::EntryRefused> {
        <H as CodecChainHasTaggedHook<'f>>::show_table_entry(self.0, site, bytes, entry).unwrap_or(Ok(()))
    }

    fn admission(
        &self,
        entry: &'static ::sce_forge_runtime::table::TableKey,
        site: ::sce_forge_runtime::codec::ChainSite,
    ) -> &'static ::sce_forge_runtime::codec::AdmissionSet {
        <H as CodecChainHasTaggedHook<'f>>::table_admission(self.0, entry, site)
            .unwrap_or(&::sce_forge_runtime::codec::AdmissionSet::DOCUMENT)
    }

    fn refused(
        &mut self,
        entry: &'static ::sce_forge_runtime::table::TableKey,
        site: ::sce_forge_runtime::codec::ChainSite,
        refused: ::sce_forge_runtime::codec::RefusedEntry,
    ) {
        <H as CodecChainHasTaggedHook<'f>>::table_refused(self.0, entry, site, refused);
    }
}

/// How a list of `CodecChainHasTagged` reads its entries when it carries nothing from one
/// entry to the next: one walk for every such list of every codec.
#[allow(dead_code)]
pub struct CodecChainHasTaggedWalk;

impl ::sce_forge_runtime::codec::ListWalk<0> for CodecChainHasTaggedWalk {
    type Entry<'b> = CodecChainHasTaggedView<'b>;

    #[inline(always)]
    fn read<'b>(_r: &mut SceReader<'b>, _a: &[u8; 0]) -> Self::Entry<'b> {
        CodecChainHasTaggedView::read_with(_r, &mut ())
    }

    fn advance(_e: &Self::Entry<'_>, _s: &mut [u8; 0]) {  }
}

impl<'f, H: CodecChainHasTaggedHook<'f>> ::sce_forge_runtime::codec::ListWalkWith<'f, H, 0> for CodecChainHasTaggedWalk {
    #[inline(always)]
    fn read_with(_r: &mut SceReader<'f>, _a: &[u8; 0], _h: &mut H) -> Self::Entry<'f> {
        CodecChainHasTaggedView::read_with(_r, _h)
    }
}

/// The number each carrier of `CodecChainHasTagged` holds, by its place among its
/// fields: what the scan of a chain of it reads its rule's ranges off
/// (docs/adr/0173).
impl<'a> ::sce_forge_runtime::codec::EntryCarriers for CodecChainHasTaggedView<'a> {
    #[inline]
    fn carrier(&self, field: u8) -> u64 {
        match field {
            0 => u64::from(self.header),
            _ => 0,
        }
    }
}
// `CodecChainHasTaggedView` is what a decode of `CodecChainHasTagged` learned, not a
// copy of what the wire repeated: a scalar, a string or a bytes field is held
// as `CodecChainHasTagged` holds it, an embedded body or a variant arm as its
// own view, and a bounded list as the frame it was read from, how many entries
// it holds and what a walk needs to read them again (`ListView`). Its size
// depends on the number of fields and not on any `sce:max-count`, so moving
// one copies a few words however long its lists may be. `decode` refuses the
// frames `CodecChainHasTagged::decode` refuses, with the same error: the entries
// are decoded once to check them, and a walk afterwards cannot fail.
/// The site the entries of the chain `entries` are shown to a hook at
/// (docs/adr/0130), which a hook that tells its chains apart names rather
/// than spells (docs/adr/0199, D6).
pub const CODEC_CHAIN_HAS_TAGGED_ENTRIES_SITE: ::sce_forge_runtime::codec::ChainSite = ::sce_forge_runtime::codec::ChainSite { codec: "codec_chain_has_tagged", field: "entries" };

/// How `entries` reads its entries: the walk of every list of `CodecChainHasTaggedEntryView` that
/// carries nothing from one entry to the next.
#[allow(dead_code)]
pub type CodecChainHasTaggedEntriesWalk = super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntryWalk;

/// How a view scans the chain `entries` (docs/adr/0173): where it ends,
/// its depth, the bits of its entry's carrier that end it and the site its
/// entries are shown to a hook at, as data the runtime's one scan reads.
static CODEC_CHAIN_HAS_TAGGED_ENTRIES_SCAN: ::sce_forge_runtime::codec::ChainScanTable = ::sce_forge_runtime::codec::ChainScanTable::new(
    CODEC_CHAIN_HAS_TAGGED_ENTRIES_SITE,
    ::sce_forge_runtime::codec::ChainTable::new(
        ::sce_forge_runtime::codec::ChainEnd::Flag,
        Some(3),
        ::sce_forge_runtime::codec::Span::range(0, 1),
        &[],
        0,
    ),
    1,
);
/// The group `CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide` as `CodecChainHasTaggedView` holds it.
#[allow(dead_code)]
pub type CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWideView<'a> = CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide<::sce_forge_runtime::codec::NonEmptyListView<'a, super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntryWalk, 0>>;

#[allow(dead_code)]
#[repr(C)]
#[derive(Default, Debug, Clone, PartialEq)]
pub struct CodecChainHasTaggedView<'a> {
    pub header: u8,
    pub entries_has_0x7_has_0x9_header_wide: CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWideView<'a>,
}

#[allow(dead_code)]
impl<'a> CodecChainHasTaggedView<'a> {
    /// A view with every field at its own type's [`Default`]: the destination
    /// [`Self::decode_into`] fills.
    pub fn new() -> Self {
        Self::default()
    }

    /// Decode the next frame from `cursor`: the bytes, the bounds and the
    /// errors of [`CodecChainHasTaggedIn::decode`], held as a view. On success the
    /// cursor advances past the consumed bytes; on a refusal it does not move.
    /// The view is the value its read builds, answered as it is: no default of
    /// it is made first and copied over (docs/adr/0137).
    pub fn decode(cursor: &mut SceCursor<'a>) -> Result<Self, CodecError> {
        cursor.read_frame(Self::read)
    }

    /// [`Self::decode`] into a destination the caller owns, read where it
    /// stands ([`Self::read_into`]): no view is built elsewhere and copied in
    /// (docs/adr/0227). On `Err`, `_out` holds what the reads made of the
    /// frame and is not to be read.
    pub fn decode_into(cursor: &mut SceCursor<'a>, _out: &mut Self) -> Result<(), CodecError> {
        cursor.read_frame(|cursor| Self::read_into(cursor, _out))
    }

    /// Read the frame through `cursor`, the frame's reader, as a view built
    /// once from what its reads return (docs/adr/0128): a view is a value of a
    /// few words, so no field of it is written first with a default and then
    /// with what the frame says, and no arm's body is installed before it is
    /// read. Every read is total, each refusal is recorded in the reader and the
    /// first of them is the frame's verdict.
    pub fn read(cursor: &mut SceReader<'a>) -> Self {
        Self::read_with(cursor, &mut ())
    }

    /// [`Self::read`], each entry of every chain the frame holds, this view's
    /// and those of every body it reads, shown to `_hook` right after the entry
    /// is read (docs/adr/0130). What the hook refuses is the frame's refusal.
    /// The hook is generic, so a read with `()` is [`Self::read`] itself. A
    /// view that embeds, dispatches to or lists this one reads it through this
    /// one function, out of line where the set reads it from two sites or more
    /// so that no site holds a copy (docs/adr/0136, docs/adr/0137).
    pub fn read_with<H: CodecChainHasTaggedHook<'a>>(cursor: &mut SceReader<'a>, _hook: &mut H) -> Self {
        // Streaming decode (SSOT selection: `needs_streaming`).
        // The positional `raw[byte_off]` path is valid only when every
        // field's absolute offset is fixed at codegen time; this branch
        // handles every codec where it is not — present-if-gated fields
        // (runtime presence), VLE / repeat / TLV-chain / embed fields
        // (runtime width), string fields (UTF-8 decode), and a fixed field
        // after a variable-length payload (offset depends on the payload
        // length). Each field reads its own bytes from the reader and
        // consumes exactly what it read. Per-field `is_repeat` /
        // `is_tlv_chain` / `is_embed` route to their dedicated helpers;
        // every other field flows through `present_if_decode_stmt`, whose
        // non-gated arm covers plain fixed / tail / length-ref / VLE reads.
        let header = {
            let raw = cursor.take_array::<1>();
            raw[0]
        };
        #[allow(clippy::needless_late_init)]
        let entries: Bounded<::sce_forge_runtime::codec::NonEmptyListView<'a, super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntryWalk, 0>, 3, 1>;
        let mut _notes_entries = ::sce_forge_runtime::codec::ChainNotes::<2>::new();
        {
            struct Noted<'n> {
                notes: &'n mut ::sce_forge_runtime::codec::ChainNotes<2>,
                first: ::sce_forge_runtime::codec::KeepFirst<'n, super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntryView>,
            }
            impl<'n> ::sce_forge_runtime::codec::Judge<super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntryView> for Noted<'n> {
                fn judge(&mut self, _e: &super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntryView) {
                    self.notes.note([u64::from(_e.entry_type) == 7u64, u64::from(_e.entry_type) == 9u64]);
                    ::sce_forge_runtime::codec::Judge::judge(&mut self.first, _e);
                }
            }
            let _rest = cursor.rest();
            let mut _first = None;
            let ::sce_forge_runtime::codec::ChainScanned { count: _count, first_end: _first_end } = ::sce_forge_runtime::codec::walk_chain_with::<super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntryWalk, _, _, 0>(cursor, &CODEC_CHAIN_HAS_TAGGED_ENTRIES_SCAN, _hook, ::sce_forge_runtime::codec::ChainScan { args: [] }, Some(&mut Noted { notes: &mut _notes_entries, first: ::sce_forge_runtime::codec::KeepFirst::new(&mut _first) }));
            entries = cursor.settle(::sce_forge_runtime::codec::NonEmptyListView::scanned(ListView::new(_rest, _count, []), _first, _first_end).ok_or(CodecError::NeedMoreBytes).and_then(|_l| Bounded::new(_l).ok_or(CodecError::TooManyElements)));
        }
        let _has_entries_7 = _notes_entries.has(0);
        let _has_entries_9 = _notes_entries.has(1);
        let priority = if _has_entries_7 || (header & 0x01u8) != 0 {
            let raw = cursor.take_array::<1>();
            Some(raw[0])
        } else {
            None
        };
        let checksum = if !_has_entries_9 {
            let raw = cursor.take_array::<2>();
            Some(((raw[0] as u16) << 8) | raw[1] as u16)
        } else {
            None
        };
        if cursor.failed() {
            return Self::default();
        }
        Self {
            header,
            entries_has_0x7_has_0x9_header_wide: cursor.settle(match (_has_entries_7, _has_entries_9, (header & 0x01u8) != 0) { (true, true, true) => ::sce_forge_runtime::codec::Chain::from_scan(entries.into_inner(), &_notes_entries).ok_or(CodecError::PresentIfMismatch).map(|_m0| CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9Wide { entries: _m0, priority: priority.unwrap_or_default() }), (true, true, false) => ::sce_forge_runtime::codec::Chain::from_scan(entries.into_inner(), &_notes_entries).ok_or(CodecError::PresentIfMismatch).map(|_m0| CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9 { entries: _m0, priority: priority.unwrap_or_default() }), (true, false, true) => ::sce_forge_runtime::codec::Chain::from_scan(entries.into_inner(), &_notes_entries).ok_or(CodecError::PresentIfMismatch).map(|_m0| CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Wide { entries: _m0, priority: priority.unwrap_or_default(), checksum: checksum.unwrap_or_default() }), (false, true, true) => ::sce_forge_runtime::codec::Chain::from_scan(entries.into_inner(), &_notes_entries).ok_or(CodecError::PresentIfMismatch).map(|_m0| CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9Wide { entries: _m0, priority: priority.unwrap_or_default() }), (true, false, false) => ::sce_forge_runtime::codec::Chain::from_scan(entries.into_inner(), &_notes_entries).ok_or(CodecError::PresentIfMismatch).map(|_m0| CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7 { entries: _m0, priority: priority.unwrap_or_default(), checksum: checksum.unwrap_or_default() }), (false, true, false) => ::sce_forge_runtime::codec::Chain::from_scan(entries.into_inner(), &_notes_entries).ok_or(CodecError::PresentIfMismatch).map(|_m0| CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9 { entries: _m0 }), (false, false, true) => ::sce_forge_runtime::codec::Chain::from_scan(entries.into_inner(), &_notes_entries).ok_or(CodecError::PresentIfMismatch).map(|_m0| CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Wide { entries: _m0, priority: priority.unwrap_or_default(), checksum: checksum.unwrap_or_default() }), (false, false, false) => ::sce_forge_runtime::codec::Chain::from_scan(entries.into_inner(), &_notes_entries).ok_or(CodecError::PresentIfMismatch).map(|_m0| CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Neither { entries: _m0, checksum: checksum.unwrap_or_default() }), }),
        }

    }

    /// [`Self::read_into_with`] with `()` for the hook, which is shown
    /// nothing.
    pub fn read_into(cursor: &mut SceReader<'a>, _out: &mut Self) {
        Self::read_into_with(cursor, _out, &mut ());
    }

    /// [`Self::read_with`] into `_out`, the place the caller names
    /// (docs/adr/0227): each field is written there once and each body the
    /// view holds, an arm of its variant or an embedded body, is read where it
    /// stands in `_out`, in place where `_out` holds that arm or a present
    /// body already, as a destination read into frame after frame does, and
    /// otherwise read as a value and moved in once. No default is written
    /// first (docs/adr/0128). On a refusal `_out` holds what the reads made of
    /// the frame and is not to be read.
    pub fn read_into_with<H: CodecChainHasTaggedHook<'a>>(cursor: &mut SceReader<'a>, _out: &mut Self, _hook: &mut H) {
        // Streaming decode (SSOT selection: `needs_streaming`).
        // The positional `raw[byte_off]` path is valid only when every
        // field's absolute offset is fixed at codegen time; this branch
        // handles every codec where it is not — present-if-gated fields
        // (runtime presence), VLE / repeat / TLV-chain / embed fields
        // (runtime width), string fields (UTF-8 decode), and a fixed field
        // after a variable-length payload (offset depends on the payload
        // length). Each field reads its own bytes from the reader and
        // consumes exactly what it read. Per-field `is_repeat` /
        // `is_tlv_chain` / `is_embed` route to their dedicated helpers;
        // every other field flows through `present_if_decode_stmt`, whose
        // non-gated arm covers plain fixed / tail / length-ref / VLE reads.
        let header = {
            let raw = cursor.take_array::<1>();
            raw[0]
        };
        #[allow(clippy::needless_late_init)]
        let entries: Bounded<::sce_forge_runtime::codec::NonEmptyListView<'a, super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntryWalk, 0>, 3, 1>;
        let mut _notes_entries = ::sce_forge_runtime::codec::ChainNotes::<2>::new();
        {
            struct Noted<'n> {
                notes: &'n mut ::sce_forge_runtime::codec::ChainNotes<2>,
                first: ::sce_forge_runtime::codec::KeepFirst<'n, super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntryView>,
            }
            impl<'n> ::sce_forge_runtime::codec::Judge<super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntryView> for Noted<'n> {
                fn judge(&mut self, _e: &super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntryView) {
                    self.notes.note([u64::from(_e.entry_type) == 7u64, u64::from(_e.entry_type) == 9u64]);
                    ::sce_forge_runtime::codec::Judge::judge(&mut self.first, _e);
                }
            }
            let _rest = cursor.rest();
            let mut _first = None;
            let ::sce_forge_runtime::codec::ChainScanned { count: _count, first_end: _first_end } = ::sce_forge_runtime::codec::walk_chain_with::<super::codec_chain_has_tagged_entry::CodecChainHasTaggedEntryWalk, _, _, 0>(cursor, &CODEC_CHAIN_HAS_TAGGED_ENTRIES_SCAN, _hook, ::sce_forge_runtime::codec::ChainScan { args: [] }, Some(&mut Noted { notes: &mut _notes_entries, first: ::sce_forge_runtime::codec::KeepFirst::new(&mut _first) }));
            entries = cursor.settle(::sce_forge_runtime::codec::NonEmptyListView::scanned(ListView::new(_rest, _count, []), _first, _first_end).ok_or(CodecError::NeedMoreBytes).and_then(|_l| Bounded::new(_l).ok_or(CodecError::TooManyElements)));
        }
        let _has_entries_7 = _notes_entries.has(0);
        let _has_entries_9 = _notes_entries.has(1);
        let priority = if _has_entries_7 || (header & 0x01u8) != 0 {
            let raw = cursor.take_array::<1>();
            Some(raw[0])
        } else {
            None
        };
        let checksum = if !_has_entries_9 {
            let raw = cursor.take_array::<2>();
            Some(((raw[0] as u16) << 8) | raw[1] as u16)
        } else {
            None
        };
        if cursor.failed() {
            return;
        }
        _out.header = header;
        _out.entries_has_0x7_has_0x9_header_wide = cursor.settle(match (_has_entries_7, _has_entries_9, (header & 0x01u8) != 0) { (true, true, true) => ::sce_forge_runtime::codec::Chain::from_scan(entries.into_inner(), &_notes_entries).ok_or(CodecError::PresentIfMismatch).map(|_m0| CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9Wide { entries: _m0, priority: priority.unwrap_or_default() }), (true, true, false) => ::sce_forge_runtime::codec::Chain::from_scan(entries.into_inner(), &_notes_entries).ok_or(CodecError::PresentIfMismatch).map(|_m0| CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9 { entries: _m0, priority: priority.unwrap_or_default() }), (true, false, true) => ::sce_forge_runtime::codec::Chain::from_scan(entries.into_inner(), &_notes_entries).ok_or(CodecError::PresentIfMismatch).map(|_m0| CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Wide { entries: _m0, priority: priority.unwrap_or_default(), checksum: checksum.unwrap_or_default() }), (false, true, true) => ::sce_forge_runtime::codec::Chain::from_scan(entries.into_inner(), &_notes_entries).ok_or(CodecError::PresentIfMismatch).map(|_m0| CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9Wide { entries: _m0, priority: priority.unwrap_or_default() }), (true, false, false) => ::sce_forge_runtime::codec::Chain::from_scan(entries.into_inner(), &_notes_entries).ok_or(CodecError::PresentIfMismatch).map(|_m0| CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7 { entries: _m0, priority: priority.unwrap_or_default(), checksum: checksum.unwrap_or_default() }), (false, true, false) => ::sce_forge_runtime::codec::Chain::from_scan(entries.into_inner(), &_notes_entries).ok_or(CodecError::PresentIfMismatch).map(|_m0| CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9 { entries: _m0 }), (false, false, true) => ::sce_forge_runtime::codec::Chain::from_scan(entries.into_inner(), &_notes_entries).ok_or(CodecError::PresentIfMismatch).map(|_m0| CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Wide { entries: _m0, priority: priority.unwrap_or_default(), checksum: checksum.unwrap_or_default() }), (false, false, false) => ::sce_forge_runtime::codec::Chain::from_scan(entries.into_inner(), &_notes_entries).ok_or(CodecError::PresentIfMismatch).map(|_m0| CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Neither { entries: _m0, checksum: checksum.unwrap_or_default() }), });

    }

    /// [`Self::decode_into`] with each chain entry shown to `hook`
    /// ([`Self::read_into_with`]), read where `_out` stands
    /// (docs/adr/0227); the frame's verdict is the first refusal, the hook's
    /// among them.
    pub fn decode_with<H: CodecChainHasTaggedHook<'a>>(cursor: &mut SceCursor<'a>, _out: &mut Self, hook: &mut H) -> Result<(), CodecError> {
        cursor.read_frame(|cursor| Self::read_into_with(cursor, _out, hook))
    }

    /// Fill `_out`, the builder form [`CodecChainHasTaggedIn`] a sender fills and
    /// encodes, with what this view says: every field, each embedded body, the
    /// variant arm, and each list entry as the walk yields it, built in the
    /// destination where it will live. Fails only where the destination cannot
    /// hold it, which a destination of the same declared bounds does.
    // The name every view's method has (ADR 0049), which borrows because a
    // view is read, not consumed. Clippy leaves an exported method's name
    // alone; a crate that includes this module privately is asked to rename
    // it, and the one name is what lets a codec reach every view it holds.
    #[allow(clippy::wrong_self_convention)]
    pub fn into_builder<D>(&self, _out: &mut CodecChainHasTaggedIn<::sce_forge_runtime::codec::Lent<'a, D>>) -> Result<(), CodecError> where D: CodecChainHasTaggedLentStorage {
        _out.header = self.header;
        match &self.entries_has_0x7_has_0x9_header_wide {
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9Wide { entries, priority } => {
                let _o_entries = ::sce_forge_runtime::codec::Chain::new({ let mut _v = ::sce_forge_runtime::codec::SceList::empty(); for _e in ::sce_forge_runtime::codec::Entries::entries(entries.inner()) { ::sce_forge_runtime::codec::SceList::try_push(&mut _v, Default::default())?; if let Some(_slot) = ::sce_forge_runtime::codec::SceList::last_mut(&mut _v) { _e.into_builder(_slot)?; } } _v }).expect("the projection keeps each entry's identifier");
                let mut _o_priority: u8 = Default::default();
                _o_priority = *priority;
                _out.entries_has_0x7_has_0x9_header_wide = CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9Wide { entries: _o_entries, priority: _o_priority };
            }
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9 { entries, priority } => {
                let _o_entries = ::sce_forge_runtime::codec::Chain::new({ let mut _v = ::sce_forge_runtime::codec::SceList::empty(); for _e in ::sce_forge_runtime::codec::Entries::entries(entries.inner()) { ::sce_forge_runtime::codec::SceList::try_push(&mut _v, Default::default())?; if let Some(_slot) = ::sce_forge_runtime::codec::SceList::last_mut(&mut _v) { _e.into_builder(_slot)?; } } _v }).expect("the projection keeps each entry's identifier");
                let mut _o_priority: u8 = Default::default();
                _o_priority = *priority;
                _out.entries_has_0x7_has_0x9_header_wide = CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9 { entries: _o_entries, priority: _o_priority };
            }
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Wide { entries, priority, checksum } => {
                let _o_entries = ::sce_forge_runtime::codec::Chain::new({ let mut _v = ::sce_forge_runtime::codec::SceList::empty(); for _e in ::sce_forge_runtime::codec::Entries::entries(entries.inner()) { ::sce_forge_runtime::codec::SceList::try_push(&mut _v, Default::default())?; if let Some(_slot) = ::sce_forge_runtime::codec::SceList::last_mut(&mut _v) { _e.into_builder(_slot)?; } } _v }).expect("the projection keeps each entry's identifier");
                let mut _o_priority: u8 = Default::default();
                _o_priority = *priority;
                let mut _o_checksum: u16 = Default::default();
                _o_checksum = *checksum;
                _out.entries_has_0x7_has_0x9_header_wide = CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Wide { entries: _o_entries, priority: _o_priority, checksum: _o_checksum };
            }
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9Wide { entries, priority } => {
                let _o_entries = ::sce_forge_runtime::codec::Chain::new({ let mut _v = ::sce_forge_runtime::codec::SceList::empty(); for _e in ::sce_forge_runtime::codec::Entries::entries(entries.inner()) { ::sce_forge_runtime::codec::SceList::try_push(&mut _v, Default::default())?; if let Some(_slot) = ::sce_forge_runtime::codec::SceList::last_mut(&mut _v) { _e.into_builder(_slot)?; } } _v }).expect("the projection keeps each entry's identifier");
                let mut _o_priority: u8 = Default::default();
                _o_priority = *priority;
                _out.entries_has_0x7_has_0x9_header_wide = CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9Wide { entries: _o_entries, priority: _o_priority };
            }
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7 { entries, priority, checksum } => {
                let _o_entries = ::sce_forge_runtime::codec::Chain::new({ let mut _v = ::sce_forge_runtime::codec::SceList::empty(); for _e in ::sce_forge_runtime::codec::Entries::entries(entries.inner()) { ::sce_forge_runtime::codec::SceList::try_push(&mut _v, Default::default())?; if let Some(_slot) = ::sce_forge_runtime::codec::SceList::last_mut(&mut _v) { _e.into_builder(_slot)?; } } _v }).expect("the projection keeps each entry's identifier");
                let mut _o_priority: u8 = Default::default();
                _o_priority = *priority;
                let mut _o_checksum: u16 = Default::default();
                _o_checksum = *checksum;
                _out.entries_has_0x7_has_0x9_header_wide = CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7 { entries: _o_entries, priority: _o_priority, checksum: _o_checksum };
            }
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9 { entries } => {
                let _o_entries = ::sce_forge_runtime::codec::Chain::new({ let mut _v = ::sce_forge_runtime::codec::SceList::empty(); for _e in ::sce_forge_runtime::codec::Entries::entries(entries.inner()) { ::sce_forge_runtime::codec::SceList::try_push(&mut _v, Default::default())?; if let Some(_slot) = ::sce_forge_runtime::codec::SceList::last_mut(&mut _v) { _e.into_builder(_slot)?; } } _v }).expect("the projection keeps each entry's identifier");
                _out.entries_has_0x7_has_0x9_header_wide = CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9 { entries: _o_entries };
            }
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Wide { entries, priority, checksum } => {
                let _o_entries = ::sce_forge_runtime::codec::Chain::new({ let mut _v = ::sce_forge_runtime::codec::SceList::empty(); for _e in ::sce_forge_runtime::codec::Entries::entries(entries.inner()) { ::sce_forge_runtime::codec::SceList::try_push(&mut _v, Default::default())?; if let Some(_slot) = ::sce_forge_runtime::codec::SceList::last_mut(&mut _v) { _e.into_builder(_slot)?; } } _v }).expect("the projection keeps each entry's identifier");
                let mut _o_priority: u8 = Default::default();
                _o_priority = *priority;
                let mut _o_checksum: u16 = Default::default();
                _o_checksum = *checksum;
                _out.entries_has_0x7_has_0x9_header_wide = CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Wide { entries: _o_entries, priority: _o_priority, checksum: _o_checksum };
            }
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Neither { entries, checksum } => {
                let _o_entries = ::sce_forge_runtime::codec::Chain::new({ let mut _v = ::sce_forge_runtime::codec::SceList::empty(); for _e in ::sce_forge_runtime::codec::Entries::entries(entries.inner()) { ::sce_forge_runtime::codec::SceList::try_push(&mut _v, Default::default())?; if let Some(_slot) = ::sce_forge_runtime::codec::SceList::last_mut(&mut _v) { _e.into_builder(_slot)?; } } _v }).expect("the projection keeps each entry's identifier");
                let mut _o_checksum: u16 = Default::default();
                _o_checksum = *checksum;
                _out.entries_has_0x7_has_0x9_header_wide = CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Neither { entries: _o_entries, checksum: _o_checksum };
            }
        }
        Ok(())
    }

    /// Worst-case encoded byte count for this codec, as
    /// [`CodecChainHasTaggedIn::MAX_ENCODED_BYTES`].
    pub const MAX_ENCODED_BYTES: usize = 13;

    /// Encode what this view says into the caller-owned sink: the bytes
    /// [`CodecChainHasTaggedIn::encode`] writes for the value [`Self::into_builder`]
    /// fills, written straight from the view, walking each list, without the
    /// builder. It writes the canonical wire, not the frame the view was decoded
    /// from, so a frame `decode` accepted in a form that is not canonical is
    /// not passed on as it came.
    pub fn encode<S: SceSink>(&self, w: &mut S) -> Result<(), S::Error> {
        CodecChainHasTaggedWire::encode_form(self, w)
    }

    sce_forge_runtime::with_alloc! {
        /// Heap-backed convenience facade over [`Self::encode`], which refuses no
        /// value (docs/adr/0065).
        pub fn encode_to_vec(&self) -> Vec<u8> {
            let mut _sce_v: Vec<u8> = Vec::with_capacity(Self::MAX_ENCODED_BYTES);
            let Ok(()) = self.encode(&mut VecSink::new(&mut _sce_v));
            _sce_v
        }
    }

    pub fn wide(&self) -> bool {
        (self.header & 0x01) != 0
    }

}

// ── Owned projection (storage-parameterised native form) ─────────────
// `CodecChainHasTagged<'a>` above is a zero-copy view borrowing the decode
// buffer. Consumers that persist a decoded value beyond the buffer's
// lifetime — including the self-contained bounded-collection that stores
// elements by value — call `.try_into_owned()` for this lifetime-free
// `CodecChainHasTaggedOwned`. The rkyv-style Archived(borrowed) ↔ native
// (owned) split, both generated from the one SCXML source (SSOT).
//
// The owned form is parameterised by a storage profile rather than fixed at
// build-configuration time: `CodecChainHasTaggedOwned<Heap>` holds growable
// containers with the declared capacities advisory, `CodecChainHasTaggedOwned<Inline>`
// holds every field inline at its declared capacity and never allocates, and
// both exist in the same binary. `CodecChainHasTaggedOwned` alone is the build's
// default profile. Because the non-allocating profile is a *type*, this mirror
// carries no `alloc` gate at all — a list- or embed-bearing codec has an owned
// form on the heap-free tier too, and a heap-capable consumer can still pin a
// value to storage that is guaranteed not to allocate.
//
// `try_into_owned` is the fallible direction (one `?` per profile: on the
// growable profile the copy cannot fail, on the inline profile it enforces
// each declared bound); `try_as_borrowed` re-borrows any profile back
// into the single borrowed view that owns `encode`; `transcode_in` moves a
// value between profiles as a checked projection rather than a re-decode.
//
// Decoding picks the profile from the call (`try_into_owned_in::<Inline>()`).
// Hand-assembling one instead names it on the value or its binding —
// `let v: CodecChainHasTaggedOwned = CodecChainHasTaggedOwned { .. };`
// — because the fields reach the profile through its associated container
// types, which cannot be run backwards to recover the profile from a value.
// Naming it once is also what lets each field's container infer, so no call
// site repeats a capacity. A capacity is not in this file at all except as
// what `Inline` holds: a deployment answers for the same tags from its own.

// The lent value at any profile `D` that holds its lists: what a decode of a
// frame gives where bytes and text borrow it, `CodecChainHasTagged<'a>` being it
// at `Inline` (docs/adr/0077 §7).
#[allow(dead_code)]
impl<'a, D> CodecChainHasTaggedIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecChainHasTaggedLentStorage {
    /// Deep-copy this borrowed zero-copy view into an owned, lifetime-free
    /// [`CodecChainHasTaggedOwned`] held in the given storage profile. Call at
    /// a decode boundary when the decoded value must outlive the input
    /// buffer — stored in a long-lived enum, moved across an async task, or
    /// inserted by value into a bounded-collection.
    ///
    /// Fallible for profile uniformity. Every value of this type is within
    /// each declared bound, since its lists, bytes and text hold their bounds
    /// in their types (docs/adr/0077 §3), and the inline and growable profiles
    /// hold each field at its bound, so the projection does not fail on them.
    /// A profile whose capacity is below a bound raises
    /// `CodecError::CapacityExceeded` for a value it cannot hold.
    pub fn try_into_owned_in<S: CodecChainHasTaggedFrom<'a>>(self) -> Result<CodecChainHasTaggedOwned<S>, CodecError> {
        Ok(CodecChainHasTaggedOwned {
            header: self.header,
            entries_has_0x7_has_0x9_header_wide: match self.entries_has_0x7_has_0x9_header_wide { CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9Wide { entries, priority } => CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9Wide { entries: ::sce_forge_runtime::codec::try_collect_held(entries, Ok)?, priority }, CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9 { entries, priority } => CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9 { entries: ::sce_forge_runtime::codec::try_collect_held(entries, Ok)?, priority }, CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Wide { entries, priority, checksum } => CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Wide { entries: ::sce_forge_runtime::codec::try_collect_held(entries, Ok)?, priority, checksum }, CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9Wide { entries, priority } => CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9Wide { entries: ::sce_forge_runtime::codec::try_collect_held(entries, Ok)?, priority }, CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7 { entries, priority, checksum } => CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7 { entries: ::sce_forge_runtime::codec::try_collect_held(entries, Ok)?, priority, checksum }, CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9 { entries } => CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9 { entries: ::sce_forge_runtime::codec::try_collect_held(entries, Ok)? }, CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Wide { entries, priority, checksum } => CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Wide { entries: ::sce_forge_runtime::codec::try_collect_held(entries, Ok)?, priority, checksum }, CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Neither { entries, checksum } => CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Neither { entries: ::sce_forge_runtime::codec::try_collect_held(entries, Ok)?, checksum }, },
        })
    }

    /// The same projection at the build's default storage profile — growable
    /// where an allocator exists, inline on the heap-free tier.
    pub fn try_into_owned(self) -> Result<CodecChainHasTaggedOwned, CodecError> {
        self.try_into_owned_in()
    }
}

#[allow(dead_code)]
impl<S: CodecChainHasTaggedStorage> CodecChainHasTaggedOwned<S> {
    /// Re-borrow this owned value back into the zero-copy borrowed view —
    /// the inverse of `try_into_owned_in`. `encode` lives only on the
    /// borrowed view (the owned form is read-only), so an owned consumer
    /// reaches it via `try_as_borrowed` then `encode` / `encode_to_vec`.
    /// Each field is projected by reference — a cheap re-borrow, not a copy.
    /// Fallible: a bounded `<sce:repeat>` / `<sce:tlv-chain>` list holding
    /// more than its declared `N` raises `CodecError::TooManyElements` — the
    /// same bound decode enforces. Only a growable profile can hold such a
    /// list; on the inline profile the source is already within bounds.
    pub fn try_as_borrowed(&self) -> Result<CodecChainHasTaggedIn<::sce_forge_runtime::codec::Lent<'_, S>>, CodecError> {
        let mut _out = Default::default();
        self.try_as_borrowed_into(&mut _out)?;
        Ok(_out)
    }

    /// [`Self::try_as_borrowed`] into a destination the caller owns, each
    /// bounded list and embedded body projected in the field where it sits.
    ///
    /// A bounded list moves by copying its whole declared capacity, so a
    /// projection that returns one copies the declared maximum at every layer
    /// it passes through (the optional wrapper, the borrowed struct, the
    /// variant, the caller's binding), however few entries the list holds. A
    /// caller on a path where that shows projects into a destination it owns,
    /// then encodes from it. On `Err`, `_out` holds what was projected so far
    /// and is not to be read.
    pub fn try_as_borrowed_into<'o>(&'o self, _out: &mut CodecChainHasTaggedIn<::sce_forge_runtime::codec::Lent<'o, S>>) -> Result<(), CodecError> {
        _out.header = self.header;
        match &self.entries_has_0x7_has_0x9_header_wide {
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9Wide { entries, priority } => {
                let _o_entries = ::sce_forge_runtime::codec::Chain::new({ let mut _v = ::sce_forge_runtime::codec::SceList::empty(); ::sce_forge_runtime::codec::try_project_bounded_into(&mut _v, entries.inner(), |_e| Ok(_e.clone()))?; _v }).expect("the projection keeps each entry's identifier");
                let mut _o_priority: u8 = Default::default();
                _o_priority = *priority;
                _out.entries_has_0x7_has_0x9_header_wide = CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9Wide { entries: _o_entries, priority: _o_priority };
            }
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9 { entries, priority } => {
                let _o_entries = ::sce_forge_runtime::codec::Chain::new({ let mut _v = ::sce_forge_runtime::codec::SceList::empty(); ::sce_forge_runtime::codec::try_project_bounded_into(&mut _v, entries.inner(), |_e| Ok(_e.clone()))?; _v }).expect("the projection keeps each entry's identifier");
                let mut _o_priority: u8 = Default::default();
                _o_priority = *priority;
                _out.entries_has_0x7_has_0x9_header_wide = CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Has0x9 { entries: _o_entries, priority: _o_priority };
            }
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Wide { entries, priority, checksum } => {
                let _o_entries = ::sce_forge_runtime::codec::Chain::new({ let mut _v = ::sce_forge_runtime::codec::SceList::empty(); ::sce_forge_runtime::codec::try_project_bounded_into(&mut _v, entries.inner(), |_e| Ok(_e.clone()))?; _v }).expect("the projection keeps each entry's identifier");
                let mut _o_priority: u8 = Default::default();
                _o_priority = *priority;
                let mut _o_checksum: u16 = Default::default();
                _o_checksum = *checksum;
                _out.entries_has_0x7_has_0x9_header_wide = CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7Wide { entries: _o_entries, priority: _o_priority, checksum: _o_checksum };
            }
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9Wide { entries, priority } => {
                let _o_entries = ::sce_forge_runtime::codec::Chain::new({ let mut _v = ::sce_forge_runtime::codec::SceList::empty(); ::sce_forge_runtime::codec::try_project_bounded_into(&mut _v, entries.inner(), |_e| Ok(_e.clone()))?; _v }).expect("the projection keeps each entry's identifier");
                let mut _o_priority: u8 = Default::default();
                _o_priority = *priority;
                _out.entries_has_0x7_has_0x9_header_wide = CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9Wide { entries: _o_entries, priority: _o_priority };
            }
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7 { entries, priority, checksum } => {
                let _o_entries = ::sce_forge_runtime::codec::Chain::new({ let mut _v = ::sce_forge_runtime::codec::SceList::empty(); ::sce_forge_runtime::codec::try_project_bounded_into(&mut _v, entries.inner(), |_e| Ok(_e.clone()))?; _v }).expect("the projection keeps each entry's identifier");
                let mut _o_priority: u8 = Default::default();
                _o_priority = *priority;
                let mut _o_checksum: u16 = Default::default();
                _o_checksum = *checksum;
                _out.entries_has_0x7_has_0x9_header_wide = CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x7 { entries: _o_entries, priority: _o_priority, checksum: _o_checksum };
            }
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9 { entries } => {
                let _o_entries = ::sce_forge_runtime::codec::Chain::new({ let mut _v = ::sce_forge_runtime::codec::SceList::empty(); ::sce_forge_runtime::codec::try_project_bounded_into(&mut _v, entries.inner(), |_e| Ok(_e.clone()))?; _v }).expect("the projection keeps each entry's identifier");
                _out.entries_has_0x7_has_0x9_header_wide = CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Has0x9 { entries: _o_entries };
            }
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Wide { entries, priority, checksum } => {
                let _o_entries = ::sce_forge_runtime::codec::Chain::new({ let mut _v = ::sce_forge_runtime::codec::SceList::empty(); ::sce_forge_runtime::codec::try_project_bounded_into(&mut _v, entries.inner(), |_e| Ok(_e.clone()))?; _v }).expect("the projection keeps each entry's identifier");
                let mut _o_priority: u8 = Default::default();
                _o_priority = *priority;
                let mut _o_checksum: u16 = Default::default();
                _o_checksum = *checksum;
                _out.entries_has_0x7_has_0x9_header_wide = CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Wide { entries: _o_entries, priority: _o_priority, checksum: _o_checksum };
            }
            CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Neither { entries, checksum } => {
                let _o_entries = ::sce_forge_runtime::codec::Chain::new({ let mut _v = ::sce_forge_runtime::codec::SceList::empty(); ::sce_forge_runtime::codec::try_project_bounded_into(&mut _v, entries.inner(), |_e| Ok(_e.clone()))?; _v }).expect("the projection keeps each entry's identifier");
                let mut _o_checksum: u16 = Default::default();
                _o_checksum = *checksum;
                _out.entries_has_0x7_has_0x9_header_wide = CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide::Neither { entries: _o_entries, checksum: _o_checksum };
            }
        }
        Ok(())
    }

    /// Move this value to a different storage profile — growable to inline
    /// when handing it to a path that must not allocate, or inline to
    /// growable when it is leaving that path.
    ///
    /// A checked projection through the borrowed view, not a re-decode: the
    /// bytes are copied once and every destination capacity is enforced, so
    /// a value that cannot fit the target profile is rejected here rather
    /// than truncated.
    pub fn transcode_in<D: for<'x> CodecChainHasTaggedFrom<'x>>(&self) -> Result<CodecChainHasTaggedOwned<D>, CodecError> {
        self.try_as_borrowed()?.try_into_owned_in::<D>()
    }
}
