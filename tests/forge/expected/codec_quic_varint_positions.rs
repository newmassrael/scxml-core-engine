#![doc = "SCE-MAP: codec_quic_varint_positions:22 :: _forge_body"]
// SCE-MAP: codec_quic_varint_positions:22 :: _forge_body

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

use super::codec_repeat_elem::CodecRepeatElem;
use super::codec_variant_session_open::CodecVariantSessionOpen;
use super::codec_variant_session_close::CodecVariantSessionClose;

/// A tag `CodecQuicVarintPositions` names no arm for, which its default arm holds: a
/// value inside the 32 bits the tag is read from and outside
/// every arm's tag (docs/adr/0065 §6 R3). A default arm is written with the tag
/// it holds and read back as the default arm, so no tag it holds is refused.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct CodecQuicVarintPositionsUnknownTag(u32);

#[allow(dead_code)]
impl CodecQuicVarintPositionsUnknownTag {
    /// `tag` as a tag no arm names, or `None` when it is past the tag's bits or
    /// is an arm's.
    pub const fn new(tag: u32) -> Option<Self> {
        match tag {
            1 | 16384 => None,
            _ => Some(Self(tag)),
        }
    }

    /// The tag.
    pub const fn get(self) -> u32 {
        self.0
    }
}

impl ::sce_forge_runtime::codec::UnknownTag for CodecQuicVarintPositionsUnknownTag {
    const SPACE: ::sce_forge_runtime::codec::TagSpace =
        ::sce_forge_runtime::codec::TagSpace::new(4294967295, &[(1, 1), (16384, 16384)]);

    fn widened(self) -> u64 {
        u64::from(self.0)
    }

    fn from_admitted(tag: u64, _proof: ::sce_forge_runtime::codec::Admitted) -> Self {
        Self(tag as u32)
    }
}

// pub API: codecs are intended for cross-crate consumption (SCE_FORGE.md
// §6 codec). The kind-agnostic conformance harness only references a
// subset of fixtures, so unused-but-pub fields/methods would otherwise
// trigger dead_code on every codec build.
/// The field `payload` of `CodecQuicVarintPositions`, which a storage profile
/// answers for by this type.
#[allow(dead_code)]
pub struct CodecQuicVarintPositionsPayloadField;

impl ::sce_forge_runtime::codec::HoldsBytes<CodecQuicVarintPositionsPayloadField> for ::sce_forge_runtime::codec::Inline {
    type Bytes = ::sce_forge_runtime::codec::SceBytes<100, ::sce_forge_runtime::portable::Inline>;
}


/// The field `items` of `CodecQuicVarintPositions`, which a storage profile
/// answers for by this type.
#[allow(dead_code)]
pub struct CodecQuicVarintPositionsItemsField;

impl ::sce_forge_runtime::codec::HoldsList<CodecQuicVarintPositionsItemsField> for ::sce_forge_runtime::codec::Inline {
    type List<T> = ::sce_forge_runtime::codec::BoundedList<T, 4, ::sce_forge_runtime::portable::Inline> where T: Default + ::core::fmt::Debug + Clone + PartialEq;
}


/// What `CodecQuicVarintPositionsIn` and the codecs it holds ask of a storage profile.
#[allow(dead_code)]
pub trait CodecQuicVarintPositionsStorage: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsBytes<CodecQuicVarintPositionsPayloadField> + ::sce_forge_runtime::codec::HoldsList<CodecQuicVarintPositionsItemsField> {}

impl<S: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsBytes<CodecQuicVarintPositionsPayloadField> + ::sce_forge_runtime::codec::HoldsList<CodecQuicVarintPositionsItemsField>> CodecQuicVarintPositionsStorage for S {}

/// What `CodecQuicVarintPositionsIn<Lent<'a, D>>` asks of the profile `D`: how it holds
/// the lists of `CodecQuicVarintPositions` and of the codecs it holds, since the lent
/// form borrows every byte string and text from the frame (docs/adr/0077 §7).
#[allow(dead_code)]
pub trait CodecQuicVarintPositionsLentStorage: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecQuicVarintPositionsItemsField> {}

impl<D: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecQuicVarintPositionsItemsField>> CodecQuicVarintPositionsLentStorage for D {}

/// What a decode of a frame of the lifetime `'f` asks of a storage profile
/// beside CodecQuicVarintPositionsStorage: how it stores each field of that frame.
/// Where the build reads the value by its table, the profile also states
/// itself (CodecQuicVarintPositionsStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecQuicVarintPositionsFrom<'f>: CodecQuicVarintPositionsStorage + ::sce_forge_runtime::codec::StoresBytes<'f, CodecQuicVarintPositionsPayloadField> {
    /// Read a `CodecQuicVarintPositionsIn` through `cursor` in the form the build
    /// gives it: by its table, or by its printed body.
    #[doc(hidden)]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecQuicVarintPositionsIn<Self>
    where
        Self: Sized;

    /// [`Self::read_by_form`] into `out`, which the read writes over.
    #[doc(hidden)]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecQuicVarintPositionsIn<Self>)
    where
        Self: Sized;
}

impl<'f, S: CodecQuicVarintPositionsStorage + ::sce_forge_runtime::codec::StoresBytes<'f, CodecQuicVarintPositionsPayloadField>> CodecQuicVarintPositionsFrom<'f> for S {
    #[inline]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecQuicVarintPositionsIn<S> {
        CodecQuicVarintPositionsIn::<S>::read(cursor)
    }

    #[inline]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecQuicVarintPositionsIn<S>) {
        CodecQuicVarintPositionsIn::<S>::read_into(cursor, out);
    }
}

/// What a table of `CodecQuicVarintPositionsIn`, or of a codec it holds, asks of a
/// storage profile beside CodecQuicVarintPositionsStorage: that the profile and the
/// container of each field state their layouts (docs/adr/0180, D2). The impls
/// that read and write a value by its table ask it, and no public signature
/// does; the profile holds every codec its build keeps printed without it.
#[allow(dead_code)]
pub trait CodecQuicVarintPositionsStated: CodecQuicVarintPositionsStorage + ::sce_forge_runtime::table::StatedProfile + ::sce_forge_runtime::table::StatesBytes<CodecQuicVarintPositionsPayloadField> + ::sce_forge_runtime::table::StatesList<CodecQuicVarintPositionsItemsField> {}

impl<S: CodecQuicVarintPositionsStorage + ::sce_forge_runtime::table::StatedProfile + ::sce_forge_runtime::table::StatesBytes<CodecQuicVarintPositionsPayloadField> + ::sce_forge_runtime::table::StatesList<CodecQuicVarintPositionsItemsField>> CodecQuicVarintPositionsStated for S {}

/// What an encode of `CodecQuicVarintPositionsIn` asks of a storage profile beside
/// CodecQuicVarintPositionsStorage: that each codec it holds is written at the profile
/// too, and where the build writes the value by its table, that the profile
/// states itself (CodecQuicVarintPositionsStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecQuicVarintPositionsWrite: CodecQuicVarintPositionsStorage {
    /// Write `value` into `w` in the form the build gives it: by its table,
    /// or by its printed body, with the flags a parent sets where the codec
    /// has any (docs/adr/0180, D5).
    #[doc(hidden)]
    fn write_by_form<K: SceSink>(value: &CodecQuicVarintPositionsIn<Self>, w: &mut K) -> Result<(), CodecError>
    where
        Self: Sized,
        CodecError: From<K::Error>;
}

impl<S: CodecQuicVarintPositionsStorage> CodecQuicVarintPositionsWrite for S {
    #[inline]
    fn write_by_form<K: SceSink>(value: &CodecQuicVarintPositionsIn<S>, w: &mut K) -> Result<(), CodecError>
    where
        CodecError: From<K::Error>,
    {
        CodecQuicVarintPositionsWire::write_printed(value, w)
    }
}
// `CodecQuicVarintPositionsIn<S>` is the one value this codec has, at the storage
// profile `S` (docs/adr/0077 §7). `CodecQuicVarintPositions<'a>` is it on `Lent`, which
// borrows bytes and text from the frame, and `CodecQuicVarintPositionsOwned<S>` names it
// at a profile that holds them.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
pub struct CodecQuicVarintPositionsIn<S: CodecQuicVarintPositionsStorage> {
    pub offset: u64,
    pub payload_len: u16,
    pub payload: ::sce_forge_runtime::codec::Bounded<<S as ::sce_forge_runtime::codec::HoldsBytes<CodecQuicVarintPositionsPayloadField>>::Bytes, 100>,
    pub count: u8,
    pub items: ::sce_forge_runtime::codec::Bounded<<S as ::sce_forge_runtime::codec::HoldsList<CodecQuicVarintPositionsItemsField>>::List<CodecRepeatElem>, 4>,
    pub inner_len: u32,
    pub inner: CodecRepeatElem,
    pub kind: u32,
    pub body: CodecQuicVarintPositionsVariantIn,
}

/// The eager form: bytes and text borrowed from the frame, lists held inline.
#[allow(dead_code)]
pub type CodecQuicVarintPositions<'a> = CodecQuicVarintPositionsIn<::sce_forge_runtime::codec::Lent<'a>>;

/// The value at a profile that holds its bytes and text.
#[allow(dead_code)]
pub type CodecQuicVarintPositionsOwned<S = ::sce_forge_runtime::codec::DefaultStorage> = CodecQuicVarintPositionsIn<S>;

impl<S: CodecQuicVarintPositionsStorage> Default for CodecQuicVarintPositionsIn<S> {
    fn default() -> Self {
        Self {
            offset: Default::default(),
            payload_len: Default::default(),
            payload: Default::default(),
            count: Default::default(),
            items: Default::default(),
            inner_len: Default::default(),
            inner: Default::default(),
            kind: Default::default(),
            body: Default::default(),
        }
    }
}

// RFC §synth-5-B variant primitive: discriminated-union body for the
// codec's tag-field suffix. Each arm wraps an imported codec's decoded
// value; the optional Default arm preserves the runtime tag value
// alongside its catch-all body.
//
// Variant arms wrap distinct body codecs whose stored forms differ in
// field count and size, so the tagged union is inherently size-disparate.
// The lint's only remedy is boxing the large arm, which adds an
// indirection (and allocation) the generated decode path does not need —
// and which the non-allocating storage profile could not take at all.
// The size spread is the deliberate tagged-union trade-off.
#[allow(clippy::large_enum_variant)]
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq)]
#[repr(C, u8)]
pub enum CodecQuicVarintPositionsVariantIn {
    CodecVariantSessionOpen(CodecVariantSessionOpen) = 0,
    CodecVariantSessionClose(CodecVariantSessionClose) = 1,
    Default {
        tag: CodecQuicVarintPositionsUnknownTag,
        body: CodecVariantSessionClose,
    } = 2,
}

#[allow(dead_code)]
pub type CodecQuicVarintPositionsVariant = CodecQuicVarintPositionsVariantIn;

#[allow(dead_code)]
pub type CodecQuicVarintPositionsOwnedVariant = CodecQuicVarintPositionsVariantIn;

impl Default for CodecQuicVarintPositionsVariantIn {
    fn default() -> Self {
        // RFC variant-default-uniformity: pick the declared default
        // arm (`<sce:arm default="true"/>`) so a freshly-constructed
        // envelope round-trips byte-exactly through `encode() ->
        // decode()` — pairs with the inner codec's `<sce:flag value=>`
        // -baked `Default::default()` to close the dispatch loop.
        Self::CodecVariantSessionClose(CodecVariantSessionClose::default())
    }
}

#[allow(dead_code)]
impl<S: CodecQuicVarintPositionsStorage> CodecQuicVarintPositionsIn<S> {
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
    pub fn decode<'f>(cursor: &mut SceCursor<'f>) -> Result<Self, CodecError> where S: CodecQuicVarintPositionsFrom<'f> {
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
    pub fn decode_into<'f>(cursor: &mut SceCursor<'f>, _out: &mut Self) -> Result<(), CodecError> where S: CodecQuicVarintPositionsFrom<'f> {
        cursor.read_frame(|cursor| Self::read_into(cursor, _out))
    }

    /// Read the frame through `cursor`, the frame's reader, into `_out`: every
    /// read total, each refusal recorded in the reader and the first of them
    /// the frame's verdict, which the reader says once the frame is read
    /// (docs/adr/0128). A codec that embeds or dispatches to this one reads it
    /// through its own reader, so one frame has one verdict, and through this
    /// one function, out of line where the set reads it from two sites or more
    /// so that no site holds a copy (docs/adr/0136, docs/adr/0137).
    pub fn read_into<'f>(cursor: &mut SceReader<'f>, _out: &mut Self) where S: CodecQuicVarintPositionsFrom<'f> {
        // RFC §synth-5-B peek-byte / streaming-prefix:
        // streaming prefix decode (variable-length fields supported via
        // per-field present_if/tlv-chain/embed/repeat helpers). Peek-byte
        // mode additionally peeks the cursor's next byte for the variant
        // tag without advancing — the arm body decoder reads the peeked
        // byte as its own header byte (Zenoh response/request body MID
        // dispatch shape per network.c:347-364 + 220-235).
        let offset = cursor.read_quic_varint_u64();
        let payload_len = cursor.read_quic_varint_u16();
        let payload = {
            let _len = payload_len;
            if _len > 100 {
                cursor.fail(CodecError::LengthOutOfRange);
            }
            let _n = _len as usize;
            cursor.take_slice(_n)
        };
        let payload = cursor.settle(::sce_forge_runtime::codec::Bounded::new(::sce_forge_runtime::codec::FrameBytes::new(payload)).ok_or(CodecError::LengthOutOfRange));
        let payload = cursor.hold(payload.store::<S, CodecQuicVarintPositionsPayloadField>());
        let count = cursor.read_quic_varint_u8();
        if count > 4 {
                cursor.fail(CodecError::TooManyElements);
            }
            cursor.hold_with(|cursor| _out.items.refill(|_vec| {
            let mut _full = false;
            for _ in 0..count {
                if cursor.failed() { break; }
                let _entry = CodecRepeatElem::read(cursor);
                ::sce_forge_runtime::codec::push_keeping::<_, ::sce_forge_runtime::codec::NoKinds>(_vec, _entry, &mut _full);
            }
            if _full {
                return Err(CodecError::CapacityExceeded);
            }
            Ok(())
        }));
        let inner_len = cursor.read_quic_varint_u32();
        cursor.within(inner_len, |_inner| CodecRepeatElem::read_into(_inner, &mut _out.inner));
        let kind = cursor.read_quic_varint_u32();
        // Dispatch on the tag field; each arm reads its body codec from the
        // reader where `_out.body` holds it, so no arm body is returned up
        // through the variant wrapper (docs/adr/0049). An arm is installed,
        // holding its body's default, only where `_out.body` holds another
        // arm: a destination that holds the arm already, as one a caller
        // reads frame after frame into does, is read into as it is, every
        // field of the body written by its read (docs/adr/0128). The default
        // arm (when declared) carries the runtime tag value so encode can
        // round-trip it back onto the wire.
        match kind {
            1u32 => {
                if !matches!(_out.body, CodecQuicVarintPositionsVariantIn::CodecVariantSessionOpen(_)) {
                    _out.body = CodecQuicVarintPositionsVariantIn::CodecVariantSessionOpen(CodecVariantSessionOpen::default());
                }
                if let CodecQuicVarintPositionsVariantIn::CodecVariantSessionOpen(_b) = &mut _out.body {
                    CodecVariantSessionOpen::read_into(cursor, _b);
                }
            }
            16384u32 => {
                if !matches!(_out.body, CodecQuicVarintPositionsVariantIn::CodecVariantSessionClose(_)) {
                    _out.body = CodecQuicVarintPositionsVariantIn::CodecVariantSessionClose(CodecVariantSessionClose::default());
                }
                if let CodecQuicVarintPositionsVariantIn::CodecVariantSessionClose(_b) = &mut _out.body {
                    CodecVariantSessionClose::read_into(cursor, _b);
                }
            }
            other => {
                if let CodecQuicVarintPositionsVariantIn::Default { tag, .. } = &mut _out.body {
                    *tag = CodecQuicVarintPositionsUnknownTag(other);
                } else {
                    _out.body = CodecQuicVarintPositionsVariantIn::Default {
                        tag: CodecQuicVarintPositionsUnknownTag(other),
                        body: CodecVariantSessionClose::default(),
                    };
                }
                if let CodecQuicVarintPositionsVariantIn::Default { body: _b, .. } = &mut _out.body {
                    CodecVariantSessionClose::read_into(cursor, _b);
                }
            }
        }
        _out.offset = offset;
        _out.payload_len = payload_len;
        _out.payload = payload;
        _out.count = count;
        _out.inner_len = inner_len;
        _out.kind = kind;

    }

    /// [`Self::read_into`] of a value of its own: a list's entry, which the
    /// list then holds.
    pub fn read<'f>(cursor: &mut SceReader<'f>) -> Self where S: CodecQuicVarintPositionsFrom<'f> {
        let mut _out = Self::default();
        Self::read_into(cursor, &mut _out);
        _out
    }

    /// Worst-case encoded byte count for this codec — the upper bound
    /// against which `VecSink::new` reserves capacity in the
    /// `encode_to_vec` facade, and the natural reserve hint for
    /// caller-owned `SliceSink` allocations.
    pub const MAX_ENCODED_BYTES: usize = 132;

    /// Encode `self` into the caller-owned sink. Returns the value's refusal
    /// when the encoding cannot carry it (a length past its type, a list past
    /// its bound, a gate that disagrees with a presence; the document declares
    /// `sce:encode-may-fail`), or the sink's own error:
    /// `CodecError::BufferOverflow` from a bounded sink when the destination
    /// has insufficient remaining capacity.
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), CodecError> where CodecError: From<K::Error>, S: CodecQuicVarintPositionsWrite {
        CodecQuicVarintPositionsWire::encode_form(self, w)
    }

    sce_forge_runtime::with_alloc! {
        /// Heap-backed convenience facade. Pre-reserves
        /// `MAX_ENCODED_BYTES` so the worst-case write path performs at
        /// most one allocation, then delegates to `encode` over a
        /// `VecSink`. Returns the freshly-encoded byte vector, or the error
        /// `encode` refuses a value with: one the encoding cannot carry (a
        /// length past its type, a list past its bound) or one a gate
        /// disagrees with. Callers targeting zero-alloc hot paths should call
        /// `encode` directly against a caller-owned sink.
        ///
        /// Present exactly where `sce-forge-runtime` is built with its `alloc`
        /// feature, as `VecSink` is: the runtime's `with_alloc!` reads that
        /// choice, so the crate that includes this unit declares nothing for it
        /// (docs/adr/0053, amendment of 2026-12-07). `no_std` builds without
        /// `alloc` see only the sink-based primary `encode`.
        pub fn encode_to_vec(&self) -> Result<Vec<u8>, CodecError> where S: CodecQuicVarintPositionsWrite {
            let mut _sce_v: Vec<u8> = Vec::with_capacity(Self::MAX_ENCODED_BYTES);
            let mut _sce_sink = VecSink::new(&mut _sce_v);
            self.encode(&mut _sce_sink)?;
            Ok(_sce_v)
        }
    }
}

/// The arm of `CodecQuicVarintPositions`'s variant a value holds, each arm's body as the
/// source it says. The tag is not among them: `CodecQuicVarintPositions` derives it from
/// the arm, as it derives a length, and a default arm presents the tag
/// it could not name.
// A default arm's tag is read by the codec that embeds this one and
// derives its own carrier bits from the arm, which not every build uses.
#[allow(dead_code)]
pub enum CodecQuicVarintPositionsVariantForm<'s, A0: ?Sized, A1: ?Sized, D: ?Sized> {
    CodecVariantSessionOpen(&'s A0),
    CodecVariantSessionClose(&'s A1),
    Default { tag: CodecQuicVarintPositionsUnknownTag, body: &'s D },
}

impl<'s, A0: ?Sized, A1: ?Sized, D: ?Sized> CodecQuicVarintPositionsVariantForm<'s, A0, A1, D> {
    /// The tag of the arm this is: the value the document gives a known
    /// arm, and the tag a default arm holds. It is the tag the encode
    /// writes, or the one a caller hands the decode for a variant whose
    /// wire form carries none.
    pub fn tag(&self) -> u32 {
        match self {
            Self::CodecVariantSessionOpen(_) => 1,
            Self::CodecVariantSessionClose(_) => 16384,
            Self::Default { tag, .. } => tag.get(),
        }
    }
}

// ── Form (docs/adr/0180, D5) ─────────────────────────────────────────
/// What a form of `CodecQuicVarintPositions` says beside the arm of its variant: its presented
/// fields, which the entry of an arm (`CodecQuicVarintPositionsWire::encode_{arm}`) reads
/// apart from the arm's body (docs/adr/0171).
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecQuicVarintPositionsSource`], by filling the
/// parts ([`CodecQuicVarintPositionsParts::of`]).
#[doc(hidden)]
pub trait CodecQuicVarintPositionsEnvelopeForm: ::sce_forge_runtime::__private::Form {
    /// The `offset` field.
    fn offset(&self) -> u64;
    /// The `payload` field.
    fn payload(&self) -> ::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::ByteRun, 100>;
    /// The `items` field.
    fn items(&self) -> ::sce_forge_runtime::codec::BoundedIter<impl Iterator<Item = impl super::codec_repeat_elem::CodecRepeatElemForm> + Clone, 4>;
    /// The `inner` field.
    fn inner(&self) -> &impl super::codec_repeat_elem::CodecRepeatElemForm;
}

/// The forms of `CodecQuicVarintPositions` its printed body writes: their fields
/// ([`CodecQuicVarintPositionsEnvelopeForm`]) and the arm of the variant each holds, written by the
/// form the build gives the codec.
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecQuicVarintPositionsSource`], by filling the
/// parts ([`CodecQuicVarintPositionsParts::of`]).
#[doc(hidden)]
pub trait CodecQuicVarintPositionsForm: CodecQuicVarintPositionsEnvelopeForm {
    /// The arm of the variant this value holds.
    fn body(&self) -> CodecQuicVarintPositionsVariantForm<'_, impl super::codec_variant_session_open::CodecVariantSessionOpenForm, impl super::codec_variant_session_close::CodecVariantSessionCloseForm, impl super::codec_variant_session_close::CodecVariantSessionCloseForm>;

    /// Write the value into `w` by the form the build gives the codec: its
    /// printed body, or its table. A parent writes a value it holds
    /// through this, whatever form the value is in.
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), CodecError> where CodecError: From<K::Error>;
}

impl<T: CodecQuicVarintPositionsEnvelopeForm + ?Sized> CodecQuicVarintPositionsEnvelopeForm for &T {
    fn offset(&self) -> u64 {
        (**self).offset()
    }
    fn payload(&self) -> ::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::ByteRun, 100> {
        (**self).payload()
    }
    fn items(&self) -> ::sce_forge_runtime::codec::BoundedIter<impl Iterator<Item = impl super::codec_repeat_elem::CodecRepeatElemForm> + Clone, 4> {
        (**self).items()
    }
    fn inner(&self) -> &impl super::codec_repeat_elem::CodecRepeatElemForm {
        (**self).inner()
    }
}

impl<T: CodecQuicVarintPositionsForm + ?Sized> CodecQuicVarintPositionsForm for &T {
    fn body(&self) -> CodecQuicVarintPositionsVariantForm<'_, impl super::codec_variant_session_open::CodecVariantSessionOpenForm, impl super::codec_variant_session_close::CodecVariantSessionCloseForm, impl super::codec_variant_session_close::CodecVariantSessionCloseForm> {
        (**self).body()
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), CodecError> where CodecError: From<K::Error> {
        (**self).write_form(w)
    }
}

// ── Source (ADR 0058) ────────────────────────────────────────────────
/// What a value of `CodecQuicVarintPositions` says beside the arm of its variant: its presented
/// fields, each in the type its parts hold it in.
/// A consumer's type implements it, and its value reaches the encode through
/// the parts it fills ([`CodecQuicVarintPositionsParts::of`]), the one way in. A length, a count or
/// the flag a gated field is announced by is not among them; the encode
/// computes those from what is.
pub trait CodecQuicVarintPositionsEnvelopeSource {
    /// The `offset` field.
    fn offset(&self) -> u64;
    /// The `payload` field.
    fn payload(&self) -> ::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameRun<'_>, 100>;
    /// The `items` field.
    fn items(&self) -> ::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameSlice<'_, super::codec_repeat_elem::CodecRepeatElemParts>, 4>;
    /// The `inner` field.
    fn inner(&self) -> super::codec_repeat_elem::CodecRepeatElemParts;
}

/// What a value of `CodecQuicVarintPositions` says: its presented fields ([`CodecQuicVarintPositionsEnvelopeSource`]) and
/// the arm of its variant it holds, as its parts hold it.
pub trait CodecQuicVarintPositionsSource: CodecQuicVarintPositionsEnvelopeSource {
    /// The arm of the variant this value holds.
    fn body(&self) -> CodecQuicVarintPositionsPartsBody;
}

/// The arm of `CodecQuicVarintPositions`'s variant that [`CodecQuicVarintPositionsParts`] holds, its body in place.
// The arms hold bodies of different sizes in place, as the value's enum
// does, which a table reads by its layout.
#[allow(dead_code, clippy::large_enum_variant)]
#[repr(C, u8)]
#[derive(Debug, Clone)]
pub enum CodecQuicVarintPositionsPartsBody {
    CodecVariantSessionOpen(super::codec_variant_session_open::CodecVariantSessionOpenParts) = 0,
    CodecVariantSessionClose(super::codec_variant_session_close::CodecVariantSessionCloseParts) = 1,
    /// The tag the grammar could not name, and the body it holds.
    Default { tag: CodecQuicVarintPositionsUnknownTag, body: super::codec_variant_session_close::CodecVariantSessionCloseParts } = 2,
}

/// A value of `CodecQuicVarintPositions` held in the types a caller already has, which the
/// encode alone reads (docs/adr/0180, D5): each list a slice of its
/// entries' parts within its bound, each body its own parts in place and
/// each byte string a run of slices. A consumer's value is read into it
/// by [`Self::of`], the one way it reaches the encode.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecQuicVarintPositionsParts<'a> {
    /// The `offset` field.
    pub offset: u64,
    /// The `payload` field.
    pub payload: ::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameRun<'a>, 100>,
    /// The `items` field.
    pub items: ::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameSlice<'a, super::codec_repeat_elem::CodecRepeatElemParts>, 4>,
    /// The `inner` field.
    pub inner: super::codec_repeat_elem::CodecRepeatElemParts,
    /// The arm of the variant this value holds.
    pub body: CodecQuicVarintPositionsPartsBody,
}

/// The fields of [`CodecQuicVarintPositionsParts`] beside the arm of the variant, in the same
/// types: what the entry of an arm is handed with that arm's body
/// (docs/adr/0171).
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecQuicVarintPositionsEnvelopeParts<'a> {
    /// The `offset` field.
    pub offset: u64,
    /// The `payload` field.
    pub payload: ::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameRun<'a>, 100>,
    /// The `items` field.
    pub items: ::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameSlice<'a, super::codec_repeat_elem::CodecRepeatElemParts>, 4>,
    /// The `inner` field.
    pub inner: super::codec_repeat_elem::CodecRepeatElemParts,
}

impl<'a> ::sce_forge_runtime::__private::Form for CodecQuicVarintPositionsParts<'a> {}

impl<'a> ::sce_forge_runtime::__private::Form for CodecQuicVarintPositionsEnvelopeParts<'a> {}

impl<'a> CodecQuicVarintPositionsEnvelopeForm for CodecQuicVarintPositionsParts<'a> {
    fn offset(&self) -> u64 {
        self.offset
    }
    fn payload(&self) -> ::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::ByteRun, 100> {
        self.payload
    }
    fn items(&self) -> ::sce_forge_runtime::codec::BoundedIter<impl Iterator<Item = impl super::codec_repeat_elem::CodecRepeatElemForm> + Clone, 4> {
        self.items.iter()
    }
    fn inner(&self) -> &impl super::codec_repeat_elem::CodecRepeatElemForm {
        &self.inner
    }
}

impl<'a> CodecQuicVarintPositionsForm for CodecQuicVarintPositionsParts<'a> {
    fn body(&self) -> CodecQuicVarintPositionsVariantForm<'_, impl super::codec_variant_session_open::CodecVariantSessionOpenForm, impl super::codec_variant_session_close::CodecVariantSessionCloseForm, impl super::codec_variant_session_close::CodecVariantSessionCloseForm> {
        match &self.body {
            CodecQuicVarintPositionsPartsBody::CodecVariantSessionOpen(_b) => CodecQuicVarintPositionsVariantForm::CodecVariantSessionOpen(_b),
            CodecQuicVarintPositionsPartsBody::CodecVariantSessionClose(_b) => CodecQuicVarintPositionsVariantForm::CodecVariantSessionClose(_b),
            CodecQuicVarintPositionsPartsBody::Default { tag, body } => CodecQuicVarintPositionsVariantForm::Default { tag: *tag, body },
        }
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), CodecError> where CodecError: From<K::Error> {
        CodecQuicVarintPositionsWire::write_printed(self, w)
    }
}

impl<'a> CodecQuicVarintPositionsEnvelopeForm for CodecQuicVarintPositionsEnvelopeParts<'a> {
    fn offset(&self) -> u64 {
        self.offset
    }
    fn payload(&self) -> ::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::ByteRun, 100> {
        self.payload
    }
    fn items(&self) -> ::sce_forge_runtime::codec::BoundedIter<impl Iterator<Item = impl super::codec_repeat_elem::CodecRepeatElemForm> + Clone, 4> {
        self.items.iter()
    }
    fn inner(&self) -> &impl super::codec_repeat_elem::CodecRepeatElemForm {
        &self.inner
    }
}

#[allow(dead_code)]
impl<'a> CodecQuicVarintPositionsParts<'a> {
    /// The parts of what `src` says, each accessor of [`CodecQuicVarintPositionsSource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecQuicVarintPositionsSource + ?Sized>(src: &'a S) -> Self {
        Self {
            offset: src.offset(),
            payload: src.payload(),
            items: src.items(),
            inner: src.inner(),
            body: src.body(),
        }
    }

    /// Encode the parts into the caller-owned sink: the bytes the codec's
    /// `encode` writes for the value they hold, by the form the build gives
    /// the codec.
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), CodecError> where CodecError: From<K::Error> {
        CodecQuicVarintPositionsWire::encode_form(self, w)
    }
}

#[allow(dead_code)]
impl<'a> CodecQuicVarintPositionsEnvelopeParts<'a> {
    /// The parts of what `src` says, each accessor of [`CodecQuicVarintPositionsEnvelopeSource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecQuicVarintPositionsEnvelopeSource + ?Sized>(src: &'a S) -> Self {
        Self {
            offset: src.offset(),
            payload: src.payload(),
            items: src.items(),
            inner: src.inner(),
        }
    }
}

impl<S: CodecQuicVarintPositionsWrite> ::sce_forge_runtime::__private::Form for CodecQuicVarintPositionsOwned<S> {}

impl<S: CodecQuicVarintPositionsWrite> CodecQuicVarintPositionsEnvelopeForm for CodecQuicVarintPositionsOwned<S> {
    fn offset(&self) -> u64 {
        self.offset
    }
    fn payload(&self) -> ::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::ByteRun, 100> {
        self.payload.as_bytes()
    }
    fn items(&self) -> ::sce_forge_runtime::codec::BoundedIter<impl Iterator<Item = impl super::codec_repeat_elem::CodecRepeatElemForm> + Clone, 4> {
        self.items.list_iter()
    }
    fn inner(&self) -> &impl super::codec_repeat_elem::CodecRepeatElemForm {
        &self.inner
    }
}

impl<S: CodecQuicVarintPositionsWrite> CodecQuicVarintPositionsForm for CodecQuicVarintPositionsOwned<S> {
    fn body(&self) -> CodecQuicVarintPositionsVariantForm<'_, impl super::codec_variant_session_open::CodecVariantSessionOpenForm, impl super::codec_variant_session_close::CodecVariantSessionCloseForm, impl super::codec_variant_session_close::CodecVariantSessionCloseForm> {
        match &self.body {
            CodecQuicVarintPositionsOwnedVariant::CodecVariantSessionOpen(_b) => CodecQuicVarintPositionsVariantForm::CodecVariantSessionOpen(_b),
            CodecQuicVarintPositionsOwnedVariant::CodecVariantSessionClose(_b) => CodecQuicVarintPositionsVariantForm::CodecVariantSessionClose(_b),
            CodecQuicVarintPositionsOwnedVariant::Default { tag, body } => CodecQuicVarintPositionsVariantForm::Default { tag: *tag, body },
        }
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), CodecError> where CodecError: From<K::Error> {
        CodecQuicVarintPositionsWire::write_printed(self, w)
    }
}

/// The codec `CodecQuicVarintPositions` itself: what writes a form of its value (its value,
/// its view or its parts, [`CodecQuicVarintPositionsParts`]), holding no value and naming no
/// storage profile. A parent and every form write through it, so a
/// profile that cannot hold some field is never asked for here
/// (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecQuicVarintPositionsWire;

#[allow(dead_code)]
impl CodecQuicVarintPositionsWire {
    /// Encode the value `src` holds into the caller-owned sink: the bytes
    /// `CodecQuicVarintPositions::encode` writes for it. A length, a count or a gate flag is
    /// computed from what
    /// `src` holds, and a value the encoding cannot carry is refused
    /// before the first byte is written.
    pub fn encode_form<S: CodecQuicVarintPositionsForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), CodecError> where CodecError: From<K::Error> {
        Self::write_printed(src, w)
    }

    /// The tag of the arm `src` holds ([`CodecQuicVarintPositionsVariantForm::tag`]).
    pub fn tag_of<S: CodecQuicVarintPositionsForm + ?Sized>(src: &S) -> u32 {
        src.body().tag()
    }

    /// [`Self::encode_form`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_printed<S: CodecQuicVarintPositionsForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), CodecError> where CodecError: From<K::Error> {
        let _k_items: usize = src.items().len();
        let _n_d_payload_len_0: usize = src.payload().len();
        let _d_payload_len: u16 = _n_d_payload_len_0 as u16;
        let _d_count: u8 = _k_items as u8;
        let _s_inner: usize = {
            let _v = src.inner();
            super::codec_repeat_elem::CodecRepeatElemWire::size_of(_v)
        };
        let _d_inner_len: u32 = u32::try_from(_s_inner).map_err(|_| CodecError::LengthOutOfRange)?;
        let _d_kind: u32 = src.body().tag();
        if src.offset() > ::sce_forge_runtime::codec::QUIC_VARINT_MAX {
            return Err(CodecError::VleWidthOverflow);
        }
        w.write_quic_varint_u64(src.offset())?;
        w.write_quic_varint_u16(_d_payload_len)?;
        src.payload().write_to(w)?;
        w.write_quic_varint_u8(_d_count)?;
        for _e in src.items() {
            super::codec_repeat_elem::CodecRepeatElemForm::write_form(&_e, w)?;
        }
        w.write_quic_varint_u32(_d_inner_len)?;
        super::codec_repeat_elem::CodecRepeatElemForm::write_form(src.inner(), w)?;
        w.write_quic_varint_u32(_d_kind)?;
        match src.body() {
            CodecQuicVarintPositionsVariantForm::CodecVariantSessionOpen(_b) => super::codec_variant_session_open::CodecVariantSessionOpenForm::write_form(_b, w)?,
            CodecQuicVarintPositionsVariantForm::CodecVariantSessionClose(_b) => super::codec_variant_session_close::CodecVariantSessionCloseForm::write_form(_b, w)?,
            CodecQuicVarintPositionsVariantForm::Default { body: _b, .. } => super::codec_variant_session_close::CodecVariantSessionCloseForm::write_form(_b, w)?,
        }
        Ok(())
    }

    /// The bytes [`Self::encode_form`] writes for `src`, found without
    /// writing them: the sum of the widths of its fields, each codec it
    /// holds by its own `size_of` (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    pub fn size_of<S: CodecQuicVarintPositionsForm + ?Sized>(src: &S) -> Result<usize, CodecError> {
        let mut _n: usize = 0;
        let _k_items: usize = src.items().len();
        let _n_d_payload_len_0: usize = src.payload().len();
        let _d_payload_len: u16 = _n_d_payload_len_0 as u16;
        let _d_count: u8 = _k_items as u8;
        let _s_inner: usize = {
            let _v = src.inner();
            super::codec_repeat_elem::CodecRepeatElemWire::size_of(_v)
        };
        let _d_inner_len: u32 = u32::try_from(_s_inner).map_err(|_| CodecError::LengthOutOfRange)?;
        let _d_kind: u32 = src.body().tag();
        if src.offset() > ::sce_forge_runtime::codec::QUIC_VARINT_MAX {
            return Err(CodecError::VleWidthOverflow);
        }
        _n += ::sce_forge_runtime::codec::quic_varint_len(src.offset());
        _n += ::sce_forge_runtime::codec::quic_varint_len(u64::from(_d_payload_len));
        _n += src.payload().len();
        _n += ::sce_forge_runtime::codec::quic_varint_len(u64::from(_d_count));
        for _e in src.items() {
            _n += super::codec_repeat_elem::CodecRepeatElemWire::size_of(&_e);
        }
        _n += ::sce_forge_runtime::codec::quic_varint_len(u64::from(_d_inner_len));
        _n += super::codec_repeat_elem::CodecRepeatElemWire::size_of(src.inner());
        _n += ::sce_forge_runtime::codec::quic_varint_len(u64::from(_d_kind));
        _n += match src.body() {
            CodecQuicVarintPositionsVariantForm::CodecVariantSessionOpen(_b) => super::codec_variant_session_open::CodecVariantSessionOpenWire::size_of(_b),
            CodecQuicVarintPositionsVariantForm::CodecVariantSessionClose(_b) => super::codec_variant_session_close::CodecVariantSessionCloseWire::size_of(_b),
            CodecQuicVarintPositionsVariantForm::Default { body: _b, .. } => super::codec_variant_session_close::CodecVariantSessionCloseWire::size_of(_b),
        };
        Ok(_n)
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecQuicVarintPositionsPartsBody::CodecVariantSessionOpen`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_variant_session_open<K: SceSink>(src: &CodecQuicVarintPositionsEnvelopeParts<'_>, body: &super::codec_variant_session_open::CodecVariantSessionOpenParts, w: &mut K) -> Result<(), CodecError> where CodecError: From<K::Error> {
        Self::write_codec_variant_session_open(src, body, w)
    }

    /// [`Self::encode_codec_variant_session_open`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_variant_session_open<K: SceSink>(src: &CodecQuicVarintPositionsEnvelopeParts<'_>, body: &super::codec_variant_session_open::CodecVariantSessionOpenParts, w: &mut K) -> Result<(), CodecError> where CodecError: From<K::Error> {
        let _k_items: usize = src.items().len();
        let _n_d_payload_len_0: usize = src.payload().len();
        let _d_payload_len: u16 = _n_d_payload_len_0 as u16;
        let _d_count: u8 = _k_items as u8;
        let _s_inner: usize = {
            let _v = src.inner();
            super::codec_repeat_elem::CodecRepeatElemWire::size_of(_v)
        };
        let _d_inner_len: u32 = u32::try_from(_s_inner).map_err(|_| CodecError::LengthOutOfRange)?;
        let _d_kind: u32 = 1;
        if src.offset() > ::sce_forge_runtime::codec::QUIC_VARINT_MAX {
            return Err(CodecError::VleWidthOverflow);
        }
        w.write_quic_varint_u64(src.offset())?;
        w.write_quic_varint_u16(_d_payload_len)?;
        src.payload().write_to(w)?;
        w.write_quic_varint_u8(_d_count)?;
        for _e in src.items() {
            super::codec_repeat_elem::CodecRepeatElemForm::write_form(&_e, w)?;
        }
        w.write_quic_varint_u32(_d_inner_len)?;
        super::codec_repeat_elem::CodecRepeatElemForm::write_form(src.inner(), w)?;
        w.write_quic_varint_u32(_d_kind)?;
        super::codec_variant_session_open::CodecVariantSessionOpenForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_variant_session_open`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_variant_session_open(src: &CodecQuicVarintPositionsEnvelopeParts<'_>, body: &super::codec_variant_session_open::CodecVariantSessionOpenParts) -> Result<usize, CodecError> {
        let mut _n: usize = 0;
        let _k_items: usize = src.items().len();
        let _n_d_payload_len_0: usize = src.payload().len();
        let _d_payload_len: u16 = _n_d_payload_len_0 as u16;
        let _d_count: u8 = _k_items as u8;
        let _s_inner: usize = {
            let _v = src.inner();
            super::codec_repeat_elem::CodecRepeatElemWire::size_of(_v)
        };
        let _d_inner_len: u32 = u32::try_from(_s_inner).map_err(|_| CodecError::LengthOutOfRange)?;
        let _d_kind: u32 = 1;
        if src.offset() > ::sce_forge_runtime::codec::QUIC_VARINT_MAX {
            return Err(CodecError::VleWidthOverflow);
        }
        _n += ::sce_forge_runtime::codec::quic_varint_len(src.offset());
        _n += ::sce_forge_runtime::codec::quic_varint_len(u64::from(_d_payload_len));
        _n += src.payload().len();
        _n += ::sce_forge_runtime::codec::quic_varint_len(u64::from(_d_count));
        for _e in src.items() {
            _n += super::codec_repeat_elem::CodecRepeatElemWire::size_of(&_e);
        }
        _n += ::sce_forge_runtime::codec::quic_varint_len(u64::from(_d_inner_len));
        _n += super::codec_repeat_elem::CodecRepeatElemWire::size_of(src.inner());
        _n += ::sce_forge_runtime::codec::quic_varint_len(u64::from(_d_kind));
        _n += super::codec_variant_session_open::CodecVariantSessionOpenWire::size_of(body);
        Ok(_n)
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecQuicVarintPositionsPartsBody::CodecVariantSessionClose`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_variant_session_close<K: SceSink>(src: &CodecQuicVarintPositionsEnvelopeParts<'_>, body: &super::codec_variant_session_close::CodecVariantSessionCloseParts, w: &mut K) -> Result<(), CodecError> where CodecError: From<K::Error> {
        Self::write_codec_variant_session_close(src, body, w)
    }

    /// [`Self::encode_codec_variant_session_close`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_variant_session_close<K: SceSink>(src: &CodecQuicVarintPositionsEnvelopeParts<'_>, body: &super::codec_variant_session_close::CodecVariantSessionCloseParts, w: &mut K) -> Result<(), CodecError> where CodecError: From<K::Error> {
        let _k_items: usize = src.items().len();
        let _n_d_payload_len_0: usize = src.payload().len();
        let _d_payload_len: u16 = _n_d_payload_len_0 as u16;
        let _d_count: u8 = _k_items as u8;
        let _s_inner: usize = {
            let _v = src.inner();
            super::codec_repeat_elem::CodecRepeatElemWire::size_of(_v)
        };
        let _d_inner_len: u32 = u32::try_from(_s_inner).map_err(|_| CodecError::LengthOutOfRange)?;
        let _d_kind: u32 = 16384;
        if src.offset() > ::sce_forge_runtime::codec::QUIC_VARINT_MAX {
            return Err(CodecError::VleWidthOverflow);
        }
        w.write_quic_varint_u64(src.offset())?;
        w.write_quic_varint_u16(_d_payload_len)?;
        src.payload().write_to(w)?;
        w.write_quic_varint_u8(_d_count)?;
        for _e in src.items() {
            super::codec_repeat_elem::CodecRepeatElemForm::write_form(&_e, w)?;
        }
        w.write_quic_varint_u32(_d_inner_len)?;
        super::codec_repeat_elem::CodecRepeatElemForm::write_form(src.inner(), w)?;
        w.write_quic_varint_u32(_d_kind)?;
        super::codec_variant_session_close::CodecVariantSessionCloseForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_variant_session_close`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_variant_session_close(src: &CodecQuicVarintPositionsEnvelopeParts<'_>, body: &super::codec_variant_session_close::CodecVariantSessionCloseParts) -> Result<usize, CodecError> {
        let mut _n: usize = 0;
        let _k_items: usize = src.items().len();
        let _n_d_payload_len_0: usize = src.payload().len();
        let _d_payload_len: u16 = _n_d_payload_len_0 as u16;
        let _d_count: u8 = _k_items as u8;
        let _s_inner: usize = {
            let _v = src.inner();
            super::codec_repeat_elem::CodecRepeatElemWire::size_of(_v)
        };
        let _d_inner_len: u32 = u32::try_from(_s_inner).map_err(|_| CodecError::LengthOutOfRange)?;
        let _d_kind: u32 = 16384;
        if src.offset() > ::sce_forge_runtime::codec::QUIC_VARINT_MAX {
            return Err(CodecError::VleWidthOverflow);
        }
        _n += ::sce_forge_runtime::codec::quic_varint_len(src.offset());
        _n += ::sce_forge_runtime::codec::quic_varint_len(u64::from(_d_payload_len));
        _n += src.payload().len();
        _n += ::sce_forge_runtime::codec::quic_varint_len(u64::from(_d_count));
        for _e in src.items() {
            _n += super::codec_repeat_elem::CodecRepeatElemWire::size_of(&_e);
        }
        _n += ::sce_forge_runtime::codec::quic_varint_len(u64::from(_d_inner_len));
        _n += super::codec_repeat_elem::CodecRepeatElemWire::size_of(src.inner());
        _n += ::sce_forge_runtime::codec::quic_varint_len(u64::from(_d_kind));
        _n += super::codec_variant_session_close::CodecVariantSessionCloseWire::size_of(body);
        Ok(_n)
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the default arm, whose tag is `tag`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_default<K: SceSink>(src: &CodecQuicVarintPositionsEnvelopeParts<'_>, tag: CodecQuicVarintPositionsUnknownTag, body: &super::codec_variant_session_close::CodecVariantSessionCloseParts, w: &mut K) -> Result<(), CodecError> where CodecError: From<K::Error> {
        Self::write_default(src, tag, body, w)
    }

    /// [`Self::encode_default`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_default<K: SceSink>(src: &CodecQuicVarintPositionsEnvelopeParts<'_>, tag: CodecQuicVarintPositionsUnknownTag, body: &super::codec_variant_session_close::CodecVariantSessionCloseParts, w: &mut K) -> Result<(), CodecError> where CodecError: From<K::Error> {
        let _k_items: usize = src.items().len();
        let _n_d_payload_len_0: usize = src.payload().len();
        let _d_payload_len: u16 = _n_d_payload_len_0 as u16;
        let _d_count: u8 = _k_items as u8;
        let _s_inner: usize = {
            let _v = src.inner();
            super::codec_repeat_elem::CodecRepeatElemWire::size_of(_v)
        };
        let _d_inner_len: u32 = u32::try_from(_s_inner).map_err(|_| CodecError::LengthOutOfRange)?;
        let _d_kind: u32 = tag.get();
        if src.offset() > ::sce_forge_runtime::codec::QUIC_VARINT_MAX {
            return Err(CodecError::VleWidthOverflow);
        }
        w.write_quic_varint_u64(src.offset())?;
        w.write_quic_varint_u16(_d_payload_len)?;
        src.payload().write_to(w)?;
        w.write_quic_varint_u8(_d_count)?;
        for _e in src.items() {
            super::codec_repeat_elem::CodecRepeatElemForm::write_form(&_e, w)?;
        }
        w.write_quic_varint_u32(_d_inner_len)?;
        super::codec_repeat_elem::CodecRepeatElemForm::write_form(src.inner(), w)?;
        w.write_quic_varint_u32(_d_kind)?;
        super::codec_variant_session_close::CodecVariantSessionCloseForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_default`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_default(src: &CodecQuicVarintPositionsEnvelopeParts<'_>, tag: CodecQuicVarintPositionsUnknownTag, body: &super::codec_variant_session_close::CodecVariantSessionCloseParts) -> Result<usize, CodecError> {
        let mut _n: usize = 0;
        let _k_items: usize = src.items().len();
        let _n_d_payload_len_0: usize = src.payload().len();
        let _d_payload_len: u16 = _n_d_payload_len_0 as u16;
        let _d_count: u8 = _k_items as u8;
        let _s_inner: usize = {
            let _v = src.inner();
            super::codec_repeat_elem::CodecRepeatElemWire::size_of(_v)
        };
        let _d_inner_len: u32 = u32::try_from(_s_inner).map_err(|_| CodecError::LengthOutOfRange)?;
        let _d_kind: u32 = tag.get();
        if src.offset() > ::sce_forge_runtime::codec::QUIC_VARINT_MAX {
            return Err(CodecError::VleWidthOverflow);
        }
        _n += ::sce_forge_runtime::codec::quic_varint_len(src.offset());
        _n += ::sce_forge_runtime::codec::quic_varint_len(u64::from(_d_payload_len));
        _n += src.payload().len();
        _n += ::sce_forge_runtime::codec::quic_varint_len(u64::from(_d_count));
        for _e in src.items() {
            _n += super::codec_repeat_elem::CodecRepeatElemWire::size_of(&_e);
        }
        _n += ::sce_forge_runtime::codec::quic_varint_len(u64::from(_d_inner_len));
        _n += super::codec_repeat_elem::CodecRepeatElemWire::size_of(src.inner());
        _n += ::sce_forge_runtime::codec::quic_varint_len(u64::from(_d_kind));
        _n += super::codec_variant_session_close::CodecVariantSessionCloseWire::size_of(body);
        Ok(_n)
    }
}

impl<S: CodecQuicVarintPositionsForm + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S> for CodecQuicVarintPositionsWire {
    type Error<E> = CodecError;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), CodecError> where CodecError: From<K::Error> {
        <S as CodecQuicVarintPositionsForm>::write_form(src, w)
    }

    #[inline]
    fn size(src: &S) -> Result<usize, Self::Error<::core::convert::Infallible>> {
        Self::size_of(src)
    }
}

#[allow(dead_code)]
impl CodecQuicVarintPositionsWire {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written, or the refusal that encode would give. The result
    /// writes the frame into a window of exactly that size and cannot fail.
    pub fn measure<S: CodecQuicVarintPositionsForm + ?Sized>(src: &S) -> Result<::sce_forge_runtime::codec::Measured<'_, Self, S>, CodecError> {
        ::sce_forge_runtime::codec::measure(src)
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: CodecQuicVarintPositionsForm + ?Sized>(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        <S as CodecQuicVarintPositionsForm>::write_form(src, &mut sink)?;
        Ok(sink.position())
    }
}


// ── Owned projection (storage-parameterised native form) ─────────────
// `CodecQuicVarintPositions<'a>` above is a zero-copy view borrowing the decode
// buffer. Consumers that persist a decoded value beyond the buffer's
// lifetime — including the self-contained bounded-collection that stores
// elements by value — call `.try_into_owned()` for this lifetime-free
// `CodecQuicVarintPositionsOwned`. The rkyv-style Archived(borrowed) ↔ native
// (owned) split, both generated from the one SCXML source (SSOT).
//
// The owned form is parameterised by a storage profile rather than fixed at
// build-configuration time: `CodecQuicVarintPositionsOwned<Heap>` holds growable
// containers with the declared capacities advisory, `CodecQuicVarintPositionsOwned<Inline>`
// holds every field inline at its declared capacity and never allocates, and
// both exist in the same binary. `CodecQuicVarintPositionsOwned` alone is the build's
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
// `let v: CodecQuicVarintPositionsOwned = CodecQuicVarintPositionsOwned { .. };`
// — because the fields reach the profile through its associated container
// types, which cannot be run backwards to recover the profile from a value.
// Naming it once is also what lets each field's container infer, so no call
// site repeats a capacity. A capacity is not in this file at all except as
// what `Inline` holds: a deployment answers for the same tags from its own.

#[allow(dead_code)]
impl CodecQuicVarintPositionsVariant {
    /// Deep-copy this borrowed variant body into its owned mirror at the
    /// given storage profile. Fallible because a borrowed arm body's own
    /// projection re-checks its declared capacities (the same bounds decode
    /// enforces) — on the growable profile no check can fire.
    pub fn try_into_owned(self) -> Result<CodecQuicVarintPositionsOwnedVariant, CodecError> {
        Ok(match self {
            Self::CodecVariantSessionOpen(_b) => CodecQuicVarintPositionsOwnedVariant::CodecVariantSessionOpen(_b),
            Self::CodecVariantSessionClose(_b) => CodecQuicVarintPositionsOwnedVariant::CodecVariantSessionClose(_b),
            Self::Default { tag, body } => CodecQuicVarintPositionsOwnedVariant::Default { tag, body },
        })
    }
}

#[allow(dead_code)]
impl CodecQuicVarintPositionsOwnedVariant {
    /// Re-borrow this owned variant body back into its borrowed mirror —
    /// the inverse of the projection above. Reuses the borrowed view's
    /// single `encode`; the owned form deliberately carries no encode of
    /// its own.
    pub fn as_borrowed(&self) -> CodecQuicVarintPositionsVariant {
        let mut _out = Default::default();
        self.as_borrowed_into(&mut _out);
        _out
    }

    /// [`Self::as_borrowed`] into a destination the caller
    /// owns: the active arm is installed in `_out` holding its body's default
    /// and that body is projected where it sits, so the arm body is never
    /// returned up through the variant wrapper.
    ///
    /// A bounded list moves by copying its whole declared capacity, so a
    /// projection that returns one copies the declared maximum at every layer
    /// it passes through. A caller on a path where that shows projects into a
    /// destination it owns. On `Err`, `_out` holds what was projected so far.
    pub fn as_borrowed_into<'o>(&'o self, _out: &mut CodecQuicVarintPositionsVariant) {
        match self {
            CodecQuicVarintPositionsOwnedVariant::CodecVariantSessionOpen(_b) => {
                *_out = CodecQuicVarintPositionsVariantIn::CodecVariantSessionOpen(Default::default());
                if let CodecQuicVarintPositionsVariantIn::CodecVariantSessionOpen(_o) = _out {
                    *_o = _b.clone();
                }
            }
            CodecQuicVarintPositionsOwnedVariant::CodecVariantSessionClose(_b) => {
                *_out = CodecQuicVarintPositionsVariantIn::CodecVariantSessionClose(Default::default());
                if let CodecQuicVarintPositionsVariantIn::CodecVariantSessionClose(_o) = _out {
                    *_o = _b.clone();
                }
            }
            CodecQuicVarintPositionsOwnedVariant::Default { tag, body } => {
                *_out = CodecQuicVarintPositionsVariantIn::Default { tag: *tag, body: Default::default() };
                if let CodecQuicVarintPositionsVariantIn::Default { body: _o, .. } = _out {
                    *_o = body.clone();
                }
            }
        }
        
    }
}

// The lent value at any profile `D` that holds its lists: what a decode of a
// frame gives where bytes and text borrow it, `CodecQuicVarintPositions<'a>` being it
// at `Inline` (docs/adr/0077 §7).
#[allow(dead_code)]
impl<'a, D> CodecQuicVarintPositionsIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecQuicVarintPositionsLentStorage {
    /// Deep-copy this borrowed zero-copy view into an owned, lifetime-free
    /// [`CodecQuicVarintPositionsOwned`] held in the given storage profile. Call at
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
    pub fn try_into_owned_in<S: CodecQuicVarintPositionsFrom<'a>>(self) -> Result<CodecQuicVarintPositionsOwned<S>, CodecError> {
        Ok(CodecQuicVarintPositionsOwned {
            offset: self.offset,
            payload_len: self.payload_len,
            payload: self.payload.store::<S, CodecQuicVarintPositionsPayloadField>()?,
            count: self.count,
            items: ::sce_forge_runtime::codec::try_collect_bounded(self.items, Ok)?,
            inner_len: self.inner_len,
            inner: self.inner,
            kind: self.kind,
            body: self.body.try_into_owned()?,
        })
    }

    /// The same projection at the build's default storage profile — growable
    /// where an allocator exists, inline on the heap-free tier.
    pub fn try_into_owned(self) -> Result<CodecQuicVarintPositionsOwned, CodecError> {
        self.try_into_owned_in()
    }
}

#[allow(dead_code)]
impl<S: CodecQuicVarintPositionsStorage> CodecQuicVarintPositionsOwned<S> {
    /// Re-borrow this owned value back into the zero-copy borrowed view —
    /// the inverse of `try_into_owned_in`. `encode` lives only on the
    /// borrowed view (the owned form is read-only), so an owned consumer
    /// reaches it via `try_as_borrowed` then `encode` / `encode_to_vec`.
    /// Each field is projected by reference — a cheap re-borrow, not a copy.
    /// Fallible: a bounded `<sce:repeat>` / `<sce:tlv-chain>` list holding
    /// more than its declared `N` raises `CodecError::TooManyElements` — the
    /// same bound decode enforces. Only a growable profile can hold such a
    /// list; on the inline profile the source is already within bounds.
    pub fn try_as_borrowed(&self) -> Result<CodecQuicVarintPositionsIn<::sce_forge_runtime::codec::Lent<'_, S>>, CodecError> {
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
    pub fn try_as_borrowed_into<'o>(&'o self, _out: &mut CodecQuicVarintPositionsIn<::sce_forge_runtime::codec::Lent<'o, S>>) -> Result<(), CodecError> {
        _out.offset = self.offset;
        _out.payload_len = self.payload_len;
        _out.payload = self.payload.as_bytes();
        _out.count = self.count;
        _out.items.refill(|_d| ::sce_forge_runtime::codec::try_project_bounded_into(_d, self.items.inner(), |_e| Ok(_e.clone())))?;
        _out.inner_len = self.inner_len;
        _out.inner = self.inner.clone();
        _out.kind = self.kind;
        self.body.as_borrowed_into(&mut _out.body);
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
    pub fn transcode_in<D: for<'x> CodecQuicVarintPositionsFrom<'x>>(&self) -> Result<CodecQuicVarintPositionsOwned<D>, CodecError> {
        self.try_as_borrowed()?.try_into_owned_in::<D>()
    }
}
