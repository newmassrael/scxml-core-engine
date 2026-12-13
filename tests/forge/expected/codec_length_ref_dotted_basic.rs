#![doc = "SCE-MAP: codec_length_ref_dotted_basic:27 :: _forge_body"]
// SCE-MAP: codec_length_ref_dotted_basic:27 :: _forge_body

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
/// The field `payload` of `CodecLengthRefDottedBasic`, which a storage profile
/// answers for by this type.
#[allow(dead_code)]
pub struct CodecLengthRefDottedBasicPayloadField;

impl ::sce_forge_runtime::codec::HoldsBytes<CodecLengthRefDottedBasicPayloadField> for ::sce_forge_runtime::codec::Inline {
    type Bytes = ::sce_forge_runtime::codec::SceBytes<15, ::sce_forge_runtime::portable::Inline>;
}


/// What `CodecLengthRefDottedBasicIn` and the codecs it holds ask of a storage profile.
#[allow(dead_code)]
pub trait CodecLengthRefDottedBasicStorage: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsBytes<CodecLengthRefDottedBasicPayloadField> {}

impl<S: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsBytes<CodecLengthRefDottedBasicPayloadField>> CodecLengthRefDottedBasicStorage for S {}

/// What `CodecLengthRefDottedBasicIn<Lent<'a, D>>` asks of the profile `D`: how it holds
/// the lists of `CodecLengthRefDottedBasic` and of the codecs it holds, since the lent
/// form borrows every byte string and text from the frame (docs/adr/0077 §7).
#[allow(dead_code)]
pub trait CodecLengthRefDottedBasicLentStorage: ::core::fmt::Debug + Clone + PartialEq {}

impl<D: ::core::fmt::Debug + Clone + PartialEq> CodecLengthRefDottedBasicLentStorage for D {}

/// What a decode of a frame of the lifetime `'f` asks of a storage profile
/// beside CodecLengthRefDottedBasicStorage: how it stores each field of that frame.
/// Where the build reads the value by its table, the profile also states
/// itself (CodecLengthRefDottedBasicStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecLengthRefDottedBasicFrom<'f>: CodecLengthRefDottedBasicStorage + ::sce_forge_runtime::codec::StoresBytes<'f, CodecLengthRefDottedBasicPayloadField> {
    /// Read a `CodecLengthRefDottedBasicIn` through `cursor` in the form the build
    /// gives it: by its table, or by its printed body.
    #[doc(hidden)]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecLengthRefDottedBasicIn<Self>
    where
        Self: Sized;

    /// [`Self::read_by_form`] into `out`, which the read writes over.
    #[doc(hidden)]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecLengthRefDottedBasicIn<Self>)
    where
        Self: Sized;
}

impl<'f, S: CodecLengthRefDottedBasicStorage + ::sce_forge_runtime::codec::StoresBytes<'f, CodecLengthRefDottedBasicPayloadField>> CodecLengthRefDottedBasicFrom<'f> for S {
    #[inline]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecLengthRefDottedBasicIn<S> {
        CodecLengthRefDottedBasicIn::<S>::read(cursor)
    }

    #[inline]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecLengthRefDottedBasicIn<S>) {
        CodecLengthRefDottedBasicIn::<S>::read_into(cursor, out);
    }
}

/// What a table of `CodecLengthRefDottedBasicIn`, or of a codec it holds, asks of a
/// storage profile beside CodecLengthRefDottedBasicStorage: that the profile and the
/// container of each field state their layouts (docs/adr/0180, D2). The impls
/// that read and write a value by its table ask it, and no public signature
/// does; the profile holds every codec its build keeps printed without it.
#[allow(dead_code)]
pub trait CodecLengthRefDottedBasicStated: CodecLengthRefDottedBasicStorage + ::sce_forge_runtime::table::StatedProfile + ::sce_forge_runtime::table::StatesBytes<CodecLengthRefDottedBasicPayloadField> {}

impl<S: CodecLengthRefDottedBasicStorage + ::sce_forge_runtime::table::StatedProfile + ::sce_forge_runtime::table::StatesBytes<CodecLengthRefDottedBasicPayloadField>> CodecLengthRefDottedBasicStated for S {}

/// What an encode of `CodecLengthRefDottedBasicIn` asks of a storage profile beside
/// CodecLengthRefDottedBasicStorage: that each codec it holds is written at the profile
/// too, and where the build writes the value by its table, that the profile
/// states itself (CodecLengthRefDottedBasicStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecLengthRefDottedBasicWrite: CodecLengthRefDottedBasicStorage {
    /// Write `value` into `w` in the form the build gives it: by its table,
    /// or by its printed body, with the flags a parent sets where the codec
    /// has any (docs/adr/0180, D5).
    #[doc(hidden)]
    fn write_by_form<K: SceSink>(value: &CodecLengthRefDottedBasicIn<Self>, w: &mut K) -> Result<(), K::Error>
    where
        Self: Sized;
}

impl<S: CodecLengthRefDottedBasicStorage> CodecLengthRefDottedBasicWrite for S {
    #[inline]
    fn write_by_form<K: SceSink>(value: &CodecLengthRefDottedBasicIn<S>, w: &mut K) -> Result<(), K::Error> {
        CodecLengthRefDottedBasicWire::write_printed(value, w)
    }
}
// `CodecLengthRefDottedBasicIn<S>` is the one value this codec has, at the storage
// profile `S` (docs/adr/0077 §7). `CodecLengthRefDottedBasic<'a>` is it on `Lent`, which
// borrows bytes and text from the frame, and `CodecLengthRefDottedBasicOwned<S>` names it
// at a profile that holds them.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
pub struct CodecLengthRefDottedBasicIn<S: CodecLengthRefDottedBasicStorage> {
    pub carrier: u8,
    pub payload: ::sce_forge_runtime::codec::Bounded<<S as ::sce_forge_runtime::codec::HoldsBytes<CodecLengthRefDottedBasicPayloadField>>::Bytes, 15>,
}

/// The eager form: bytes and text borrowed from the frame, lists held inline.
#[allow(dead_code)]
pub type CodecLengthRefDottedBasic<'a> = CodecLengthRefDottedBasicIn<::sce_forge_runtime::codec::Lent<'a>>;

/// The value at a profile that holds its bytes and text.
#[allow(dead_code)]
pub type CodecLengthRefDottedBasicOwned<S = ::sce_forge_runtime::codec::DefaultStorage> = CodecLengthRefDottedBasicIn<S>;

impl<S: CodecLengthRefDottedBasicStorage> Default for CodecLengthRefDottedBasicIn<S> {
    fn default() -> Self {
        Self {
            carrier: Default::default(),
            payload: Default::default(),
        }
    }
}

#[allow(dead_code)]
impl<S: CodecLengthRefDottedBasicStorage> CodecLengthRefDottedBasicIn<S> {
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
    pub fn decode<'f>(cursor: &mut SceCursor<'f>) -> Result<Self, CodecError> where S: CodecLengthRefDottedBasicFrom<'f> {
        cursor.read_frame(Self::read)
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
    pub fn decode_into<'f>(cursor: &mut SceCursor<'f>, _out: &mut Self) -> Result<(), CodecError> where S: CodecLengthRefDottedBasicFrom<'f> {
        cursor.read_frame(|cursor| Self::read_into(cursor, _out))
    }

    /// Read the frame through `cursor`, the frame's reader, as a value built
    /// once from its fields: every read total, each refusal recorded in the
    /// reader and the first of them the frame's verdict, which the reader says
    /// once the frame is read (docs/adr/0128). A codec that embeds or
    /// dispatches to this one reads it through this one function, out of line
    /// where the set reads it from two sites or more so that no site holds a
    /// copy (docs/adr/0136, docs/adr/0137).
    pub fn read<'f>(cursor: &mut SceReader<'f>) -> Self where S: CodecLengthRefDottedBasicFrom<'f> {
        // Variable-length codec. RFC §synth-5-B B3 stream-correct shape:
        // a codec without `<sce:field sce:bit-size="tail">` consumes
        // only `min_bytes + length_value` rather than the entire
        // remaining input. Codecs WITH a tail field still consume
        // to end (tail's definition forces it). The TLV chain is the
        // multi-frame consumer, so length-ref entry codecs decode
        // iterably from a shared reader without each entry eating the
        // next entry's bytes. The fixed head is at least `min_bytes`
        // bytes, zeros once the frame has failed (docs/adr/0128), so
        // its reads by constant offsets below it hold on either.
        let raw = cursor.peek_at_least::<1>();
        let _frame_len = raw.len();
        let carrier = raw[0];
        let payload = cursor.settle(raw.get(1..).and_then(|_r| _r.get(..((carrier >> 4) & 0xF) as usize)).ok_or(CodecError::NeedMoreBytes));
        let payload = cursor.settle(::sce_forge_runtime::codec::Bounded::new(::sce_forge_runtime::codec::FrameBytes::new(payload)).ok_or(CodecError::LengthOutOfRange));
        let _payload_read = payload.len();
        let payload = cursor.hold(payload.store::<S, CodecLengthRefDottedBasicPayloadField>());
        let value = Self {
            carrier,
            payload,
        };
        // Stream-correct: consume only the bytes actually decoded.
        // For each length-ref field, end = byte_off + sibling local
        // value (the sibling let-binding ran before the payload's).
        // Take the max across all length-ref fields; min_bytes is the
        // lower bound. A frame shorter than that is refused by the
        // consume, with `NeedMoreBytes`.
        let mut _consumed: usize = 1;
        {
            // The bytes read, which a field past what the profile holds does
            // not keep (docs/adr/0077 §7).
            let _end = 1usize + _payload_read;
            if _end > _consumed { _consumed = _end; }
        }
        cursor.advance(_consumed);
        value
    }

    /// [`Self::read`] into a destination the caller owns, so a codec that
    /// embeds or dispatches to this one reads it where it will live.
    pub fn read_into<'f>(cursor: &mut SceReader<'f>, _out: &mut Self) where S: CodecLengthRefDottedBasicFrom<'f> {
        *_out = Self::read(cursor);
    }

    // RFC §synth-5-B flags primitive: per-bit-range accessors over
    // the carrier field. Single-bit (width=1) reads as bool; multi-bit
    // (width>=2) reads as the smallest unsigned integer that fits the
    // range. Setters mask + shift on the way in so out-of-range
    // callers can't corrupt sibling bits. Wire layout is unchanged —
    // the carrier still occupies its declared bytes.
    pub fn hdr(&self) -> u8 {
        self.carrier & 0x0F
    }

    pub fn set_hdr(&mut self, v: u8) {
        self.carrier = (self.carrier & !0x0F) | (v & 0x0F);
    }

    pub fn payload_len(&self) -> u8 {
        (self.carrier >> 4) & 0x0F
    }

    pub fn set_payload_len(&mut self, v: u8) {
        self.carrier = (self.carrier & !0xF0) | ((v & 0x0F) << 4);
    }

    /// The largest frame of this codec: no value encodes to more bytes.
    /// What `encode_to_vec` reserves, and the size of a caller-owned
    /// `SliceSink` that holds every frame.
    pub const MAX_ENCODED_BYTES: usize = 16;

    /// Encode `self` into the caller-owned sink. Every value has a frame
    /// (docs/adr/0065), so the only error is the sink's own:
    /// `CodecError::BufferOverflow` from a bounded sink when the destination
    /// has insufficient remaining capacity, and none from a sink that cannot
    /// refuse (`VecSink`, `CountSink`).
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> where S: CodecLengthRefDottedBasicWrite {
        CodecLengthRefDottedBasicWire::encode_form(self, w)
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
        pub fn encode_to_vec(&self) -> Vec<u8> where S: CodecLengthRefDottedBasicWrite {
            let mut _sce_v: Vec<u8> = Vec::with_capacity(Self::MAX_ENCODED_BYTES);
            let Ok(()) = self.encode(&mut VecSink::new(&mut _sce_v));
            _sce_v
        }
    }
}

// ── Form (docs/adr/0180, D5) ─────────────────────────────────────────
/// The forms of `CodecLengthRefDottedBasic` its printed body writes, each read through these
/// accessors and written by the form the build gives the codec. A length,
/// a count or the flag a gated field is announced by is not among them;
/// the encode computes those from what is.
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecLengthRefDottedBasicSource`], by filling the
/// parts ([`CodecLengthRefDottedBasicParts::of`]).
#[doc(hidden)]
pub trait CodecLengthRefDottedBasicForm: ::sce_forge_runtime::__private::Form {
    /// The `carrier` field.
    fn carrier(&self) -> u8;
    /// The `payload` field.
    fn payload(&self) -> ::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::ByteRun, 15>;

    /// Write the value into `w` by the form the build gives the codec: its
    /// printed body, or its table. A parent writes a value it holds
    /// through this, whatever form the value is in.
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error>;

    /// The value read into the parts ([`CodecLengthRefDottedBasicParts`]), handed to `then`: the
    /// one form the printed body of a codec that lowers its values writes
    /// (docs/adr/0058).
    fn lowered<R>(&self, then: impl FnOnce(&CodecLengthRefDottedBasicParts<'_>) -> R) -> R;
}

impl<T: CodecLengthRefDottedBasicForm + ?Sized> CodecLengthRefDottedBasicForm for &T {
    fn carrier(&self) -> u8 {
        (**self).carrier()
    }
    fn payload(&self) -> ::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::ByteRun, 15> {
        (**self).payload()
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        (**self).write_form(w)
    }
    fn lowered<R>(&self, then: impl FnOnce(&CodecLengthRefDottedBasicParts<'_>) -> R) -> R {
        (**self).lowered(then)
    }
}

// ── Source (ADR 0058) ────────────────────────────────────────────────
/// What a value of `CodecLengthRefDottedBasic` says: its presented fields, each in the type
/// its parts hold it in.
/// A consumer's type implements it, and its value reaches the encode through
/// the parts it fills ([`CodecLengthRefDottedBasicParts::of`]), the one way in. A length, a count or
/// the flag a gated field is announced by is not among them; the encode
/// computes those from what is.
pub trait CodecLengthRefDottedBasicSource {
    /// The `carrier` field.
    fn carrier(&self) -> u8;
    /// The `payload` field.
    fn payload(&self) -> ::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameRun<'_>, 15>;
}

/// A value of `CodecLengthRefDottedBasic` held in the types a caller already has, which the
/// encode alone reads (docs/adr/0180, D5): each list a slice of its
/// entries' parts within its bound, each body its own parts in place and
/// each byte string a run of slices. A consumer's value is read into it
/// by [`Self::of`], the one way it reaches the encode.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecLengthRefDottedBasicParts<'a> {
    /// The `carrier` field.
    pub carrier: u8,
    /// The `payload` field.
    pub payload: ::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameRun<'a>, 15>,
}

impl<'a> ::sce_forge_runtime::__private::Form for CodecLengthRefDottedBasicParts<'a> {}

impl<'a> CodecLengthRefDottedBasicForm for CodecLengthRefDottedBasicParts<'a> {
    fn carrier(&self) -> u8 {
        self.carrier
    }
    fn payload(&self) -> ::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::ByteRun, 15> {
        self.payload
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecLengthRefDottedBasicWire::write_printed(self, w)
    }
    fn lowered<R>(&self, then: impl FnOnce(&CodecLengthRefDottedBasicParts<'_>) -> R) -> R {
        then(self)
    }
}

#[allow(dead_code)]
impl<'a> CodecLengthRefDottedBasicParts<'a> {
    /// The parts of what `src` says, each accessor of [`CodecLengthRefDottedBasicSource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecLengthRefDottedBasicSource + ?Sized>(src: &'a S) -> Self {
        Self {
            carrier: src.carrier(),
            payload: src.payload(),
        }
    }

    /// Encode the parts into the caller-owned sink: the bytes the codec's
    /// `encode` writes for the value they hold, by the form the build gives
    /// the codec.
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecLengthRefDottedBasicWire::encode_form(self, w)
    }
}

#[allow(dead_code)]
impl<'a> CodecLengthRefDottedBasicParts<'a> {
    /// The least value of `CodecLengthRefDottedBasic`'s parts: every number zero, every
    /// element a gate decides absent, every list, byte string and text
    /// empty, each body its own least value and the arm of the variant
    /// whose body has one (docs/adr/0180, amendment of 2026-12-13). A
    /// constant, which a writer fills a place no read reads with, as a
    /// slot of a list it stages: the build decided each fact a
    /// constructor of it would check.
    pub const VACANT: Self = Self {
        carrier: 0,
        payload: <::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameRun<'a>, 15>>::empty(),
    };
}

impl<S: CodecLengthRefDottedBasicWrite> ::sce_forge_runtime::__private::Form for CodecLengthRefDottedBasicOwned<S> {}

impl<S: CodecLengthRefDottedBasicWrite> CodecLengthRefDottedBasicForm for CodecLengthRefDottedBasicOwned<S> {
    fn carrier(&self) -> u8 {
        self.carrier
    }
    fn payload(&self) -> ::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::ByteRun, 15> {
        self.payload.as_bytes()
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecLengthRefDottedBasicWire::write_printed(self, w)
    }
    fn lowered<R>(&self, then: impl FnOnce(&CodecLengthRefDottedBasicParts<'_>) -> R) -> R {
        let _r_payload = self.payload.as_bytes();
        then(&CodecLengthRefDottedBasicParts { carrier: self.carrier, payload: ::sce_forge_runtime::codec::Bounded::lent(&_r_payload), })
    }
}

/// The codec `CodecLengthRefDottedBasic` itself: what writes a form of its value (its value,
/// its view or its parts, [`CodecLengthRefDottedBasicParts`]), holding no value and naming no
/// storage profile. A parent and every form write through it, so a
/// profile that cannot hold some field is never asked for here
/// (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecLengthRefDottedBasicWire;

#[allow(dead_code)]
impl CodecLengthRefDottedBasicWire {
    /// Encode the value `src` holds into the caller-owned sink: the bytes
    /// `CodecLengthRefDottedBasic::encode` writes for it. A length, a count or a gate flag is
    /// computed from what
    /// `src` holds. Every value `src` can hold has a frame, so the
    /// only error is the sink's (docs/adr/0065).
    pub fn encode_form<S: CodecLengthRefDottedBasicForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed(src, w)
    }

    /// [`Self::encode_form`] without the guard a parent has already made.
    /// `src` is read once into its parts, whatever form it is in, and the
    /// wire is written from that one form (`write_parts`).
    #[doc(hidden)]
    pub fn write_printed<S: CodecLengthRefDottedBasicForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        src.lowered(|_p| Self::write_parts(_p, w))
    }

    /// The wire of `src`, the one form every form of this codec is read
    /// into: one writer for each sink, however many forms are written.
    fn write_parts<K: SceSink>(src: &CodecLengthRefDottedBasicParts<'_>, w: &mut K) -> Result<(), K::Error> {
        let _n_d_carrier_payload_len_0: usize = src.payload().len();
        let _v_carrier_payload_len: u8 = _n_d_carrier_payload_len_0 as u8;
        let _c_carrier: u8 = (src.carrier() & !0xF0) | (_v_carrier_payload_len << 4);
        w.write_u8(_c_carrier)?;
        src.payload().write_to(w)?;
        Ok(())
    }

    /// The bytes [`Self::encode_form`] writes for `src`, found without
    /// writing them: the sum of the widths of its fields, each codec it
    /// holds by its own `size_of` (docs/adr/0200).
    pub fn size_of<S: CodecLengthRefDottedBasicForm + ?Sized>(src: &S) -> usize {
        src.lowered(Self::size_parts)
    }

    /// The bytes the parts writer writes for the parts `src`.
    #[allow(unused_variables, unused_assignments)]
    fn size_parts(src: &CodecLengthRefDottedBasicParts<'_>) -> usize {
        let mut _n: usize = 0;
        let _n_d_carrier_payload_len_0: usize = src.payload().len();
        let _v_carrier_payload_len: u8 = _n_d_carrier_payload_len_0 as u8;
        let _c_carrier: u8 = (src.carrier() & !0xF0) | (_v_carrier_payload_len << 4);
        _n += 1;
        _n += src.payload().len();
        _n
    }
}

impl<S: CodecLengthRefDottedBasicForm + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S> for CodecLengthRefDottedBasicWire {
    type Error<E> = E;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> where CodecError: From<K::Error> {
        <S as CodecLengthRefDottedBasicForm>::write_form(src, w)
    }

    #[inline]
    fn size(src: &S) -> Result<usize, Self::Error<::core::convert::Infallible>> {
        Ok(Self::size_of(src))
    }
}

#[allow(dead_code)]
impl CodecLengthRefDottedBasicWire {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: CodecLengthRefDottedBasicForm + ?Sized>(src: &S) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: CodecLengthRefDottedBasicForm + ?Sized>(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        <S as CodecLengthRefDottedBasicForm>::write_form(src, &mut sink)?;
        Ok(sink.position())
    }
}


// ── Owned projection (storage-parameterised native form) ─────────────
// `CodecLengthRefDottedBasic<'a>` above is a zero-copy view borrowing the decode
// buffer. Consumers that persist a decoded value beyond the buffer's
// lifetime — including the self-contained bounded-collection that stores
// elements by value — call `.try_into_owned()` for this lifetime-free
// `CodecLengthRefDottedBasicOwned`. The rkyv-style Archived(borrowed) ↔ native
// (owned) split, both generated from the one SCXML source (SSOT).
//
// The owned form is parameterised by a storage profile rather than fixed at
// build-configuration time: `CodecLengthRefDottedBasicOwned<Heap>` holds growable
// containers with the declared capacities advisory, `CodecLengthRefDottedBasicOwned<Inline>`
// holds every field inline at its declared capacity and never allocates, and
// both exist in the same binary. `CodecLengthRefDottedBasicOwned` alone is the build's
// default profile. Because the non-allocating profile is a *type*, this mirror
// carries no `alloc` gate at all — a list- or embed-bearing codec has an owned
// form on the heap-free tier too, and a heap-capable consumer can still pin a
// value to storage that is guaranteed not to allocate.
//
// `try_into_owned` is the fallible direction (one `?` per profile: on the
// growable profile the copy cannot fail, on the inline profile it enforces
// each declared bound); `as_borrowed` re-borrows any profile back
// into the single borrowed view that owns `encode`; `transcode_in` moves a
// value between profiles as a checked projection rather than a re-decode.
//
// Decoding picks the profile from the call (`try_into_owned_in::<Inline>()`).
// Hand-assembling one instead names it on the value or its binding —
// `let v: CodecLengthRefDottedBasicOwned = CodecLengthRefDottedBasicOwned { .. };`
// — because the fields reach the profile through its associated container
// types, which cannot be run backwards to recover the profile from a value.
// Naming it once is also what lets each field's container infer, so no call
// site repeats a capacity. A capacity is not in this file at all except as
// what `Inline` holds: a deployment answers for the same tags from its own.

// The lent value at any profile `D` that holds its lists: what a decode of a
// frame gives where bytes and text borrow it, `CodecLengthRefDottedBasic<'a>` being it
// at `Inline` (docs/adr/0077 §7).
#[allow(dead_code)]
impl<'a, D> CodecLengthRefDottedBasicIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecLengthRefDottedBasicLentStorage {
    /// Deep-copy this borrowed zero-copy view into an owned, lifetime-free
    /// [`CodecLengthRefDottedBasicOwned`] held in the given storage profile. Call at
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
    pub fn try_into_owned_in<S: CodecLengthRefDottedBasicFrom<'a>>(self) -> Result<CodecLengthRefDottedBasicOwned<S>, CodecError> {
        Ok(CodecLengthRefDottedBasicOwned {
            carrier: self.carrier,
            payload: self.payload.store::<S, CodecLengthRefDottedBasicPayloadField>()?,
        })
    }

    /// The same projection at the build's default storage profile — growable
    /// where an allocator exists, inline on the heap-free tier.
    pub fn try_into_owned(self) -> Result<CodecLengthRefDottedBasicOwned, CodecError> {
        self.try_into_owned_in()
    }
}

#[allow(dead_code)]
impl<S: CodecLengthRefDottedBasicStorage> CodecLengthRefDottedBasicOwned<S> {
    /// Re-borrow this owned value back into the zero-copy borrowed view —
    /// the inverse of `try_into_owned_in`. `encode` lives only on the
    /// borrowed view (the owned form is read-only), so an owned consumer
    /// reaches it via `as_borrowed` then `encode` / `encode_to_vec`.
    /// Each field is projected by reference — a cheap re-borrow, not a copy.
    pub fn as_borrowed(&self) -> CodecLengthRefDottedBasicIn<::sce_forge_runtime::codec::Lent<'_, S>> {
        let mut _out = Default::default();
        self.as_borrowed_into(&mut _out);
        _out
    }

    /// [`Self::as_borrowed`] into a destination the caller owns, each
    /// bounded list and embedded body projected in the field where it sits.
    ///
    /// A bounded list moves by copying its whole declared capacity, so a
    /// projection that returns one copies the declared maximum at every layer
    /// it passes through (the optional wrapper, the borrowed struct, the
    /// variant, the caller's binding), however few entries the list holds. A
    /// caller on a path where that shows projects into a destination it owns,
    /// then encodes from it. On `Err`, `_out` holds what was projected so far
    /// and is not to be read.
    pub fn as_borrowed_into<'o>(&'o self, _out: &mut CodecLengthRefDottedBasicIn<::sce_forge_runtime::codec::Lent<'o, S>>) {
        _out.carrier = self.carrier;
        _out.payload = self.payload.as_bytes();
        
    }

    /// Move this value to a different storage profile — growable to inline
    /// when handing it to a path that must not allocate, or inline to
    /// growable when it is leaving that path.
    ///
    /// A checked projection through the borrowed view, not a re-decode: the
    /// bytes are copied once and every destination capacity is enforced, so
    /// a value that cannot fit the target profile is rejected here rather
    /// than truncated.
    pub fn transcode_in<D: for<'x> CodecLengthRefDottedBasicFrom<'x>>(&self) -> Result<CodecLengthRefDottedBasicOwned<D>, CodecError> {
        self.as_borrowed().try_into_owned_in::<D>()
    }
}
