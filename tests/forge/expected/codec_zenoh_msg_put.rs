#![doc = "SCE-MAP: codec_zenoh_msg_put:65 :: _forge_body"]
// SCE-MAP: codec_zenoh_msg_put:65 :: _forge_body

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

use sce_forge_runtime::codec::{Bounded, ListView};
use super::codec_zenoh_timestamp::CodecZenohTimestampView;
use super::codec_zenoh_encoding::CodecZenohEncodingView;

// pub API: codecs are intended for cross-crate consumption (SCE_FORGE.md
// §6 codec). The kind-agnostic conformance harness only references a
// subset of fixtures, so unused-but-pub fields/methods would otherwise
// trigger dead_code on every codec build.
use super::codec_zenoh_timestamp::CodecZenohTimestampOwned;
use super::codec_zenoh_encoding::CodecZenohEncodingOwned;
use super::codec_zenoh_ext_entry::CodecZenohExtEntryOwned;
/// The field `extensions` of `CodecZenohMsgPut`, which a storage profile
/// answers for by this type.
#[allow(dead_code)]
pub struct CodecZenohMsgPutExtensionsField;

// `Inline` does not answer for `extensions`: the protocol states no bound of
// it, so it is held only by a profile whose container grows, or by a deployment
// that gives it a capacity (docs/adr/0077 §7).

/// The field `payload` of `CodecZenohMsgPut`, which a storage profile
/// answers for by this type.
#[allow(dead_code)]
pub struct CodecZenohMsgPutPayloadField;

impl ::sce_forge_runtime::codec::HoldsBytes<CodecZenohMsgPutPayloadField> for ::sce_forge_runtime::codec::Inline {
    type Bytes = ::sce_forge_runtime::codec::SceBytes<4294967295, ::sce_forge_runtime::portable::Inline>;
}


/// What `CodecZenohMsgPutIn` and the codecs it holds ask of a storage profile.
#[allow(dead_code)]
pub trait CodecZenohMsgPutStorage: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecZenohMsgPutExtensionsField> + ::sce_forge_runtime::codec::HoldsBytes<CodecZenohMsgPutPayloadField> + super::codec_zenoh_timestamp::CodecZenohTimestampStorage + super::codec_zenoh_encoding::CodecZenohEncodingStorage + super::codec_zenoh_ext_entry::CodecZenohExtEntryStorage {}

impl<S: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecZenohMsgPutExtensionsField> + ::sce_forge_runtime::codec::HoldsBytes<CodecZenohMsgPutPayloadField> + super::codec_zenoh_timestamp::CodecZenohTimestampStorage + super::codec_zenoh_encoding::CodecZenohEncodingStorage + super::codec_zenoh_ext_entry::CodecZenohExtEntryStorage> CodecZenohMsgPutStorage for S {}

/// What `CodecZenohMsgPutIn<Lent<'a, D>>` asks of the profile `D`: how it holds
/// the lists of `CodecZenohMsgPut` and of the codecs it holds, since the lent
/// form borrows every byte string and text from the frame (docs/adr/0077 §7).
#[allow(dead_code)]
pub trait CodecZenohMsgPutLentStorage: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecZenohMsgPutExtensionsField> + super::codec_zenoh_timestamp::CodecZenohTimestampLentStorage + super::codec_zenoh_encoding::CodecZenohEncodingLentStorage + super::codec_zenoh_ext_entry::CodecZenohExtEntryLentStorage {}

impl<D: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecZenohMsgPutExtensionsField> + super::codec_zenoh_timestamp::CodecZenohTimestampLentStorage + super::codec_zenoh_encoding::CodecZenohEncodingLentStorage + super::codec_zenoh_ext_entry::CodecZenohExtEntryLentStorage> CodecZenohMsgPutLentStorage for D {}

/// What a decode of a frame of the lifetime `'f` asks of a storage profile
/// beside CodecZenohMsgPutStorage: how it stores each field of that frame.
/// Where the build reads the value by its table, the profile also states
/// itself (CodecZenohMsgPutStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecZenohMsgPutFrom<'f>: CodecZenohMsgPutStorage + ::sce_forge_runtime::codec::StoresBytes<'f, CodecZenohMsgPutPayloadField> + super::codec_zenoh_timestamp::CodecZenohTimestampFrom<'f> + super::codec_zenoh_encoding::CodecZenohEncodingFrom<'f> + super::codec_zenoh_ext_entry::CodecZenohExtEntryFrom<'f> {
    /// Read a `CodecZenohMsgPutIn` through `cursor` in the form the build
    /// gives it: by its table, or by its printed body.
    #[doc(hidden)]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecZenohMsgPutIn<Self>
    where
        Self: Sized;

    /// [`Self::read_by_form`] into `out`, which the read writes over.
    #[doc(hidden)]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecZenohMsgPutIn<Self>)
    where
        Self: Sized;
}

impl<'f, S: CodecZenohMsgPutStorage + ::sce_forge_runtime::codec::StoresBytes<'f, CodecZenohMsgPutPayloadField> + super::codec_zenoh_timestamp::CodecZenohTimestampFrom<'f> + super::codec_zenoh_encoding::CodecZenohEncodingFrom<'f> + super::codec_zenoh_ext_entry::CodecZenohExtEntryFrom<'f>> CodecZenohMsgPutFrom<'f> for S {
    #[inline]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecZenohMsgPutIn<S> {
        CodecZenohMsgPutIn::<S>::read(cursor)
    }

    #[inline]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecZenohMsgPutIn<S>) {
        CodecZenohMsgPutIn::<S>::read_into(cursor, out);
    }
}

/// What a table of `CodecZenohMsgPutIn`, or of a codec it holds, asks of a
/// storage profile beside CodecZenohMsgPutStorage: that the profile and the
/// container of each field state their layouts (docs/adr/0180, D2). The impls
/// that read and write a value by its table ask it, and no public signature
/// does; the profile holds every codec its build keeps printed without it.
#[allow(dead_code)]
pub trait CodecZenohMsgPutStated: CodecZenohMsgPutStorage + ::sce_forge_runtime::table::StatedProfile + ::sce_forge_runtime::table::StatesList<CodecZenohMsgPutExtensionsField> + ::sce_forge_runtime::table::StatesBytes<CodecZenohMsgPutPayloadField> + super::codec_zenoh_timestamp::CodecZenohTimestampStated + super::codec_zenoh_encoding::CodecZenohEncodingStated + super::codec_zenoh_ext_entry::CodecZenohExtEntryStated {}

impl<S: CodecZenohMsgPutStorage + ::sce_forge_runtime::table::StatedProfile + ::sce_forge_runtime::table::StatesList<CodecZenohMsgPutExtensionsField> + ::sce_forge_runtime::table::StatesBytes<CodecZenohMsgPutPayloadField> + super::codec_zenoh_timestamp::CodecZenohTimestampStated + super::codec_zenoh_encoding::CodecZenohEncodingStated + super::codec_zenoh_ext_entry::CodecZenohExtEntryStated> CodecZenohMsgPutStated for S {}

/// What an encode of `CodecZenohMsgPutIn` asks of a storage profile beside
/// CodecZenohMsgPutStorage: that each codec it holds is written at the profile
/// too, and where the build writes the value by its table, that the profile
/// states itself (CodecZenohMsgPutStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecZenohMsgPutWrite: CodecZenohMsgPutStorage + super::codec_zenoh_timestamp::CodecZenohTimestampWrite + super::codec_zenoh_encoding::CodecZenohEncodingWrite + super::codec_zenoh_ext_entry::CodecZenohExtEntryWrite {
    /// Write `value` into `w` in the form the build gives it: by its table,
    /// or by its printed body, with the flags a parent sets where the codec
    /// has any (docs/adr/0180, D5).
    #[doc(hidden)]
    fn write_by_form<K: SceSink>(value: &CodecZenohMsgPutIn<Self>, w: &mut K) -> Result<(), K::Error>
    where
        Self: Sized;
}

impl<S: CodecZenohMsgPutStorage + super::codec_zenoh_timestamp::CodecZenohTimestampWrite + super::codec_zenoh_encoding::CodecZenohEncodingWrite + super::codec_zenoh_ext_entry::CodecZenohExtEntryWrite> CodecZenohMsgPutWrite for S {
    #[inline]
    fn write_by_form<K: SceSink>(value: &CodecZenohMsgPutIn<S>, w: &mut K) -> Result<(), K::Error> {
        CodecZenohMsgPutWire::write_printed(value, w)
    }
}
// `CodecZenohMsgPutIn<S>` is the one value this codec has, at the storage
// profile `S` (docs/adr/0077 §7). `CodecZenohMsgPut<'a>` is it on `Lent`, which
// borrows bytes and text from the frame, and `CodecZenohMsgPutOwned<S>` names it
// at a profile that holds them.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
pub struct CodecZenohMsgPutIn<S: CodecZenohMsgPutStorage> {
    pub header: u8,
    pub timestamp: ::sce_forge_runtime::codec::Maybe<CodecZenohTimestampOwned<S>>,
    pub encoding: ::sce_forge_runtime::codec::Maybe<CodecZenohEncodingOwned<S>>,
    pub extensions: ::sce_forge_runtime::codec::Maybe<::sce_forge_runtime::codec::Bounded<<S as ::sce_forge_runtime::codec::HoldsList<CodecZenohMsgPutExtensionsField>>::List<CodecZenohExtEntryOwned<S>>, { usize::MAX }, 1>>,
    pub payload_len: u64,
    pub payload: ::sce_forge_runtime::codec::Bounded<<S as ::sce_forge_runtime::codec::HoldsBytes<CodecZenohMsgPutPayloadField>>::Bytes, 4294967295>,
}

// No eager form at the default profile: `Lent<'a>` holds each list as `Inline`
// does, and `Inline` holds no list whose protocol states no bound
// (docs/adr/0077 §7). Name the eager form at a profile that holds its lists,
// `CodecZenohMsgPutIn<Lent<'a, D>>`.

/// The value at a profile that holds its bytes and text, named
/// with the profile: the build's default on the heap-free tier is `Inline`, which
/// holds no field whose protocol states no bound (docs/adr/0077 §7).
#[allow(dead_code)]
pub type CodecZenohMsgPutOwned<S> = CodecZenohMsgPutIn<S>;

impl<S: CodecZenohMsgPutStorage> Default for CodecZenohMsgPutIn<S> {
    fn default() -> Self {
        Self {
            header: 0x01u8,
            timestamp: Default::default(),
            encoding: Default::default(),
            extensions: Default::default(),
            payload_len: Default::default(),
            payload: Default::default(),
        }
    }
}

/// How the chain `extensions` is read (docs/adr/0136): where it ends, and
/// how each entry is read, what it carries to the next and the kinds the
/// gates ask of it, each a part of this type, so the runtime's read of the
/// chain calls each by name.
#[allow(dead_code)]
pub struct CodecZenohMsgPutExtensionsChain;

impl ::sce_forge_runtime::codec::ChainEnds for CodecZenohMsgPutExtensionsChain {
    const END: ::sce_forge_runtime::codec::ChainEnd = ::sce_forge_runtime::codec::ChainEnd::Flag;
    const DEPTH: Option<u32> = None;
}

impl<'f, S: CodecZenohMsgPutFrom<'f>> ::sce_forge_runtime::codec::ChainRule<'f, CodecZenohExtEntryOwned<S>, 0> for CodecZenohMsgPutExtensionsChain {
    type Kinds = ::sce_forge_runtime::codec::NoKinds;

    #[inline]
    fn read(_r: &mut SceReader<'f>, _a: &[u8; 0]) -> CodecZenohExtEntryOwned<S> {
        CodecZenohExtEntryOwned::<S>::read(_r)
    }

    fn follows(_e: &CodecZenohExtEntryOwned<S>) -> bool {
        _e.z()
    }
}

#[allow(dead_code)]
impl<S: CodecZenohMsgPutStorage> CodecZenohMsgPutIn<S> {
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
    pub fn decode<'f>(cursor: &mut SceCursor<'f>) -> Result<Self, CodecError> where S: CodecZenohMsgPutFrom<'f> {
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
    pub fn decode_into<'f>(cursor: &mut SceCursor<'f>, _out: &mut Self) -> Result<(), CodecError> where S: CodecZenohMsgPutFrom<'f> {
        cursor.read_frame(|cursor| Self::read_into(cursor, _out))
    }

    /// Read the frame through `cursor`, the frame's reader, into `_out`: every
    /// read total, each refusal recorded in the reader and the first of them
    /// the frame's verdict, which the reader says once the frame is read
    /// (docs/adr/0128). A codec that embeds or dispatches to this one reads it
    /// through its own reader, so one frame has one verdict, and through this
    /// one function, out of line where the set reads it from two sites or more
    /// so that no site holds a copy (docs/adr/0136, docs/adr/0137).
    pub fn read_into<'f>(cursor: &mut SceReader<'f>, _out: &mut Self) where S: CodecZenohMsgPutFrom<'f> {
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
        if (header & 0x20u8) != 0 {
            CodecZenohTimestampOwned::<S>::read_into(cursor, _out.timestamp.get_or_insert_with(CodecZenohTimestampOwned::<S>::default));
        } else {
            _out.timestamp = Default::default();
        }
        if (header & 0x40u8) != 0 {
            CodecZenohEncodingOwned::<S>::read_into(cursor, _out.encoding.get_or_insert_with(CodecZenohEncodingOwned::<S>::default));
        } else {
            _out.encoding = Default::default();
        }
        if (header & 0x80u8) != 0 {
            cursor.hold_with(|cursor| _out.extensions.get_or_insert_with(::sce_forge_runtime::codec::Unfilled::unfilled).refill(|_vec| {
                ::sce_forge_runtime::codec::read_chain_into::<CodecZenohMsgPutExtensionsChain, _, 0>(cursor, _vec, [], &mut [])
            }));
        } else {
            _out.extensions = Default::default();
        }
        let payload_len = cursor.read_vle_u64();
        let payload = {
            let _len = payload_len;
            if _len > 4294967295 {
                cursor.fail(CodecError::LengthOutOfRange);
            }
            let _n = cursor.settle(usize::try_from(_len).map_err(|_| CodecError::NeedMoreBytes));
            cursor.take_slice(_n)
        };
        let payload = cursor.settle(::sce_forge_runtime::codec::Bounded::new(::sce_forge_runtime::codec::FrameBytes::new(payload)).ok_or(CodecError::LengthOutOfRange));
        let payload = cursor.hold(payload.store::<S, CodecZenohMsgPutPayloadField>());
        _out.header = header;
        _out.payload_len = payload_len;
        _out.payload = payload;

    }

    /// [`Self::read_into`] of a value of its own: a list's entry, which the
    /// list then holds.
    pub fn read<'f>(cursor: &mut SceReader<'f>) -> Self where S: CodecZenohMsgPutFrom<'f> {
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
    pub fn mid(&self) -> u8 {
        self.header & 0x1F
    }

    pub fn set_mid(&mut self, v: u8) {
        self.header = (self.header & !0x1F) | (v & 0x1F);
    }

    pub fn t(&self) -> bool {
        (self.header & 0x20) != 0
    }

    pub fn set_t(&mut self, v: bool) {
        if v {
            self.header |= 0x20;
        } else {
            self.header &= !0x20;
        }
    }

    pub fn e(&self) -> bool {
        (self.header & 0x40) != 0
    }

    pub fn set_e(&mut self, v: bool) {
        if v {
            self.header |= 0x40;
        } else {
            self.header &= !0x40;
        }
    }

    pub fn z(&self) -> bool {
        (self.header & 0x80) != 0
    }

    pub fn set_z(&mut self, v: bool) {
        if v {
            self.header |= 0x80;
        } else {
            self.header &= !0x80;
        }
    }


    /// Encode `self` into the caller-owned sink. Every value has a frame
    /// (docs/adr/0065), so the only error is the sink's own:
    /// `CodecError::BufferOverflow` from a bounded sink when the destination
    /// has insufficient remaining capacity, and none from a sink that cannot
    /// refuse (`VecSink`, `CountSink`).
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> where S: CodecZenohMsgPutWrite {
        CodecZenohMsgPutWire::encode_form(self, w)
    }

    sce_forge_runtime::with_alloc! {
        /// Heap-backed convenience facade. It reserves nothing, since the
        /// codec has no largest frame or one past `u32` (docs/adr/0077 §7), and
        /// delegates to `encode` over a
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
        pub fn encode_to_vec(&self) -> Vec<u8> where S: CodecZenohMsgPutWrite {
            let mut _sce_v: Vec<u8> = Vec::new();
            let Ok(()) = self.encode(&mut VecSink::new(&mut _sce_v));
            _sce_v
        }
    }
}

// ── Form (docs/adr/0180, D5) ─────────────────────────────────────────
/// The forms of `CodecZenohMsgPut` its printed body writes, each read through these
/// accessors and written by the form the build gives the codec. A length,
/// a count or the flag a gated field is announced by is not among them;
/// the encode computes those from what is.
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecZenohMsgPutSource`], by filling the
/// parts ([`CodecZenohMsgPutParts::of`]).
#[doc(hidden)]
pub trait CodecZenohMsgPutForm: ::sce_forge_runtime::__private::Form {
    /// The `header` field.
    fn header(&self) -> u8;
    /// The `timestamp` field.
    fn timestamp(&self) -> Option<&impl super::codec_zenoh_timestamp::CodecZenohTimestampForm>;
    /// The `encoding` field.
    fn encoding(&self) -> Option<&impl super::codec_zenoh_encoding::CodecZenohEncodingForm>;
    /// The `extensions` field.
    fn extensions(&self) -> Option<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_zenoh_ext_entry::CodecZenohExtEntryForm> + Clone, { usize::MAX }, 1>>;
    /// The `payload` field.
    fn payload(&self) -> ::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::ByteRun, 4294967295>;

    /// Write the value into `w` by the form the build gives the codec: its
    /// printed body, or its table. A parent writes a value it holds
    /// through this, whatever form the value is in.
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error>;
}

impl<T: CodecZenohMsgPutForm + ?Sized> CodecZenohMsgPutForm for &T {
    fn header(&self) -> u8 {
        (**self).header()
    }
    fn timestamp(&self) -> Option<&impl super::codec_zenoh_timestamp::CodecZenohTimestampForm> {
        (**self).timestamp()
    }
    fn encoding(&self) -> Option<&impl super::codec_zenoh_encoding::CodecZenohEncodingForm> {
        (**self).encoding()
    }
    fn extensions(&self) -> Option<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_zenoh_ext_entry::CodecZenohExtEntryForm> + Clone, { usize::MAX }, 1>> {
        (**self).extensions()
    }
    fn payload(&self) -> ::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::ByteRun, 4294967295> {
        (**self).payload()
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        (**self).write_form(w)
    }
}

// ── Source (ADR 0058) ────────────────────────────────────────────────
/// What a value of `CodecZenohMsgPut` says: its presented fields, each in the type
/// its parts hold it in.
/// A consumer's type implements it, and its value reaches the encode through
/// the parts it fills ([`CodecZenohMsgPutParts::of`]), the one way in. A length, a count or
/// the flag a gated field is announced by is not among them; the encode
/// computes those from what is.
pub trait CodecZenohMsgPutSource {
    /// The `header` field.
    fn header(&self) -> u8;
    /// The `timestamp` field.
    fn timestamp(&self) -> Option<super::codec_zenoh_timestamp::CodecZenohTimestampParts<'_>>;
    /// The `encoding` field.
    fn encoding(&self) -> Option<super::codec_zenoh_encoding::CodecZenohEncodingParts<'_>>;
    /// The `extensions` field.
    fn extensions(&self) -> Option<::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameSlice<'_, super::codec_zenoh_ext_entry::CodecZenohExtEntryParts<'_>>, { usize::MAX }, 1>>;
    /// The `payload` field.
    fn payload(&self) -> ::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameRun<'_>, 4294967295>;
}

/// A value of `CodecZenohMsgPut` held in the types a caller already has, which the
/// encode alone reads (docs/adr/0180, D5): each list a slice of its
/// entries' parts within its bound, each body its own parts in place and
/// each byte string a run of slices. A consumer's value is read into it
/// by [`Self::of`], the one way it reaches the encode.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecZenohMsgPutParts<'a> {
    /// The `header` field.
    pub header: u8,
    /// The `timestamp` field.
    pub timestamp: ::sce_forge_runtime::codec::Maybe<super::codec_zenoh_timestamp::CodecZenohTimestampParts<'a>>,
    /// The `encoding` field.
    pub encoding: ::sce_forge_runtime::codec::Maybe<super::codec_zenoh_encoding::CodecZenohEncodingParts<'a>>,
    /// The `extensions` field.
    pub extensions: ::sce_forge_runtime::codec::Maybe<::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameSlice<'a, super::codec_zenoh_ext_entry::CodecZenohExtEntryParts<'a>>, { usize::MAX }, 1>>,
    /// The `payload` field.
    pub payload: ::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameRun<'a>, 4294967295>,
}

impl<'a> ::sce_forge_runtime::__private::Form for CodecZenohMsgPutParts<'a> {}

impl<'a> CodecZenohMsgPutForm for CodecZenohMsgPutParts<'a> {
    fn header(&self) -> u8 {
        self.header
    }
    fn timestamp(&self) -> Option<&impl super::codec_zenoh_timestamp::CodecZenohTimestampForm> {
        self.timestamp.as_option()
    }
    fn encoding(&self) -> Option<&impl super::codec_zenoh_encoding::CodecZenohEncodingForm> {
        self.encoding.as_option()
    }
    fn extensions(&self) -> Option<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_zenoh_ext_entry::CodecZenohExtEntryForm> + Clone, { usize::MAX }, 1>> {
        self.extensions.as_option().map(|_l| _l.iter())
    }
    fn payload(&self) -> ::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::ByteRun, 4294967295> {
        self.payload
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecZenohMsgPutWire::write_printed(self, w)
    }
}

#[allow(dead_code)]
impl<'a> CodecZenohMsgPutParts<'a> {
    /// The parts of what `src` says, each accessor of [`CodecZenohMsgPutSource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecZenohMsgPutSource + ?Sized>(src: &'a S) -> Self {
        Self {
            header: src.header(),
            timestamp: src.timestamp().into(),
            encoding: src.encoding().into(),
            extensions: src.extensions().into(),
            payload: src.payload(),
        }
    }

    /// Encode the parts into the caller-owned sink: the bytes the codec's
    /// `encode` writes for the value they hold, by the form the build gives
    /// the codec.
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecZenohMsgPutWire::encode_form(self, w)
    }
}

impl<S: CodecZenohMsgPutWrite> ::sce_forge_runtime::__private::Form for CodecZenohMsgPutOwned<S> {}

impl<S: CodecZenohMsgPutWrite> CodecZenohMsgPutForm for CodecZenohMsgPutOwned<S> {
    fn header(&self) -> u8 {
        self.header
    }
    fn timestamp(&self) -> Option<&impl super::codec_zenoh_timestamp::CodecZenohTimestampForm> {
        self.timestamp.as_option()
    }
    fn encoding(&self) -> Option<&impl super::codec_zenoh_encoding::CodecZenohEncodingForm> {
        self.encoding.as_option()
    }
    fn extensions(&self) -> Option<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_zenoh_ext_entry::CodecZenohExtEntryForm> + Clone, { usize::MAX }, 1>> {
        self.extensions.as_option().map(|_l| _l.list_iter())
    }
    fn payload(&self) -> ::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::ByteRun, 4294967295> {
        self.payload.as_bytes()
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecZenohMsgPutWire::write_printed(self, w)
    }
}

impl<'a> ::sce_forge_runtime::__private::Form for CodecZenohMsgPutView<'a> {}

impl<'a> CodecZenohMsgPutForm for CodecZenohMsgPutView<'a> {
    fn header(&self) -> u8 {
        self.header
    }
    fn timestamp(&self) -> Option<&impl super::codec_zenoh_timestamp::CodecZenohTimestampForm> {
        self.timestamp.as_option()
    }
    fn encoding(&self) -> Option<&impl super::codec_zenoh_encoding::CodecZenohEncodingForm> {
        self.encoding.as_option()
    }
    fn extensions(&self) -> Option<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_zenoh_ext_entry::CodecZenohExtEntryForm> + Clone, { usize::MAX }, 1>> {
        self.extensions.as_option().map(|_l| _l.iter())
    }
    fn payload(&self) -> ::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::ByteRun, 4294967295> {
        self.payload
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecZenohMsgPutWire::write_printed(self, w)
    }
}

/// The codec `CodecZenohMsgPut` itself: what writes a form of its value (its value,
/// its view or its parts, [`CodecZenohMsgPutParts`]), holding no value and naming no
/// storage profile. A parent and every form write through it, so a
/// profile that cannot hold some field is never asked for here
/// (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecZenohMsgPutWire;

#[allow(dead_code)]
impl CodecZenohMsgPutWire {
    /// Encode the value `src` holds into the caller-owned sink: the bytes
    /// `CodecZenohMsgPut::encode` writes for it. A length, a count or a gate flag is
    /// computed from what
    /// `src` holds. Every value `src` can hold has a frame, so the
    /// only error is the sink's (docs/adr/0065).
    pub fn encode_form<S: CodecZenohMsgPutForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed(src, w)
    }

    /// [`Self::encode_form`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_printed<S: CodecZenohMsgPutForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        let _k_extensions: usize = src.extensions().map_or(0, |_l| _l.len());
        let _p_header_t_0: bool = src.timestamp().is_some();
        let _p_header_e_0: bool = src.encoding().is_some();
        let _p_header_z_0: bool = src.extensions().is_some();
        let _n_d_payload_len_0: usize = src.payload().len();
        let _d_payload_len: u64 = ::sce_forge_runtime::codec::widen_usize(_n_d_payload_len_0);
        let _c_header: u8 = (((((src.header() & !0x20) | (u8::from(_p_header_t_0) << 5)) & !0x40) | (u8::from(_p_header_e_0) << 6)) & !0x80) | (u8::from(_p_header_z_0) << 7);
        w.write_u8(_c_header)?;
        if let Some(_v) = src.timestamp() {
            super::codec_zenoh_timestamp::CodecZenohTimestampForm::write_form(_v, w)?;
        }
        if let Some(_v) = src.encoding() {
            super::codec_zenoh_encoding::CodecZenohEncodingForm::write_form(_v, w)?;
        }
        if let Some(_v) = src.extensions() {
            for (_i, _e) in _v.enumerate() {
                super::codec_zenoh_ext_entry::CodecZenohExtEntryForm::write_form_in(&_e, w, &super::codec_zenoh_ext_entry::CodecZenohExtEntryOverrides::header_z(_i + 1 < _k_extensions))?;
            }
        }
        w.write_vle_u64(_d_payload_len)?;
        src.payload().write_to(w)?;
        Ok(())
    }

    /// The bytes [`Self::encode_form`] writes for `src`, found without
    /// writing them: the sum of the widths of its fields, each codec it
    /// holds by its own `size_of` (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    pub fn size_of<S: CodecZenohMsgPutForm + ?Sized>(src: &S) -> usize {
        let mut _n: usize = 0;
        let _k_extensions: usize = src.extensions().map_or(0, |_l| _l.len());
        let _p_header_t_0: bool = src.timestamp().is_some();
        let _p_header_e_0: bool = src.encoding().is_some();
        let _p_header_z_0: bool = src.extensions().is_some();
        let _n_d_payload_len_0: usize = src.payload().len();
        let _d_payload_len: u64 = ::sce_forge_runtime::codec::widen_usize(_n_d_payload_len_0);
        let _c_header: u8 = (((((src.header() & !0x20) | (u8::from(_p_header_t_0) << 5)) & !0x40) | (u8::from(_p_header_e_0) << 6)) & !0x80) | (u8::from(_p_header_z_0) << 7);
        _n += 1;
        if let Some(_v) = src.timestamp() {
            _n += super::codec_zenoh_timestamp::CodecZenohTimestampWire::size_of(_v);
        }
        if let Some(_v) = src.encoding() {
            _n += super::codec_zenoh_encoding::CodecZenohEncodingWire::size_of(_v);
        }
        if let Some(_v) = src.extensions() {
            for (_i, _e) in _v.enumerate() {
                _n += super::codec_zenoh_ext_entry::CodecZenohExtEntryWire::size_of_in(&_e, &super::codec_zenoh_ext_entry::CodecZenohExtEntryOverrides::header_z(_i + 1 < _k_extensions));
            }
        }
        _n += ::sce_forge_runtime::codec::vle_width(_d_payload_len, 64);
        _n += src.payload().len();
        _n
    }
}

impl<S: CodecZenohMsgPutForm + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S> for CodecZenohMsgPutWire {
    type Error<E> = E;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> where CodecError: From<K::Error> {
        <S as CodecZenohMsgPutForm>::write_form(src, w)
    }

    #[inline]
    fn size(src: &S) -> Result<usize, Self::Error<::core::convert::Infallible>> {
        Ok(Self::size_of(src))
    }
}

#[allow(dead_code)]
impl CodecZenohMsgPutWire {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: CodecZenohMsgPutForm + ?Sized>(src: &S) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: CodecZenohMsgPutForm + ?Sized>(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        <S as CodecZenohMsgPutForm>::write_form(src, &mut sink)?;
        Ok(sink.position())
    }
}


// ── View (ADR 0049) ──────────────────────────────────────────────────
/// What a read of `CodecZenohMsgPutView` asks of the hook it shows each chain entry to
/// (docs/adr/0171): a `ChainHook` of the entry of every chain the read reaches, this
/// codec's and those of every codec it reads. Every type that is all of them is one,
/// `()` among them. The view's table shows each entry it reads to the `ChainHook` of
/// the entry's type, which the trait answers (docs/adr/0180, D4).
#[allow(dead_code)]
pub trait CodecZenohMsgPutHook<'f>: ::sce_forge_runtime::codec::ChainHook<'f, super::codec_zenoh_ext_entry::CodecZenohExtEntryView<'f>> + super::codec_zenoh_timestamp::CodecZenohTimestampHook<'f> + super::codec_zenoh_encoding::CodecZenohEncodingHook<'f> + super::codec_zenoh_ext_entry::CodecZenohExtEntryHook<'f> {
    /// Whether the `ChainHook` of the type of `entry`, an entry the view's table
    /// reads, judges the entries of a chain by what it admits; `None` for an entry
    /// of a type no chain the read reaches holds.
    #[doc(hidden)]
    fn table_admits(&self, entry: &'static ::sce_forge_runtime::table::TableKey) -> Option<bool> {
        if let Some(admits) = <Self as super::codec_zenoh_timestamp::CodecZenohTimestampHook<'f>>::table_admits(self, entry) {
            return Some(admits);
        }
        if let Some(admits) = <Self as super::codec_zenoh_encoding::CodecZenohEncodingHook<'f>>::table_admits(self, entry) {
            return Some(admits);
        }
        if let Some(admits) = <Self as super::codec_zenoh_ext_entry::CodecZenohExtEntryHook<'f>>::table_admits(self, entry) {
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
        if let Some(shown) = <Self as super::codec_zenoh_timestamp::CodecZenohTimestampHook<'f>>::show_table_entry(self, site, bytes, entry) {
            return Some(shown);
        }
        if let Some(shown) = <Self as super::codec_zenoh_encoding::CodecZenohEncodingHook<'f>>::show_table_entry(self, site, bytes, entry) {
            return Some(shown);
        }
        if let Some(shown) = <Self as super::codec_zenoh_ext_entry::CodecZenohExtEntryHook<'f>>::show_table_entry(self, site, bytes, entry) {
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
        if let Some(set) = <Self as super::codec_zenoh_timestamp::CodecZenohTimestampHook<'f>>::table_admission(self, entry, site) {
            return Some(set);
        }
        if let Some(set) = <Self as super::codec_zenoh_encoding::CodecZenohEncodingHook<'f>>::table_admission(self, entry, site) {
            return Some(set);
        }
        if let Some(set) = <Self as super::codec_zenoh_ext_entry::CodecZenohExtEntryHook<'f>>::table_admission(self, entry, site) {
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
        <Self as super::codec_zenoh_timestamp::CodecZenohTimestampHook<'f>>::table_refused(self, entry, site, refused)
            || <Self as super::codec_zenoh_encoding::CodecZenohEncodingHook<'f>>::table_refused(self, entry, site, refused)
            || <Self as super::codec_zenoh_ext_entry::CodecZenohExtEntryHook<'f>>::table_refused(self, entry, site, refused)
    }
}

impl<'f, H: ?Sized> CodecZenohMsgPutHook<'f> for H where H: ::sce_forge_runtime::codec::ChainHook<'f, super::codec_zenoh_ext_entry::CodecZenohExtEntryView<'f>> + super::codec_zenoh_timestamp::CodecZenohTimestampHook<'f> + super::codec_zenoh_encoding::CodecZenohEncodingHook<'f> + super::codec_zenoh_ext_entry::CodecZenohExtEntryHook<'f> {}

/// A `CodecZenohMsgPutHook` as the hook the table of `CodecZenohMsgPutView` shows each chain entry to
/// (docs/adr/0180, D4): each entry is shown to the `ChainHook` of its type, as the
/// printed read shows it, and judged by what its chain admits where that hook reads
/// as a participant.
#[allow(dead_code)]
pub struct CodecZenohMsgPutTableHook<'h, H: ?Sized>(pub &'h mut H);

impl<'f, H: ?Sized + CodecZenohMsgPutHook<'f>> ::sce_forge_runtime::table::TableHook<'f> for CodecZenohMsgPutTableHook<'_, H> {
    fn admits(&self, entry: &'static ::sce_forge_runtime::table::TableKey) -> bool {
        <H as CodecZenohMsgPutHook<'f>>::table_admits(self.0, entry).unwrap_or(true)
    }

    fn entry(
        &mut self,
        site: ::sce_forge_runtime::codec::ChainSite,
        bytes: &'f [u8],
        entry: ::sce_forge_runtime::table::ShownEntry<'_, 'f>,
    ) -> Result<(), ::sce_forge_runtime::codec::EntryRefused> {
        <H as CodecZenohMsgPutHook<'f>>::show_table_entry(self.0, site, bytes, entry).unwrap_or(Ok(()))
    }

    fn admission(
        &self,
        entry: &'static ::sce_forge_runtime::table::TableKey,
        site: ::sce_forge_runtime::codec::ChainSite,
    ) -> &'static ::sce_forge_runtime::codec::AdmissionSet {
        <H as CodecZenohMsgPutHook<'f>>::table_admission(self.0, entry, site)
            .unwrap_or(&::sce_forge_runtime::codec::AdmissionSet::DOCUMENT)
    }

    fn refused(
        &mut self,
        entry: &'static ::sce_forge_runtime::table::TableKey,
        site: ::sce_forge_runtime::codec::ChainSite,
        refused: ::sce_forge_runtime::codec::RefusedEntry,
    ) {
        <H as CodecZenohMsgPutHook<'f>>::table_refused(self.0, entry, site, refused);
    }
}

/// How a list of `CodecZenohMsgPut` reads its entries when it carries nothing from one
/// entry to the next: one walk for every such list of every codec.
#[allow(dead_code)]
pub struct CodecZenohMsgPutWalk;

impl ::sce_forge_runtime::codec::ListWalk<0> for CodecZenohMsgPutWalk {
    type Entry<'b> = CodecZenohMsgPutView<'b>;

    #[inline(always)]
    fn read<'b>(_r: &mut SceReader<'b>, _a: &[u8; 0]) -> Self::Entry<'b> {
        CodecZenohMsgPutView::read_with(_r, &mut ())
    }

    fn advance(_e: &Self::Entry<'_>, _s: &mut [u8; 0]) {  }
}

impl<'f, H: CodecZenohMsgPutHook<'f>> ::sce_forge_runtime::codec::ListWalkWith<'f, H, 0> for CodecZenohMsgPutWalk {
    #[inline(always)]
    fn read_with(_r: &mut SceReader<'f>, _a: &[u8; 0], _h: &mut H) -> Self::Entry<'f> {
        CodecZenohMsgPutView::read_with(_r, _h)
    }
}

/// The number each carrier of `CodecZenohMsgPut` holds, by its place among its
/// fields: what the scan of a chain of it reads its rule's ranges off
/// (docs/adr/0173).
impl<'a> ::sce_forge_runtime::codec::EntryCarriers for CodecZenohMsgPutView<'a> {
    #[inline]
    fn carrier(&self, field: u8) -> u64 {
        match field {
            0 => u64::from(self.header),
            _ => 0,
        }
    }
}
// `CodecZenohMsgPutView` is what a decode of `CodecZenohMsgPut` learned, not a
// copy of what the wire repeated: a scalar, a string or a bytes field is held
// as `CodecZenohMsgPut` holds it, an embedded body or a variant arm as its
// own view, and a bounded list as the frame it was read from, how many entries
// it holds and what a walk needs to read them again (`ListView`). Its size
// depends on the number of fields and not on any `sce:max-count`, so moving
// one copies a few words however long its lists may be. `decode` refuses the
// frames `CodecZenohMsgPut::decode` refuses, with the same error: the entries
// are decoded once to check them, and a walk afterwards cannot fail.
/// The site the entries of the chain `extensions` are shown to a hook at
/// (docs/adr/0130), which a hook that tells its chains apart names rather
/// than spells (docs/adr/0199, D6).
pub const CODEC_ZENOH_MSG_PUT_EXTENSIONS_SITE: ::sce_forge_runtime::codec::ChainSite = ::sce_forge_runtime::codec::ChainSite { codec: "codec_zenoh_msg_put", field: "extensions" };

/// How `extensions` reads its entries: the walk of every list of `CodecZenohExtEntryView` that
/// carries nothing from one entry to the next.
#[allow(dead_code)]
pub type CodecZenohMsgPutExtensionsWalk = super::codec_zenoh_ext_entry::CodecZenohExtEntryWalk;

/// How a view scans the chain `extensions` (docs/adr/0173): where it ends,
/// its depth, the bits of its entry's carrier that end it and the site its
/// entries are shown to a hook at, as data the runtime's one scan reads.
static CODEC_ZENOH_MSG_PUT_EXTENSIONS_SCAN: ::sce_forge_runtime::codec::ChainScanTable = ::sce_forge_runtime::codec::ChainScanTable::new(
    CODEC_ZENOH_MSG_PUT_EXTENSIONS_SITE,
    ::sce_forge_runtime::codec::ChainTable::new(
        ::sce_forge_runtime::codec::ChainEnd::Flag,
        None,
        ::sce_forge_runtime::codec::Span::range(7, 1),
        &[],
        0,
    ),
    0,
);
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
pub struct CodecZenohMsgPutView<'a> {
    pub header: u8,
    pub timestamp: ::sce_forge_runtime::codec::Maybe<CodecZenohTimestampView<'a>>,
    pub encoding: ::sce_forge_runtime::codec::Maybe<CodecZenohEncodingView<'a>>,
    pub extensions: ::sce_forge_runtime::codec::Maybe<Bounded<ListView<'a, super::codec_zenoh_ext_entry::CodecZenohExtEntryWalk, 0>, { usize::MAX }, 1>>,
    pub payload_len: u64,
    pub payload: ::sce_forge_runtime::codec::Bytes<'a, 4294967295>,
}

impl<'a> Default for CodecZenohMsgPutView<'a> {
    fn default() -> Self {
        Self {
            header: 0x01u8,
            timestamp: Default::default(),
            encoding: Default::default(),
            extensions: Default::default(),
            payload_len: Default::default(),
            payload: Default::default(),
        }
    }
}

#[allow(dead_code)]
impl<'a> CodecZenohMsgPutView<'a> {
    /// A view with every field at its own type's [`Default`]: the destination
    /// [`Self::decode_into`] fills.
    pub fn new() -> Self {
        Self::default()
    }

    /// Decode the next frame from `cursor`: the bytes, the bounds and the
    /// errors of [`CodecZenohMsgPutIn::decode`], held as a view. On success the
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
    pub fn read_with<H: CodecZenohMsgPutHook<'a>>(cursor: &mut SceReader<'a>, _hook: &mut H) -> Self {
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
        let timestamp: Option<CodecZenohTimestampView<'a>>;
        if (header & 0x20u8) != 0 {
            timestamp = Some(CodecZenohTimestampView::read_with(cursor, _hook));
        } else {
            timestamp = Default::default();
        }
        #[allow(clippy::needless_late_init)]
        let encoding: Option<CodecZenohEncodingView<'a>>;
        if (header & 0x40u8) != 0 {
            encoding = Some(CodecZenohEncodingView::read_with(cursor, _hook));
        } else {
            encoding = Default::default();
        }
        #[allow(clippy::needless_late_init)]
        let extensions: Option<Bounded<ListView<'a, super::codec_zenoh_ext_entry::CodecZenohExtEntryWalk, 0>, { usize::MAX }, 1>>;
        if (header & 0x80u8) != 0 {
            let _rest = cursor.rest();
            let ::sce_forge_runtime::codec::ChainScanned { count: _count, .. } = ::sce_forge_runtime::codec::walk_chain_with::<super::codec_zenoh_ext_entry::CodecZenohExtEntryWalk, _, _, 0>(cursor, &CODEC_ZENOH_MSG_PUT_EXTENSIONS_SCAN, _hook, ::sce_forge_runtime::codec::ChainScan { args: [] }, None);
            extensions = cursor.settle(Bounded::new(ListView::new(_rest, _count, [])).ok_or(CodecError::TooManyElements).map(Some));
        } else {
            extensions = None;
        }
        let payload_len = cursor.read_vle_u64();
        let payload = {
            let _len = payload_len;
            if _len > 4294967295 {
                cursor.fail(CodecError::LengthOutOfRange);
            }
            let _n = cursor.settle(usize::try_from(_len).map_err(|_| CodecError::NeedMoreBytes));
            cursor.take_slice(_n)
        };
        let payload = cursor.settle(::sce_forge_runtime::codec::Bounded::new(::sce_forge_runtime::codec::FrameBytes::new(payload)).ok_or(CodecError::LengthOutOfRange));
        Self {
            header,
            timestamp: timestamp.into(),
            encoding: encoding.into(),
            extensions: extensions.into(),
            payload_len,
            payload,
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
    pub fn read_into_with<H: CodecZenohMsgPutHook<'a>>(cursor: &mut SceReader<'a>, _out: &mut Self, _hook: &mut H) {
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
        if (header & 0x20u8) != 0 {
            if let Some(_b) = _out.timestamp.as_option_mut() {
                CodecZenohTimestampView::read_into_with(cursor, _b, _hook);
            } else {
                _out.timestamp.set(CodecZenohTimestampView::read_with(cursor, _hook));
            }
        } else {
            _out.timestamp = Default::default();
        }
        if (header & 0x40u8) != 0 {
            if let Some(_b) = _out.encoding.as_option_mut() {
                CodecZenohEncodingView::read_into_with(cursor, _b, _hook);
            } else {
                _out.encoding.set(CodecZenohEncodingView::read_with(cursor, _hook));
            }
        } else {
            _out.encoding = Default::default();
        }
        #[allow(clippy::needless_late_init)]
        let extensions: Option<Bounded<ListView<'a, super::codec_zenoh_ext_entry::CodecZenohExtEntryWalk, 0>, { usize::MAX }, 1>>;
        if (header & 0x80u8) != 0 {
            let _rest = cursor.rest();
            let ::sce_forge_runtime::codec::ChainScanned { count: _count, .. } = ::sce_forge_runtime::codec::walk_chain_with::<super::codec_zenoh_ext_entry::CodecZenohExtEntryWalk, _, _, 0>(cursor, &CODEC_ZENOH_MSG_PUT_EXTENSIONS_SCAN, _hook, ::sce_forge_runtime::codec::ChainScan { args: [] }, None);
            extensions = cursor.settle(Bounded::new(ListView::new(_rest, _count, [])).ok_or(CodecError::TooManyElements).map(Some));
        } else {
            extensions = None;
        }
        let payload_len = cursor.read_vle_u64();
        let payload = {
            let _len = payload_len;
            if _len > 4294967295 {
                cursor.fail(CodecError::LengthOutOfRange);
            }
            let _n = cursor.settle(usize::try_from(_len).map_err(|_| CodecError::NeedMoreBytes));
            cursor.take_slice(_n)
        };
        let payload = cursor.settle(::sce_forge_runtime::codec::Bounded::new(::sce_forge_runtime::codec::FrameBytes::new(payload)).ok_or(CodecError::LengthOutOfRange));
        _out.header = header;
        _out.extensions = extensions.into();
        _out.payload_len = payload_len;
        _out.payload = payload;

    }

    /// [`Self::decode_into`] with each chain entry shown to `hook`
    /// ([`Self::read_into_with`]), read where `_out` stands
    /// (docs/adr/0227); the frame's verdict is the first refusal, the hook's
    /// among them.
    pub fn decode_with<H: CodecZenohMsgPutHook<'a>>(cursor: &mut SceCursor<'a>, _out: &mut Self, hook: &mut H) -> Result<(), CodecError> {
        cursor.read_frame(|cursor| Self::read_into_with(cursor, _out, hook))
    }

    /// Fill `_out`, the builder form [`CodecZenohMsgPutIn`] a sender fills and
    /// encodes, with what this view says: every field, each embedded body, the
    /// variant arm, and each list entry as the walk yields it, built in the
    /// destination where it will live. Fails only where the destination cannot
    /// hold it, which a destination of the same declared bounds does.
    // The name every view's method has (ADR 0049), which borrows because a
    // view is read, not consumed. Clippy leaves an exported method's name
    // alone; a crate that includes this module privately is asked to rename
    // it, and the one name is what lets a codec reach every view it holds.
    #[allow(clippy::wrong_self_convention)]
    pub fn into_builder<D>(&self, _out: &mut CodecZenohMsgPutIn<::sce_forge_runtime::codec::Lent<'a, D>>) -> Result<(), CodecError> where D: CodecZenohMsgPutLentStorage {
        _out.header = self.header;
        match self.timestamp.as_option() {
            Some(_b) => _b.into_builder(_out.timestamp.insert(Default::default()))?,
            None => _out.timestamp = Default::default(),
        }
        match self.encoding.as_option() {
            Some(_b) => _b.into_builder(_out.encoding.insert(Default::default()))?,
            None => _out.encoding = Default::default(),
        }
        match self.extensions.as_option() {
            Some(_l) => _out.extensions.get_or_insert_with(::sce_forge_runtime::codec::Unfilled::unfilled).refill(|_vec| {
                    for _e in _l.iter() {
                        ::sce_forge_runtime::codec::SceList::try_push(_vec, Default::default())?;
                        if let Some(_slot) = ::sce_forge_runtime::codec::SceList::last_mut(_vec) {
                            _e.into_builder(_slot)?;
                        }
                    }
                    Ok(())
                })?,
            None => _out.extensions = Default::default(),
        }
        _out.payload_len = self.payload_len;
        _out.payload = self.payload;
        Ok(())
    }


    /// Encode what this view says into the caller-owned sink: the bytes
    /// [`CodecZenohMsgPutIn::encode`] writes for the value [`Self::into_builder`]
    /// fills, written straight from the view, walking each list, without the
    /// builder. It writes the canonical wire, not the frame the view was decoded
    /// from, so a frame `decode` accepted in a form that is not canonical is
    /// not passed on as it came.
    pub fn encode<S: SceSink>(&self, w: &mut S) -> Result<(), S::Error> {
        CodecZenohMsgPutWire::encode_form(self, w)
    }

    sce_forge_runtime::with_alloc! {
        /// Heap-backed convenience facade over [`Self::encode`], which refuses no
        /// value (docs/adr/0065).
        pub fn encode_to_vec(&self) -> Vec<u8> {
            let mut _sce_v: Vec<u8> = Vec::new();
            let Ok(()) = self.encode(&mut VecSink::new(&mut _sce_v));
            _sce_v
        }
    }

    pub fn mid(&self) -> u8 {
        self.header & 0x1F
    }

    pub fn t(&self) -> bool {
        (self.header & 0x20) != 0
    }

    pub fn e(&self) -> bool {
        (self.header & 0x40) != 0
    }

    pub fn z(&self) -> bool {
        (self.header & 0x80) != 0
    }

}

// ── Owned projection (storage-parameterised native form) ─────────────
// `CodecZenohMsgPut<'a>` above is a zero-copy view borrowing the decode
// buffer. Consumers that persist a decoded value beyond the buffer's
// lifetime — including the self-contained bounded-collection that stores
// elements by value — call `.try_into_owned()` for this lifetime-free
// `CodecZenohMsgPutOwned`. The rkyv-style Archived(borrowed) ↔ native
// (owned) split, both generated from the one SCXML source (SSOT).
//
// The owned form is parameterised by a storage profile rather than fixed at
// build-configuration time: `CodecZenohMsgPutOwned<Heap>` holds growable
// containers with the declared capacities advisory, `CodecZenohMsgPutOwned<Inline>`
// holds every field inline at its declared capacity and never allocates, and
// both exist in the same binary. `CodecZenohMsgPutOwned` alone is the build's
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
// `let v: CodecZenohMsgPutOwned = CodecZenohMsgPutOwned { .. };`
// — because the fields reach the profile through its associated container
// types, which cannot be run backwards to recover the profile from a value.
// Naming it once is also what lets each field's container infer, so no call
// site repeats a capacity. A capacity is not in this file at all except as
// what `Inline` holds: a deployment answers for the same tags from its own.

// The lent value at any profile `D` that holds its lists: what a decode of a
// frame gives where bytes and text borrow it, `CodecZenohMsgPut<'a>` being it
// at `Inline` (docs/adr/0077 §7).
#[allow(dead_code)]
impl<'a, D> CodecZenohMsgPutIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecZenohMsgPutLentStorage {
    /// Deep-copy this borrowed zero-copy view into an owned, lifetime-free
    /// [`CodecZenohMsgPutOwned`] held in the given storage profile. Call at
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
    pub fn try_into_owned_in<S: CodecZenohMsgPutFrom<'a>>(self) -> Result<CodecZenohMsgPutOwned<S>, CodecError> {
        Ok(CodecZenohMsgPutOwned {
            header: self.header,
            timestamp: self.timestamp.into_option().map(|_v| _v.try_into_owned_in::<S>()).transpose()?.into(),
            encoding: self.encoding.into_option().map(|_v| _v.try_into_owned_in::<S>()).transpose()?.into(),
            extensions: ::sce_forge_runtime::codec::try_collect_optional(self.extensions, |_e| _e.try_into_owned_in::<S>())?,
            payload_len: self.payload_len,
            payload: self.payload.store::<S, CodecZenohMsgPutPayloadField>()?,
        })
    }

    // No projection at the build's default profile: on the heap-free tier
    // that is `Inline`, which holds no field whose protocol states no bound
    // (docs/adr/0077 §7). Name the profile, `try_into_owned_in::<S>()`.
}

#[allow(dead_code)]
impl<S: CodecZenohMsgPutStorage> CodecZenohMsgPutOwned<S> {
    /// Re-borrow this owned value back into the zero-copy borrowed view —
    /// the inverse of `try_into_owned_in`. `encode` lives only on the
    /// borrowed view (the owned form is read-only), so an owned consumer
    /// reaches it via `try_as_borrowed` then `encode` / `encode_to_vec`.
    /// Each field is projected by reference — a cheap re-borrow, not a copy.
    /// Fallible: a bounded `<sce:repeat>` / `<sce:tlv-chain>` list holding
    /// more than its declared `N` raises `CodecError::TooManyElements` — the
    /// same bound decode enforces. Only a growable profile can hold such a
    /// list; on the inline profile the source is already within bounds.
    pub fn try_as_borrowed(&self) -> Result<CodecZenohMsgPutIn<::sce_forge_runtime::codec::Lent<'_, S>>, CodecError> {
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
    pub fn try_as_borrowed_into<'o>(&'o self, _out: &mut CodecZenohMsgPutIn<::sce_forge_runtime::codec::Lent<'o, S>>) -> Result<(), CodecError> {
        _out.header = self.header;
        match self.timestamp.as_option() {
            Some(_v) => _v.as_borrowed_into(_out.timestamp.insert(Default::default())),
            None => _out.timestamp = Default::default(),
        }
        match self.encoding.as_option() {
            Some(_v) => _v.as_borrowed_into(_out.encoding.insert(Default::default())),
            None => _out.encoding = Default::default(),
        }
        match self.extensions.as_option() {
            Some(_l) => _out.extensions.get_or_insert_with(::sce_forge_runtime::codec::Unfilled::unfilled).refill(|_d| ::sce_forge_runtime::codec::try_project_bounded_into(_d, _l.inner(), |_e| Ok(_e.as_borrowed())))?,
            None => _out.extensions = Default::default(),
        }
        _out.payload_len = self.payload_len;
        _out.payload = self.payload.as_bytes();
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
    pub fn transcode_in<D: for<'x> CodecZenohMsgPutFrom<'x>>(&self) -> Result<CodecZenohMsgPutOwned<D>, CodecError> {
        self.try_as_borrowed()?.try_into_owned_in::<D>()
    }
}
