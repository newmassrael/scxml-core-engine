#![doc = "SCE-MAP: codec_tlv_chain_present_if_basic:37 :: _forge_body"]
// SCE-MAP: codec_tlv_chain_present_if_basic:37 :: _forge_body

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

// pub API: codecs are intended for cross-crate consumption (SCE_FORGE.md
// §6 codec). The kind-agnostic conformance harness only references a
// subset of fixtures, so unused-but-pub fields/methods would otherwise
// trigger dead_code on every codec build.
use super::codec_tlv_entry::CodecTlvEntryOwned;
/// The field `entries` of `CodecTlvChainPresentIfBasic`, which a storage profile
/// answers for by this type.
#[allow(dead_code)]
pub struct CodecTlvChainPresentIfBasicEntriesField;

impl ::sce_forge_runtime::codec::HoldsList<CodecTlvChainPresentIfBasicEntriesField> for ::sce_forge_runtime::codec::Inline {
    type List<T> = ::sce_forge_runtime::codec::BoundedList<T, 4, ::sce_forge_runtime::portable::Inline> where T: Default + ::core::fmt::Debug + Clone + PartialEq;
}


/// What `CodecTlvChainPresentIfBasicIn` and the codecs it holds ask of a storage profile.
#[allow(dead_code)]
pub trait CodecTlvChainPresentIfBasicStorage: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecTlvChainPresentIfBasicEntriesField> + super::codec_tlv_entry::CodecTlvEntryStorage {}

impl<S: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecTlvChainPresentIfBasicEntriesField> + super::codec_tlv_entry::CodecTlvEntryStorage> CodecTlvChainPresentIfBasicStorage for S {}

/// What `CodecTlvChainPresentIfBasicIn<Lent<'a, D>>` asks of the profile `D`: how it holds
/// the lists of `CodecTlvChainPresentIfBasic` and of the codecs it holds, since the lent
/// form borrows every byte string and text from the frame (docs/adr/0077 §7).
#[allow(dead_code)]
pub trait CodecTlvChainPresentIfBasicLentStorage: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecTlvChainPresentIfBasicEntriesField> + super::codec_tlv_entry::CodecTlvEntryLentStorage {}

impl<D: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecTlvChainPresentIfBasicEntriesField> + super::codec_tlv_entry::CodecTlvEntryLentStorage> CodecTlvChainPresentIfBasicLentStorage for D {}

/// What a decode of a frame of the lifetime `'f` asks of a storage profile
/// beside CodecTlvChainPresentIfBasicStorage: how it stores each field of that frame.
/// Where the build reads the value by its table, the profile also states
/// itself (CodecTlvChainPresentIfBasicStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecTlvChainPresentIfBasicFrom<'f>: CodecTlvChainPresentIfBasicStorage + super::codec_tlv_entry::CodecTlvEntryFrom<'f> {
    /// Read a `CodecTlvChainPresentIfBasicIn` through `cursor` in the form the build
    /// gives it: by its table, or by its printed body.
    #[doc(hidden)]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecTlvChainPresentIfBasicIn<Self>
    where
        Self: Sized;

    /// [`Self::read_by_form`] into `out`, which the read writes over.
    #[doc(hidden)]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecTlvChainPresentIfBasicIn<Self>)
    where
        Self: Sized;
}

impl<'f, S: CodecTlvChainPresentIfBasicStorage + super::codec_tlv_entry::CodecTlvEntryFrom<'f>> CodecTlvChainPresentIfBasicFrom<'f> for S {
    #[inline]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecTlvChainPresentIfBasicIn<S> {
        CodecTlvChainPresentIfBasicIn::<S>::read(cursor)
    }

    #[inline]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecTlvChainPresentIfBasicIn<S>) {
        CodecTlvChainPresentIfBasicIn::<S>::read_into(cursor, out);
    }
}

/// What a table of `CodecTlvChainPresentIfBasicIn`, or of a codec it holds, asks of a
/// storage profile beside CodecTlvChainPresentIfBasicStorage: that the profile and the
/// container of each field state their layouts (docs/adr/0180, D2). The impls
/// that read and write a value by its table ask it, and no public signature
/// does; the profile holds every codec its build keeps printed without it.
#[allow(dead_code)]
pub trait CodecTlvChainPresentIfBasicStated: CodecTlvChainPresentIfBasicStorage + ::sce_forge_runtime::table::StatedProfile + ::sce_forge_runtime::table::StatesList<CodecTlvChainPresentIfBasicEntriesField> + super::codec_tlv_entry::CodecTlvEntryStated {}

impl<S: CodecTlvChainPresentIfBasicStorage + ::sce_forge_runtime::table::StatedProfile + ::sce_forge_runtime::table::StatesList<CodecTlvChainPresentIfBasicEntriesField> + super::codec_tlv_entry::CodecTlvEntryStated> CodecTlvChainPresentIfBasicStated for S {}

/// What an encode of `CodecTlvChainPresentIfBasicIn` asks of a storage profile beside
/// CodecTlvChainPresentIfBasicStorage: that each codec it holds is written at the profile
/// too, and where the build writes the value by its table, that the profile
/// states itself (CodecTlvChainPresentIfBasicStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecTlvChainPresentIfBasicWrite: CodecTlvChainPresentIfBasicStorage + super::codec_tlv_entry::CodecTlvEntryWrite {
    /// Write `value` into `w` in the form the build gives it: by its table,
    /// or by its printed body, with the flags a parent sets where the codec
    /// has any (docs/adr/0180, D5).
    #[doc(hidden)]
    fn write_by_form<K: SceSink>(value: &CodecTlvChainPresentIfBasicIn<Self>, w: &mut K) -> Result<(), K::Error>
    where
        Self: Sized;
}

impl<S: CodecTlvChainPresentIfBasicStorage + super::codec_tlv_entry::CodecTlvEntryWrite> CodecTlvChainPresentIfBasicWrite for S {
    #[inline]
    fn write_by_form<K: SceSink>(value: &CodecTlvChainPresentIfBasicIn<S>, w: &mut K) -> Result<(), K::Error> {
        CodecTlvChainPresentIfBasicWire::write_printed(value, w)
    }
}
// `CodecTlvChainPresentIfBasicIn<S>` is the one value this codec has, at the storage
// profile `S` (docs/adr/0077 §7). `CodecTlvChainPresentIfBasic<'a>` is it on `Lent`, which
// borrows bytes and text from the frame, and `CodecTlvChainPresentIfBasicOwned<S>` names it
// at a profile that holds them.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
pub struct CodecTlvChainPresentIfBasicIn<S: CodecTlvChainPresentIfBasicStorage> {
    pub carrier: u8,
    pub entries: ::sce_forge_runtime::codec::Maybe<::sce_forge_runtime::codec::Bounded<<S as ::sce_forge_runtime::codec::HoldsList<CodecTlvChainPresentIfBasicEntriesField>>::List<CodecTlvEntryOwned<S>>, 4>>,
}

/// The eager form: bytes and text borrowed from the frame, lists held inline.
#[allow(dead_code)]
pub type CodecTlvChainPresentIfBasic<'a> = CodecTlvChainPresentIfBasicIn<::sce_forge_runtime::codec::Lent<'a>>;

/// The value at a profile that holds its bytes and text.
#[allow(dead_code)]
pub type CodecTlvChainPresentIfBasicOwned<S = ::sce_forge_runtime::codec::DefaultStorage> = CodecTlvChainPresentIfBasicIn<S>;

impl<S: CodecTlvChainPresentIfBasicStorage> Default for CodecTlvChainPresentIfBasicIn<S> {
    fn default() -> Self {
        Self {
            carrier: Default::default(),
            entries: Default::default(),
        }
    }
}

/// How the chain `entries` is read (docs/adr/0136): where it ends, and
/// how each entry is read, what it carries to the next and the kinds the
/// gates ask of it, each a part of this type, so the runtime's read of the
/// chain calls each by name.
#[allow(dead_code)]
pub struct CodecTlvChainPresentIfBasicEntriesChain;

impl ::sce_forge_runtime::codec::ChainEnds for CodecTlvChainPresentIfBasicEntriesChain {
    const END: ::sce_forge_runtime::codec::ChainEnd = ::sce_forge_runtime::codec::ChainEnd::Frame;
    const DEPTH: Option<u32> = Some(4);
}

impl<'f, S: CodecTlvChainPresentIfBasicFrom<'f>> ::sce_forge_runtime::codec::ChainRule<'f, CodecTlvEntryOwned<S>, 0> for CodecTlvChainPresentIfBasicEntriesChain {
    type Kinds = ::sce_forge_runtime::codec::NoKinds;

    #[inline]
    fn read(_r: &mut SceReader<'f>, _a: &[u8; 0]) -> CodecTlvEntryOwned<S> {
        CodecTlvEntryOwned::<S>::read(_r)
    }
}

#[allow(dead_code)]
impl<S: CodecTlvChainPresentIfBasicStorage> CodecTlvChainPresentIfBasicIn<S> {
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
    pub fn decode<'f>(cursor: &mut SceCursor<'f>) -> Result<Self, CodecError> where S: CodecTlvChainPresentIfBasicFrom<'f> {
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
    pub fn decode_into<'f>(cursor: &mut SceCursor<'f>, _out: &mut Self) -> Result<(), CodecError> where S: CodecTlvChainPresentIfBasicFrom<'f> {
        cursor.read_frame(|cursor| Self::read_into(cursor, _out))
    }

    /// Read the frame through `cursor`, the frame's reader, into `_out`: every
    /// read total, each refusal recorded in the reader and the first of them
    /// the frame's verdict, which the reader says once the frame is read
    /// (docs/adr/0128). A codec that embeds or dispatches to this one reads it
    /// through its own reader, so one frame has one verdict, and through this
    /// one function, out of line where the set reads it from two sites or more
    /// so that no site holds a copy (docs/adr/0136, docs/adr/0137).
    pub fn read_into<'f>(cursor: &mut SceReader<'f>, _out: &mut Self) where S: CodecTlvChainPresentIfBasicFrom<'f> {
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
        let carrier = {
            let raw = cursor.take_array::<1>();
            raw[0]
        };
        if (carrier & 0x01u8) != 0 {
            cursor.hold_with(|cursor| _out.entries.get_or_insert_with(::sce_forge_runtime::codec::Unfilled::unfilled).refill(|_vec| {
                ::sce_forge_runtime::codec::read_chain_into::<CodecTlvChainPresentIfBasicEntriesChain, _, 0>(cursor, _vec, [], &mut [])
            }));
        } else {
            _out.entries = Default::default();
        }
        _out.carrier = carrier;

    }

    /// [`Self::read_into`] of a value of its own: a list's entry, which the
    /// list then holds.
    pub fn read<'f>(cursor: &mut SceReader<'f>) -> Self where S: CodecTlvChainPresentIfBasicFrom<'f> {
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
    pub fn has_chain(&self) -> bool {
        (self.carrier & 0x01) != 0
    }

    pub fn set_has_chain(&mut self, v: bool) {
        if v {
            self.carrier |= 0x01;
        } else {
            self.carrier &= !0x01;
        }
    }

    /// The largest frame of this codec: no value encodes to more bytes.
    /// What `encode_to_vec` reserves, and the size of a caller-owned
    /// `SliceSink` that holds every frame.
    pub const MAX_ENCODED_BYTES: usize = 137;

    /// Encode `self` into the caller-owned sink. Every value has a frame
    /// (docs/adr/0065), so the only error is the sink's own:
    /// `CodecError::BufferOverflow` from a bounded sink when the destination
    /// has insufficient remaining capacity, and none from a sink that cannot
    /// refuse (`VecSink`, `CountSink`).
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> where S: CodecTlvChainPresentIfBasicWrite {
        CodecTlvChainPresentIfBasicWire::encode_form(self, w)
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
        pub fn encode_to_vec(&self) -> Vec<u8> where S: CodecTlvChainPresentIfBasicWrite {
            let mut _sce_v: Vec<u8> = Vec::with_capacity(Self::MAX_ENCODED_BYTES);
            let Ok(()) = self.encode(&mut VecSink::new(&mut _sce_v));
            _sce_v
        }
    }
}

// ── Form (docs/adr/0180, D5) ─────────────────────────────────────────
/// The forms of `CodecTlvChainPresentIfBasic` its printed body writes, each read through these
/// accessors and written by the form the build gives the codec. A length,
/// a count or the flag a gated field is announced by is not among them;
/// the encode computes those from what is.
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecTlvChainPresentIfBasicSource`], by filling the
/// parts ([`CodecTlvChainPresentIfBasicParts::of`]).
#[doc(hidden)]
pub trait CodecTlvChainPresentIfBasicForm: ::sce_forge_runtime::__private::Form {
    /// The `carrier` field.
    fn carrier(&self) -> u8;
    /// The `entries` field.
    fn entries(&self) -> Option<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_tlv_entry::CodecTlvEntryForm> + Clone, 4>>;

    /// Write the value into `w` by the form the build gives the codec: its
    /// printed body, or its table. A parent writes a value it holds
    /// through this, whatever form the value is in.
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error>;
}

impl<T: CodecTlvChainPresentIfBasicForm + ?Sized> CodecTlvChainPresentIfBasicForm for &T {
    fn carrier(&self) -> u8 {
        (**self).carrier()
    }
    fn entries(&self) -> Option<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_tlv_entry::CodecTlvEntryForm> + Clone, 4>> {
        (**self).entries()
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        (**self).write_form(w)
    }
}

// ── Source (ADR 0058) ────────────────────────────────────────────────
/// What a value of `CodecTlvChainPresentIfBasic` says: its presented fields, each in the type
/// its parts hold it in.
/// A consumer's type implements it, and its value reaches the encode through
/// the parts it fills ([`CodecTlvChainPresentIfBasicParts::of`]), the one way in. A length, a count or
/// the flag a gated field is announced by is not among them; the encode
/// computes those from what is.
pub trait CodecTlvChainPresentIfBasicSource {
    /// The `carrier` field.
    fn carrier(&self) -> u8;
    /// The `entries` field.
    fn entries(&self) -> Option<::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameSlice<'_, super::codec_tlv_entry::CodecTlvEntryParts<'_>>, 4>>;
}

/// A value of `CodecTlvChainPresentIfBasic` held in the types a caller already has, which the
/// encode alone reads (docs/adr/0180, D5): each list a slice of its
/// entries' parts within its bound, each body its own parts in place and
/// each byte string a run of slices. A consumer's value is read into it
/// by [`Self::of`], the one way it reaches the encode.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecTlvChainPresentIfBasicParts<'a> {
    /// The `carrier` field.
    pub carrier: u8,
    /// The `entries` field.
    pub entries: ::sce_forge_runtime::codec::Maybe<::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameSlice<'a, super::codec_tlv_entry::CodecTlvEntryParts<'a>>, 4>>,
}

impl<'a> ::sce_forge_runtime::__private::Form for CodecTlvChainPresentIfBasicParts<'a> {}

impl<'a> CodecTlvChainPresentIfBasicForm for CodecTlvChainPresentIfBasicParts<'a> {
    fn carrier(&self) -> u8 {
        self.carrier
    }
    fn entries(&self) -> Option<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_tlv_entry::CodecTlvEntryForm> + Clone, 4>> {
        self.entries.as_option().map(|_l| _l.iter())
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecTlvChainPresentIfBasicWire::write_printed(self, w)
    }
}

#[allow(dead_code)]
impl<'a> CodecTlvChainPresentIfBasicParts<'a> {
    /// The parts of what `src` says, each accessor of [`CodecTlvChainPresentIfBasicSource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecTlvChainPresentIfBasicSource + ?Sized>(src: &'a S) -> Self {
        Self {
            carrier: src.carrier(),
            entries: src.entries().into(),
        }
    }

    /// Encode the parts into the caller-owned sink: the bytes the codec's
    /// `encode` writes for the value they hold, by the form the build gives
    /// the codec.
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecTlvChainPresentIfBasicWire::encode_form(self, w)
    }
}

#[allow(dead_code)]
impl<'a> CodecTlvChainPresentIfBasicParts<'a> {
    /// The least value of `CodecTlvChainPresentIfBasic`'s parts: every number zero, every
    /// element a gate decides absent, every list, byte string and text
    /// empty, each body its own least value and the arm of the variant
    /// whose body has one (docs/adr/0180, amendment of 2026-12-13). A
    /// constant, which a writer fills a place no read reads with, as a
    /// slot of a list it stages: the build decided each fact a
    /// constructor of it would check.
    pub const VACANT: Self = Self {
        carrier: 0,
        entries: ::sce_forge_runtime::codec::Maybe::none(),
    };
}

impl<S: CodecTlvChainPresentIfBasicWrite> ::sce_forge_runtime::__private::Form for CodecTlvChainPresentIfBasicOwned<S> {}

impl<S: CodecTlvChainPresentIfBasicWrite> CodecTlvChainPresentIfBasicForm for CodecTlvChainPresentIfBasicOwned<S> {
    fn carrier(&self) -> u8 {
        self.carrier
    }
    fn entries(&self) -> Option<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_tlv_entry::CodecTlvEntryForm> + Clone, 4>> {
        self.entries.as_option().map(|_l| _l.list_iter())
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecTlvChainPresentIfBasicWire::write_printed(self, w)
    }
}

/// The codec `CodecTlvChainPresentIfBasic` itself: what writes a form of its value (its value,
/// its view or its parts, [`CodecTlvChainPresentIfBasicParts`]), holding no value and naming no
/// storage profile. A parent and every form write through it, so a
/// profile that cannot hold some field is never asked for here
/// (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecTlvChainPresentIfBasicWire;

#[allow(dead_code)]
impl CodecTlvChainPresentIfBasicWire {
    /// Encode the value `src` holds into the caller-owned sink: the bytes
    /// `CodecTlvChainPresentIfBasic::encode` writes for it. A length, a count or a gate flag is
    /// computed from what
    /// `src` holds. Every value `src` can hold has a frame, so the
    /// only error is the sink's (docs/adr/0065).
    pub fn encode_form<S: CodecTlvChainPresentIfBasicForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed(src, w)
    }

    /// [`Self::encode_form`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_printed<S: CodecTlvChainPresentIfBasicForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        let _k_entries: usize = src.entries().map_or(0, |_l| _l.len());
        let _p_carrier_has_chain_0: bool = src.entries().is_some();
        let _c_carrier: u8 = (src.carrier() & !0x1) | u8::from(_p_carrier_has_chain_0);
        w.write_u8(_c_carrier)?;
        if let Some(_v) = src.entries() {
            for _e in _v {
                super::codec_tlv_entry::CodecTlvEntryForm::write_form(&_e, w)?;
            }
        }
        Ok(())
    }

    /// The bytes [`Self::encode_form`] writes for `src`, found without
    /// writing them: the sum of the widths of its fields, each codec it
    /// holds by its own `size_of` (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    pub fn size_of<S: CodecTlvChainPresentIfBasicForm + ?Sized>(src: &S) -> usize {
        let mut _n: usize = 0;
        let _k_entries: usize = src.entries().map_or(0, |_l| _l.len());
        let _p_carrier_has_chain_0: bool = src.entries().is_some();
        let _c_carrier: u8 = (src.carrier() & !0x1) | u8::from(_p_carrier_has_chain_0);
        _n += 1;
        if let Some(_v) = src.entries() {
            for _e in _v {
                _n += super::codec_tlv_entry::CodecTlvEntryWire::size_of(&_e);
            }
        }
        _n
    }
}

impl<S: CodecTlvChainPresentIfBasicForm + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S> for CodecTlvChainPresentIfBasicWire {
    type Error<E> = E;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> where CodecError: From<K::Error> {
        <S as CodecTlvChainPresentIfBasicForm>::write_form(src, w)
    }

    #[inline]
    fn size(src: &S) -> Result<usize, Self::Error<::core::convert::Infallible>> {
        Ok(Self::size_of(src))
    }
}

#[allow(dead_code)]
impl CodecTlvChainPresentIfBasicWire {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: CodecTlvChainPresentIfBasicForm + ?Sized>(src: &S) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: CodecTlvChainPresentIfBasicForm + ?Sized>(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        <S as CodecTlvChainPresentIfBasicForm>::write_form(src, &mut sink)?;
        Ok(sink.position())
    }
}


// ── Owned projection (storage-parameterised native form) ─────────────
// `CodecTlvChainPresentIfBasic<'a>` above is a zero-copy view borrowing the decode
// buffer. Consumers that persist a decoded value beyond the buffer's
// lifetime — including the self-contained bounded-collection that stores
// elements by value — call `.try_into_owned()` for this lifetime-free
// `CodecTlvChainPresentIfBasicOwned`. The rkyv-style Archived(borrowed) ↔ native
// (owned) split, both generated from the one SCXML source (SSOT).
//
// The owned form is parameterised by a storage profile rather than fixed at
// build-configuration time: `CodecTlvChainPresentIfBasicOwned<Heap>` holds growable
// containers with the declared capacities advisory, `CodecTlvChainPresentIfBasicOwned<Inline>`
// holds every field inline at its declared capacity and never allocates, and
// both exist in the same binary. `CodecTlvChainPresentIfBasicOwned` alone is the build's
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
// `let v: CodecTlvChainPresentIfBasicOwned = CodecTlvChainPresentIfBasicOwned { .. };`
// — because the fields reach the profile through its associated container
// types, which cannot be run backwards to recover the profile from a value.
// Naming it once is also what lets each field's container infer, so no call
// site repeats a capacity. A capacity is not in this file at all except as
// what `Inline` holds: a deployment answers for the same tags from its own.

// The lent value at any profile `D` that holds its lists: what a decode of a
// frame gives where bytes and text borrow it, `CodecTlvChainPresentIfBasic<'a>` being it
// at `Inline` (docs/adr/0077 §7).
#[allow(dead_code)]
impl<'a, D> CodecTlvChainPresentIfBasicIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecTlvChainPresentIfBasicLentStorage {
    /// Deep-copy this borrowed zero-copy view into an owned, lifetime-free
    /// [`CodecTlvChainPresentIfBasicOwned`] held in the given storage profile. Call at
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
    pub fn try_into_owned_in<S: CodecTlvChainPresentIfBasicFrom<'a>>(self) -> Result<CodecTlvChainPresentIfBasicOwned<S>, CodecError> {
        Ok(CodecTlvChainPresentIfBasicOwned {
            carrier: self.carrier,
            entries: ::sce_forge_runtime::codec::try_collect_optional(self.entries, |_e| _e.try_into_owned_in::<S>())?,
        })
    }

    /// The same projection at the build's default storage profile — growable
    /// where an allocator exists, inline on the heap-free tier.
    pub fn try_into_owned(self) -> Result<CodecTlvChainPresentIfBasicOwned, CodecError> {
        self.try_into_owned_in()
    }
}

#[allow(dead_code)]
impl<S: CodecTlvChainPresentIfBasicStorage> CodecTlvChainPresentIfBasicOwned<S> {
    /// Re-borrow this owned value back into the zero-copy borrowed view —
    /// the inverse of `try_into_owned_in`. `encode` lives only on the
    /// borrowed view (the owned form is read-only), so an owned consumer
    /// reaches it via `try_as_borrowed` then `encode` / `encode_to_vec`.
    /// Each field is projected by reference — a cheap re-borrow, not a copy.
    /// Fallible: a bounded `<sce:repeat>` / `<sce:tlv-chain>` list holding
    /// more than its declared `N` raises `CodecError::TooManyElements` — the
    /// same bound decode enforces. Only a growable profile can hold such a
    /// list; on the inline profile the source is already within bounds.
    pub fn try_as_borrowed(&self) -> Result<CodecTlvChainPresentIfBasicIn<::sce_forge_runtime::codec::Lent<'_, S>>, CodecError> {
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
    pub fn try_as_borrowed_into<'o>(&'o self, _out: &mut CodecTlvChainPresentIfBasicIn<::sce_forge_runtime::codec::Lent<'o, S>>) -> Result<(), CodecError> {
        _out.carrier = self.carrier;
        match self.entries.as_option() {
            Some(_l) => _out.entries.get_or_insert_with(::sce_forge_runtime::codec::Unfilled::unfilled).refill(|_d| ::sce_forge_runtime::codec::try_project_bounded_into(_d, _l.inner(), |_e| Ok(_e.as_borrowed())))?,
            None => _out.entries = Default::default(),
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
    pub fn transcode_in<D: for<'x> CodecTlvChainPresentIfBasicFrom<'x>>(&self) -> Result<CodecTlvChainPresentIfBasicOwned<D>, CodecError> {
        self.try_as_borrowed()?.try_into_owned_in::<D>()
    }
}
