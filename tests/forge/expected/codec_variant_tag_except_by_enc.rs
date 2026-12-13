#![doc = "SCE-MAP: codec_variant_tag_except_by_enc:8 :: _forge_body"]
// SCE-MAP: codec_variant_tag_except_by_enc:8 :: _forge_body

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

use super::codec_variant_tag_except_unit::CodecVariantTagExceptUnit;
use super::codec_variant_tag_except_qos::CodecVariantTagExceptQos;

/// A tag `CodecVariantTagExceptByEnc` names no arm for, which its default arm holds: a
/// value inside the 8 bits the tag is read from and outside
/// every arm's tag (docs/adr/0065 §6 R3). A default arm is written with the tag
/// it holds and read back as the default arm, so no tag it holds is refused.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct CodecVariantTagExceptByEncUnknownTag(u8);

#[allow(dead_code)]
impl CodecVariantTagExceptByEncUnknownTag {
    /// `tag` as a tag no arm names, or `None` when it is past the tag's bits or
    /// is an arm's.
    pub const fn new(tag: u8) -> Option<Self> {
        match tag {
            0..=2 => None,
            _ => Some(Self(tag)),
        }
    }

    /// The tag.
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl ::sce_forge_runtime::codec::UnknownTag for CodecVariantTagExceptByEncUnknownTag {
    const SPACE: ::sce_forge_runtime::codec::TagSpace =
        ::sce_forge_runtime::codec::TagSpace::new(255, &[(0, 2)]);

    fn widened(self) -> u64 {
        u64::from(self.0)
    }

    fn from_admitted(tag: u64, _proof: ::sce_forge_runtime::codec::Admitted) -> Self {
        Self(tag as u8)
    }
}

// pub API: codecs are intended for cross-crate consumption (SCE_FORGE.md
// §6 codec). The kind-agnostic conformance harness only references a
// subset of fixtures, so unused-but-pub fields/methods would otherwise
// trigger dead_code on every codec build.
use super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampOwned;
/// What `CodecVariantTagExceptByEncIn` and the codecs it holds ask of a storage profile.
#[allow(dead_code)]
pub trait CodecVariantTagExceptByEncStorage: ::core::fmt::Debug + Clone + PartialEq + super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampStorage {}

impl<S: ::core::fmt::Debug + Clone + PartialEq + super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampStorage> CodecVariantTagExceptByEncStorage for S {}

/// What `CodecVariantTagExceptByEncIn<Lent<'a, D>>` asks of the profile `D`: how it holds
/// the lists of `CodecVariantTagExceptByEnc` and of the codecs it holds, since the lent
/// form borrows every byte string and text from the frame (docs/adr/0077 §7).
#[allow(dead_code)]
pub trait CodecVariantTagExceptByEncLentStorage: ::core::fmt::Debug + Clone + PartialEq + super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampLentStorage {}

impl<D: ::core::fmt::Debug + Clone + PartialEq + super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampLentStorage> CodecVariantTagExceptByEncLentStorage for D {}

/// What a decode of a frame of the lifetime `'f` asks of a storage profile
/// beside CodecVariantTagExceptByEncStorage: how it stores each field of that frame.
/// Where the build reads the value by its table, the profile also states
/// itself (CodecVariantTagExceptByEncStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecVariantTagExceptByEncFrom<'f>: CodecVariantTagExceptByEncStorage + super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampFrom<'f> {
    /// Read a `CodecVariantTagExceptByEncIn` through `cursor` in the form the build
    /// gives it: by its table, or by its printed body.
    #[doc(hidden)]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, tag: u8) -> CodecVariantTagExceptByEncIn<Self>
    where
        Self: Sized;

    /// [`Self::read_by_form`] into `out`, which the read writes over.
    #[doc(hidden)]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecVariantTagExceptByEncIn<Self>, tag: u8)
    where
        Self: Sized;
}

impl<'f, S: CodecVariantTagExceptByEncStorage + super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampFrom<'f>> CodecVariantTagExceptByEncFrom<'f> for S {
    #[inline]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, tag: u8) -> CodecVariantTagExceptByEncIn<S> {
        CodecVariantTagExceptByEncIn::<S>::read(cursor, tag)
    }

    #[inline]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecVariantTagExceptByEncIn<S>, tag: u8) {
        CodecVariantTagExceptByEncIn::<S>::read_into(cursor, out, tag);
    }
}

/// What a table of `CodecVariantTagExceptByEncIn`, or of a codec it holds, asks of a
/// storage profile beside CodecVariantTagExceptByEncStorage: that the profile and the
/// container of each field state their layouts (docs/adr/0180, D2). The impls
/// that read and write a value by its table ask it, and no public signature
/// does; the profile holds every codec its build keeps printed without it.
#[allow(dead_code)]
pub trait CodecVariantTagExceptByEncStated: CodecVariantTagExceptByEncStorage + ::sce_forge_runtime::table::StatedProfile + super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampStated {}

impl<S: CodecVariantTagExceptByEncStorage + ::sce_forge_runtime::table::StatedProfile + super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampStated> CodecVariantTagExceptByEncStated for S {}

/// What an encode of `CodecVariantTagExceptByEncIn` asks of a storage profile beside
/// CodecVariantTagExceptByEncStorage: that each codec it holds is written at the profile
/// too, and where the build writes the value by its table, that the profile
/// states itself (CodecVariantTagExceptByEncStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecVariantTagExceptByEncWrite: CodecVariantTagExceptByEncStorage + super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampWrite {
    /// Write `value` into `w` in the form the build gives it: by its table,
    /// or by its printed body, with the flags a parent sets where the codec
    /// has any (docs/adr/0180, D5).
    #[doc(hidden)]
    fn write_by_form<K: SceSink>(value: &CodecVariantTagExceptByEncIn<Self>, w: &mut K) -> Result<(), K::Error>
    where
        Self: Sized;
}

impl<S: CodecVariantTagExceptByEncStorage + super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampWrite> CodecVariantTagExceptByEncWrite for S {
    #[inline]
    fn write_by_form<K: SceSink>(value: &CodecVariantTagExceptByEncIn<S>, w: &mut K) -> Result<(), K::Error> {
        CodecVariantTagExceptByEncWire::write_printed(value, w)
    }
}
// `CodecVariantTagExceptByEncIn<S>` is the one value this codec has, at the storage
// profile `S` (docs/adr/0077 §7). `CodecVariantTagExceptByEnc<'a>` is it on `Lent`, which
// borrows bytes and text from the frame, and `CodecVariantTagExceptByEncOwned<S>` names it
// at a profile that holds them.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
pub struct CodecVariantTagExceptByEncIn<S: CodecVariantTagExceptByEncStorage> {
    pub body: CodecVariantTagExceptByEncVariantIn<S>,
}

/// The eager form: bytes and text borrowed from the frame, lists held inline.
#[allow(dead_code)]
pub type CodecVariantTagExceptByEnc<'a> = CodecVariantTagExceptByEncIn<::sce_forge_runtime::codec::Lent<'a>>;

/// The value at a profile that holds its bytes and text.
#[allow(dead_code)]
pub type CodecVariantTagExceptByEncOwned<S = ::sce_forge_runtime::codec::DefaultStorage> = CodecVariantTagExceptByEncIn<S>;

impl<S: CodecVariantTagExceptByEncStorage> Default for CodecVariantTagExceptByEncIn<S> {
    fn default() -> Self {
        Self {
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
pub enum CodecVariantTagExceptByEncVariantIn<S: CodecVariantTagExceptByEncStorage> {
    CodecVariantTagExceptUnit(CodecVariantTagExceptUnit) = 0,
    CodecVariantTagExceptQos(CodecVariantTagExceptQos) = 1,
    CodecVariantTagExceptTimestamp(CodecVariantTagExceptTimestampOwned<S>) = 2,
    Default {
        tag: CodecVariantTagExceptByEncUnknownTag,
        body: CodecVariantTagExceptUnit,
    } = 3,
}

#[allow(dead_code)]
pub type CodecVariantTagExceptByEncVariant<'a> = CodecVariantTagExceptByEncVariantIn<::sce_forge_runtime::codec::Lent<'a>>;

#[allow(dead_code)]
pub type CodecVariantTagExceptByEncOwnedVariant<S = ::sce_forge_runtime::codec::DefaultStorage> = CodecVariantTagExceptByEncVariantIn<S>;

impl<S: CodecVariantTagExceptByEncStorage> Default for CodecVariantTagExceptByEncVariantIn<S> {
    fn default() -> Self {
        // RFC variant-default-uniformity: pick the declared default
        // arm (`<sce:arm default="true"/>`) so a freshly-constructed
        // envelope round-trips byte-exactly through `encode() ->
        // decode()` — pairs with the inner codec's `<sce:flag value=>`
        // -baked `Default::default()` to close the dispatch loop.
        Self::CodecVariantTagExceptUnit(CodecVariantTagExceptUnit::default())
    }
}

#[allow(dead_code)]
impl<S: CodecVariantTagExceptByEncStorage> CodecVariantTagExceptByEncIn<S> {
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
    pub fn decode<'f>(cursor: &mut SceCursor<'f>, tag: u8) -> Result<Self, CodecError> where S: CodecVariantTagExceptByEncFrom<'f> {
        let mut _out = Self::default();
        Self::decode_into(cursor, &mut _out, tag)?;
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
    pub fn decode_into<'f>(cursor: &mut SceCursor<'f>, _out: &mut Self, tag: u8) -> Result<(), CodecError> where S: CodecVariantTagExceptByEncFrom<'f> {
        cursor.read_frame(|cursor| Self::read_into(cursor, _out, tag))
    }

    /// Read the frame through `cursor`, the frame's reader, into `_out`: every
    /// read total, each refusal recorded in the reader and the first of them
    /// the frame's verdict, which the reader says once the frame is read
    /// (docs/adr/0128). A codec that embeds or dispatches to this one reads it
    /// through its own reader, so one frame has one verdict, and through this
    /// one function, out of line where the set reads it from two sites or more
    /// so that no site holds a copy (docs/adr/0136, docs/adr/0137).
    #[inline(never)]
    pub fn read_into<'f>(cursor: &mut SceReader<'f>, _out: &mut Self, tag: u8) where S: CodecVariantTagExceptByEncFrom<'f> {
        // Parent-tag dispatch: `tag` is the dispatch value the
        // caller (parent codec) extracted from its own flag carrier
        // and passed in. The type is fixed at u8 — matches the parent's
        // `<sce:flag>` width upper bound.
        // Dispatch on the tag field; each arm reads its body codec from the
        // reader where `_out.body` holds it, so no arm body is returned up
        // through the variant wrapper (docs/adr/0049). An arm is installed,
        // holding its body's default, only where `_out.body` holds another
        // arm: a destination that holds the arm already, as one a caller
        // reads frame after frame into does, is read into as it is, every
        // field of the body written by its read (docs/adr/0128). The default
        // arm (when declared) carries the runtime tag value so encode can
        // round-trip it back onto the wire.
        match tag {
            0u8 => {
                if !matches!(_out.body, CodecVariantTagExceptByEncVariantIn::CodecVariantTagExceptUnit(_)) {
                    _out.body = CodecVariantTagExceptByEncVariantIn::CodecVariantTagExceptUnit(CodecVariantTagExceptUnit::default());
                }
                if let CodecVariantTagExceptByEncVariantIn::CodecVariantTagExceptUnit(_b) = &mut _out.body {
                    CodecVariantTagExceptUnit::read_into(cursor, _b);
                }
            }
            1u8 => {
                if !matches!(_out.body, CodecVariantTagExceptByEncVariantIn::CodecVariantTagExceptQos(_)) {
                    _out.body = CodecVariantTagExceptByEncVariantIn::CodecVariantTagExceptQos(CodecVariantTagExceptQos::default());
                }
                if let CodecVariantTagExceptByEncVariantIn::CodecVariantTagExceptQos(_b) = &mut _out.body {
                    CodecVariantTagExceptQos::read_into(cursor, _b);
                }
            }
            2u8 => {
                if !matches!(_out.body, CodecVariantTagExceptByEncVariantIn::CodecVariantTagExceptTimestamp(_)) {
                    _out.body = CodecVariantTagExceptByEncVariantIn::CodecVariantTagExceptTimestamp(CodecVariantTagExceptTimestampOwned::<S>::default());
                }
                if let CodecVariantTagExceptByEncVariantIn::CodecVariantTagExceptTimestamp(_b) = &mut _out.body {
                    CodecVariantTagExceptTimestampOwned::<S>::read_into(cursor, _b);
                }
            }
            other => {
                if let CodecVariantTagExceptByEncVariantIn::Default { tag, .. } = &mut _out.body {
                    *tag = CodecVariantTagExceptByEncUnknownTag(other);
                } else {
                    _out.body = CodecVariantTagExceptByEncVariantIn::Default {
                        tag: CodecVariantTagExceptByEncUnknownTag(other),
                        body: CodecVariantTagExceptUnit::default(),
                    };
                }
                if let CodecVariantTagExceptByEncVariantIn::Default { body: _b, .. } = &mut _out.body {
                    CodecVariantTagExceptUnit::read_into(cursor, _b);
                }
            }
        }

    }

    /// [`Self::read_into`] of a value of its own: a list's entry, which the
    /// list then holds.
    pub fn read<'f>(cursor: &mut SceReader<'f>, tag: u8) -> Self where S: CodecVariantTagExceptByEncFrom<'f> {
        let mut _out = Self::default();
        Self::read_into(cursor, &mut _out, tag);
        _out
    }

    /// The largest frame of this codec: no value encodes to more bytes.
    /// What `encode_to_vec` reserves, and the size of a caller-owned
    /// `SliceSink` that holds every frame.
    pub const MAX_ENCODED_BYTES: usize = 25;

    /// Encode `self` into the caller-owned sink. Every value has a frame
    /// (docs/adr/0065), so the only error is the sink's own:
    /// `CodecError::BufferOverflow` from a bounded sink when the destination
    /// has insufficient remaining capacity, and none from a sink that cannot
    /// refuse (`VecSink`, `CountSink`).
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> where S: CodecVariantTagExceptByEncWrite {
        CodecVariantTagExceptByEncWire::encode_form(self, w)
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
        pub fn encode_to_vec(&self) -> Vec<u8> where S: CodecVariantTagExceptByEncWrite {
            let mut _sce_v: Vec<u8> = Vec::with_capacity(Self::MAX_ENCODED_BYTES);
            let Ok(()) = self.encode(&mut VecSink::new(&mut _sce_v));
            _sce_v
        }
    }
}

/// The arm of `CodecVariantTagExceptByEnc`'s variant a value holds, each arm's body as the
/// source it says. The tag is not among them: `CodecVariantTagExceptByEnc` derives it from
/// the arm, as it derives a length, and a default arm presents the tag
/// it could not name.
// A default arm's tag is read by the codec that embeds this one and
// derives its own carrier bits from the arm, which not every build uses.
#[allow(dead_code)]
pub enum CodecVariantTagExceptByEncVariantForm<'s, A0: ?Sized, A1: ?Sized, A2: ?Sized, D: ?Sized> {
    CodecVariantTagExceptUnit(&'s A0),
    CodecVariantTagExceptQos(&'s A1),
    CodecVariantTagExceptTimestamp(&'s A2),
    Default { tag: CodecVariantTagExceptByEncUnknownTag, body: &'s D },
}

impl<'s, A0: ?Sized, A1: ?Sized, A2: ?Sized, D: ?Sized> CodecVariantTagExceptByEncVariantForm<'s, A0, A1, A2, D> {
    /// The tag of the arm this is: the value the document gives a known
    /// arm, and the tag a default arm holds. It is the tag the encode
    /// writes, or the one a caller hands the decode for a variant whose
    /// wire form carries none.
    pub fn tag(&self) -> u8 {
        match self {
            Self::CodecVariantTagExceptUnit(_) => 0,
            Self::CodecVariantTagExceptQos(_) => 1,
            Self::CodecVariantTagExceptTimestamp(_) => 2,
            Self::Default { tag, .. } => tag.get(),
        }
    }
}

// ── Form (docs/adr/0180, D5) ─────────────────────────────────────────
/// What a form of `CodecVariantTagExceptByEnc` says beside the arm of its variant: its presented
/// fields, which the entry of an arm (`CodecVariantTagExceptByEncWire::encode_{arm}`) reads
/// apart from the arm's body (docs/adr/0171).
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecVariantTagExceptByEncSource`], by filling the
/// parts ([`CodecVariantTagExceptByEncParts::of`]).
#[doc(hidden)]
pub trait CodecVariantTagExceptByEncEnvelopeForm: ::sce_forge_runtime::__private::Form {
}

/// The forms of `CodecVariantTagExceptByEnc` its printed body writes: their fields
/// ([`CodecVariantTagExceptByEncEnvelopeForm`]) and the arm of the variant each holds, written by the
/// form the build gives the codec.
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecVariantTagExceptByEncSource`], by filling the
/// parts ([`CodecVariantTagExceptByEncParts::of`]).
#[doc(hidden)]
pub trait CodecVariantTagExceptByEncForm: CodecVariantTagExceptByEncEnvelopeForm {
    /// The arm of the variant this value holds.
    fn body(&self) -> CodecVariantTagExceptByEncVariantForm<'_, impl super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm, impl super::codec_variant_tag_except_qos::CodecVariantTagExceptQosForm, impl super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampForm, impl super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm>;

    /// Write the value into `w` by the form the build gives the codec: its
    /// printed body, or its table. A parent writes a value it holds
    /// through this, whatever form the value is in.
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error>;
}

impl<T: CodecVariantTagExceptByEncEnvelopeForm + ?Sized> CodecVariantTagExceptByEncEnvelopeForm for &T {
}

impl<T: CodecVariantTagExceptByEncForm + ?Sized> CodecVariantTagExceptByEncForm for &T {
    fn body(&self) -> CodecVariantTagExceptByEncVariantForm<'_, impl super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm, impl super::codec_variant_tag_except_qos::CodecVariantTagExceptQosForm, impl super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampForm, impl super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm> {
        (**self).body()
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        (**self).write_form(w)
    }
}

// ── Source (ADR 0058) ────────────────────────────────────────────────
/// What a value of `CodecVariantTagExceptByEnc` says beside the arm of its variant: its presented
/// fields, each in the type its parts hold it in.
/// A consumer's type implements it, and its value reaches the encode through
/// the parts it fills ([`CodecVariantTagExceptByEncParts::of`]), the one way in. A length, a count or
/// the flag a gated field is announced by is not among them; the encode
/// computes those from what is.
pub trait CodecVariantTagExceptByEncEnvelopeSource {
}

/// What a value of `CodecVariantTagExceptByEnc` says: its presented fields ([`CodecVariantTagExceptByEncEnvelopeSource`]) and
/// the arm of its variant it holds, as its parts hold it.
pub trait CodecVariantTagExceptByEncSource: CodecVariantTagExceptByEncEnvelopeSource {
    /// The arm of the variant this value holds.
    fn body(&self) -> CodecVariantTagExceptByEncPartsBody<'_>;
}

/// The arm of `CodecVariantTagExceptByEnc`'s variant that [`CodecVariantTagExceptByEncParts`] holds, its body in place.
// The arms hold bodies of different sizes in place, as the value's enum
// does, which a table reads by its layout.
#[allow(dead_code, clippy::large_enum_variant)]
#[repr(C, u8)]
#[derive(Debug, Clone)]
pub enum CodecVariantTagExceptByEncPartsBody<'a> {
    CodecVariantTagExceptUnit(super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitParts) = 0,
    CodecVariantTagExceptQos(super::codec_variant_tag_except_qos::CodecVariantTagExceptQosParts) = 1,
    CodecVariantTagExceptTimestamp(super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampParts<'a>) = 2,
    /// The tag the grammar could not name, and the body it holds.
    Default { tag: CodecVariantTagExceptByEncUnknownTag, body: super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitParts } = 3,
}

/// A value of `CodecVariantTagExceptByEnc` held in the types a caller already has, which the
/// encode alone reads (docs/adr/0180, D5): each list a slice of its
/// entries' parts within its bound, each body its own parts in place and
/// each byte string a run of slices. A consumer's value is read into it
/// by [`Self::of`], the one way it reaches the encode.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecVariantTagExceptByEncParts<'a> {
    /// The arm of the variant this value holds.
    pub body: CodecVariantTagExceptByEncPartsBody<'a>,
}

/// The fields of [`CodecVariantTagExceptByEncParts`] beside the arm of the variant, in the same
/// types: what the entry of an arm is handed with that arm's body
/// (docs/adr/0171).
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecVariantTagExceptByEncEnvelopeParts {
}

impl<'a> ::sce_forge_runtime::__private::Form for CodecVariantTagExceptByEncParts<'a> {}

impl ::sce_forge_runtime::__private::Form for CodecVariantTagExceptByEncEnvelopeParts {}

impl<'a> CodecVariantTagExceptByEncEnvelopeForm for CodecVariantTagExceptByEncParts<'a> {
}

impl<'a> CodecVariantTagExceptByEncForm for CodecVariantTagExceptByEncParts<'a> {
    fn body(&self) -> CodecVariantTagExceptByEncVariantForm<'_, impl super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm, impl super::codec_variant_tag_except_qos::CodecVariantTagExceptQosForm, impl super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampForm, impl super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm> {
        match &self.body {
            CodecVariantTagExceptByEncPartsBody::CodecVariantTagExceptUnit(_b) => CodecVariantTagExceptByEncVariantForm::CodecVariantTagExceptUnit(_b),
            CodecVariantTagExceptByEncPartsBody::CodecVariantTagExceptQos(_b) => CodecVariantTagExceptByEncVariantForm::CodecVariantTagExceptQos(_b),
            CodecVariantTagExceptByEncPartsBody::CodecVariantTagExceptTimestamp(_b) => CodecVariantTagExceptByEncVariantForm::CodecVariantTagExceptTimestamp(_b),
            CodecVariantTagExceptByEncPartsBody::Default { tag, body } => CodecVariantTagExceptByEncVariantForm::Default { tag: *tag, body },
        }
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecVariantTagExceptByEncWire::write_printed(self, w)
    }
}

impl CodecVariantTagExceptByEncEnvelopeForm for CodecVariantTagExceptByEncEnvelopeParts {
}

#[allow(dead_code)]
impl<'a> CodecVariantTagExceptByEncParts<'a> {
    /// The parts of what `src` says, each accessor of [`CodecVariantTagExceptByEncSource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecVariantTagExceptByEncSource + ?Sized>(src: &'a S) -> Self {
        Self {
            body: src.body(),
        }
    }

    /// Encode the parts into the caller-owned sink: the bytes the codec's
    /// `encode` writes for the value they hold, by the form the build gives
    /// the codec.
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecVariantTagExceptByEncWire::encode_form(self, w)
    }
}

#[allow(dead_code)]
impl CodecVariantTagExceptByEncEnvelopeParts {
    /// The parts of what `src` says, each accessor of [`CodecVariantTagExceptByEncEnvelopeSource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecVariantTagExceptByEncEnvelopeSource + ?Sized>(_src: &S) -> Self {
        Self {
        }
    }
}

#[allow(dead_code)]
impl<'a> CodecVariantTagExceptByEncParts<'a> {
    /// The least value of `CodecVariantTagExceptByEnc`'s parts: every number zero, every
    /// element a gate decides absent, every list, byte string and text
    /// empty, each body its own least value and the arm of the variant
    /// whose body has one (docs/adr/0180, amendment of 2026-12-13). A
    /// constant, which a writer fills a place no read reads with, as a
    /// slot of a list it stages: the build decided each fact a
    /// constructor of it would check.
    pub const VACANT: Self = Self {
        body: CodecVariantTagExceptByEncPartsBody::CodecVariantTagExceptUnit(<super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitParts>::VACANT),
    };
}

impl<S: CodecVariantTagExceptByEncWrite> ::sce_forge_runtime::__private::Form for CodecVariantTagExceptByEncOwned<S> {}

impl<S: CodecVariantTagExceptByEncWrite> CodecVariantTagExceptByEncEnvelopeForm for CodecVariantTagExceptByEncOwned<S> {
}

impl<S: CodecVariantTagExceptByEncWrite> CodecVariantTagExceptByEncForm for CodecVariantTagExceptByEncOwned<S> {
    fn body(&self) -> CodecVariantTagExceptByEncVariantForm<'_, impl super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm, impl super::codec_variant_tag_except_qos::CodecVariantTagExceptQosForm, impl super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampForm, impl super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm> {
        match &self.body {
            CodecVariantTagExceptByEncOwnedVariant::CodecVariantTagExceptUnit(_b) => CodecVariantTagExceptByEncVariantForm::CodecVariantTagExceptUnit(_b),
            CodecVariantTagExceptByEncOwnedVariant::CodecVariantTagExceptQos(_b) => CodecVariantTagExceptByEncVariantForm::CodecVariantTagExceptQos(_b),
            CodecVariantTagExceptByEncOwnedVariant::CodecVariantTagExceptTimestamp(_b) => CodecVariantTagExceptByEncVariantForm::CodecVariantTagExceptTimestamp(_b),
            CodecVariantTagExceptByEncOwnedVariant::Default { tag, body } => CodecVariantTagExceptByEncVariantForm::Default { tag: *tag, body },
        }
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecVariantTagExceptByEncWire::write_printed(self, w)
    }
}

/// The codec `CodecVariantTagExceptByEnc` itself: what writes a form of its value (its value,
/// its view or its parts, [`CodecVariantTagExceptByEncParts`]), holding no value and naming no
/// storage profile. A parent and every form write through it, so a
/// profile that cannot hold some field is never asked for here
/// (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecVariantTagExceptByEncWire;

#[allow(dead_code)]
impl CodecVariantTagExceptByEncWire {
    /// Encode the value `src` holds into the caller-owned sink: the bytes
    /// `CodecVariantTagExceptByEnc::encode` writes for it. A length, a count or a gate flag is
    /// computed from what
    /// `src` holds. Every value `src` can hold has a frame, so the
    /// only error is the sink's (docs/adr/0065).
    pub fn encode_form<S: CodecVariantTagExceptByEncForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed(src, w)
    }

    /// The tag of the arm `src` holds ([`CodecVariantTagExceptByEncVariantForm::tag`]).
    pub fn tag_of<S: CodecVariantTagExceptByEncForm + ?Sized>(src: &S) -> u8 {
        src.body().tag()
    }

    /// [`Self::encode_form`] without the guard a parent has already made.
    #[doc(hidden)]
    #[inline(never)]
    pub fn write_printed<S: CodecVariantTagExceptByEncForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        match src.body() {
            CodecVariantTagExceptByEncVariantForm::CodecVariantTagExceptUnit(_b) => super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm::write_form(_b, w)?,
            CodecVariantTagExceptByEncVariantForm::CodecVariantTagExceptQos(_b) => super::codec_variant_tag_except_qos::CodecVariantTagExceptQosForm::write_form(_b, w)?,
            CodecVariantTagExceptByEncVariantForm::CodecVariantTagExceptTimestamp(_b) => super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampForm::write_form(_b, w)?,
            CodecVariantTagExceptByEncVariantForm::Default { body: _b, .. } => super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm::write_form(_b, w)?,
        }
        Ok(())
    }

    /// The bytes [`Self::encode_form`] writes for `src`, found without
    /// writing them: the sum of the widths of its fields, each codec it
    /// holds by its own `size_of` (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    pub fn size_of<S: CodecVariantTagExceptByEncForm + ?Sized>(src: &S) -> usize {
        let mut _n: usize = 0;
        _n += match src.body() {
            CodecVariantTagExceptByEncVariantForm::CodecVariantTagExceptUnit(_b) => super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitWire::size_of(_b),
            CodecVariantTagExceptByEncVariantForm::CodecVariantTagExceptQos(_b) => super::codec_variant_tag_except_qos::CodecVariantTagExceptQosWire::size_of(_b),
            CodecVariantTagExceptByEncVariantForm::CodecVariantTagExceptTimestamp(_b) => super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampWire::size_of(_b),
            CodecVariantTagExceptByEncVariantForm::Default { body: _b, .. } => super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitWire::size_of(_b),
        };
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecVariantTagExceptByEncPartsBody::CodecVariantTagExceptUnit`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_variant_tag_except_unit<K: SceSink>(src: &CodecVariantTagExceptByEncEnvelopeParts, body: &super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_variant_tag_except_unit(src, body, w)
    }

    /// [`Self::encode_codec_variant_tag_except_unit`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_variant_tag_except_unit<K: SceSink>(src: &CodecVariantTagExceptByEncEnvelopeParts, body: &super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitParts, w: &mut K) -> Result<(), K::Error> {
        let _ = src;
        super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_variant_tag_except_unit`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_variant_tag_except_unit(src: &CodecVariantTagExceptByEncEnvelopeParts, body: &super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitParts) -> usize {
        let _ = src;
        let mut _n: usize = 0;
        _n += super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecVariantTagExceptByEncPartsBody::CodecVariantTagExceptQos`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_variant_tag_except_qos<K: SceSink>(src: &CodecVariantTagExceptByEncEnvelopeParts, body: &super::codec_variant_tag_except_qos::CodecVariantTagExceptQosParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_variant_tag_except_qos(src, body, w)
    }

    /// [`Self::encode_codec_variant_tag_except_qos`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_variant_tag_except_qos<K: SceSink>(src: &CodecVariantTagExceptByEncEnvelopeParts, body: &super::codec_variant_tag_except_qos::CodecVariantTagExceptQosParts, w: &mut K) -> Result<(), K::Error> {
        let _ = src;
        super::codec_variant_tag_except_qos::CodecVariantTagExceptQosForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_variant_tag_except_qos`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_variant_tag_except_qos(src: &CodecVariantTagExceptByEncEnvelopeParts, body: &super::codec_variant_tag_except_qos::CodecVariantTagExceptQosParts) -> usize {
        let _ = src;
        let mut _n: usize = 0;
        _n += super::codec_variant_tag_except_qos::CodecVariantTagExceptQosWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecVariantTagExceptByEncPartsBody::CodecVariantTagExceptTimestamp`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_variant_tag_except_timestamp<K: SceSink>(src: &CodecVariantTagExceptByEncEnvelopeParts, body: &super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_variant_tag_except_timestamp(src, body, w)
    }

    /// [`Self::encode_codec_variant_tag_except_timestamp`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_variant_tag_except_timestamp<K: SceSink>(src: &CodecVariantTagExceptByEncEnvelopeParts, body: &super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampParts<'_>, w: &mut K) -> Result<(), K::Error> {
        let _ = src;
        super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_variant_tag_except_timestamp`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_variant_tag_except_timestamp(src: &CodecVariantTagExceptByEncEnvelopeParts, body: &super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampParts<'_>) -> usize {
        let _ = src;
        let mut _n: usize = 0;
        _n += super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the default arm, whose tag is `tag`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_default<K: SceSink>(src: &CodecVariantTagExceptByEncEnvelopeParts, tag: CodecVariantTagExceptByEncUnknownTag, body: &super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_default(src, tag, body, w)
    }

    /// [`Self::encode_default`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_default<K: SceSink>(src: &CodecVariantTagExceptByEncEnvelopeParts, tag: CodecVariantTagExceptByEncUnknownTag, body: &super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitParts, w: &mut K) -> Result<(), K::Error> {
        let _ = src;
        let _ = tag;
        super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_default`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_default(src: &CodecVariantTagExceptByEncEnvelopeParts, tag: CodecVariantTagExceptByEncUnknownTag, body: &super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitParts) -> usize {
        let _ = src;
        let _ = tag;
        let mut _n: usize = 0;
        _n += super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitWire::size_of(body);
        _n
    }
}

impl<S: CodecVariantTagExceptByEncForm + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S> for CodecVariantTagExceptByEncWire {
    type Error<E> = E;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> where CodecError: From<K::Error> {
        <S as CodecVariantTagExceptByEncForm>::write_form(src, w)
    }

    #[inline]
    fn size(src: &S) -> Result<usize, Self::Error<::core::convert::Infallible>> {
        Ok(Self::size_of(src))
    }
}

#[allow(dead_code)]
impl CodecVariantTagExceptByEncWire {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: CodecVariantTagExceptByEncForm + ?Sized>(src: &S) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: CodecVariantTagExceptByEncForm + ?Sized>(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        <S as CodecVariantTagExceptByEncForm>::write_form(src, &mut sink)?;
        Ok(sink.position())
    }
}


// ── Owned projection (storage-parameterised native form) ─────────────
// `CodecVariantTagExceptByEnc<'a>` above is a zero-copy view borrowing the decode
// buffer. Consumers that persist a decoded value beyond the buffer's
// lifetime — including the self-contained bounded-collection that stores
// elements by value — call `.try_into_owned()` for this lifetime-free
// `CodecVariantTagExceptByEncOwned`. The rkyv-style Archived(borrowed) ↔ native
// (owned) split, both generated from the one SCXML source (SSOT).
//
// The owned form is parameterised by a storage profile rather than fixed at
// build-configuration time: `CodecVariantTagExceptByEncOwned<Heap>` holds growable
// containers with the declared capacities advisory, `CodecVariantTagExceptByEncOwned<Inline>`
// holds every field inline at its declared capacity and never allocates, and
// both exist in the same binary. `CodecVariantTagExceptByEncOwned` alone is the build's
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
// `let v: CodecVariantTagExceptByEncOwned = CodecVariantTagExceptByEncOwned { .. };`
// — because the fields reach the profile through its associated container
// types, which cannot be run backwards to recover the profile from a value.
// Naming it once is also what lets each field's container infer, so no call
// site repeats a capacity. A capacity is not in this file at all except as
// what `Inline` holds: a deployment answers for the same tags from its own.

#[allow(dead_code)]
impl<'a, D> CodecVariantTagExceptByEncVariantIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecVariantTagExceptByEncLentStorage {
    /// Deep-copy this borrowed variant body into its owned mirror at the
    /// given storage profile. Fallible because a borrowed arm body's own
    /// projection re-checks its declared capacities (the same bounds decode
    /// enforces) — on the growable profile no check can fire.
    pub fn try_into_owned_in<S: CodecVariantTagExceptByEncFrom<'a>>(self) -> Result<CodecVariantTagExceptByEncOwnedVariant<S>, CodecError> {
        Ok(match self {
            Self::CodecVariantTagExceptUnit(_b) => CodecVariantTagExceptByEncOwnedVariant::CodecVariantTagExceptUnit(_b),
            Self::CodecVariantTagExceptQos(_b) => CodecVariantTagExceptByEncOwnedVariant::CodecVariantTagExceptQos(_b),
            Self::CodecVariantTagExceptTimestamp(_b) => CodecVariantTagExceptByEncOwnedVariant::CodecVariantTagExceptTimestamp(_b.try_into_owned_in::<S>()?),
            Self::Default { tag, body } => CodecVariantTagExceptByEncOwnedVariant::Default { tag, body },
        })
    }

    /// The same projection at the build's default storage profile.
    pub fn try_into_owned(self) -> Result<CodecVariantTagExceptByEncOwnedVariant, CodecError> {
        self.try_into_owned_in()
    }
}

#[allow(dead_code)]
impl<S: CodecVariantTagExceptByEncStorage> CodecVariantTagExceptByEncOwnedVariant<S> {
    /// Re-borrow this owned variant body back into its borrowed mirror —
    /// the inverse of the projection above. Reuses the borrowed view's
    /// single `encode`; the owned form deliberately carries no encode of
    /// its own.
    pub fn as_borrowed(&self) -> CodecVariantTagExceptByEncVariantIn<::sce_forge_runtime::codec::Lent<'_, S>> {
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
    pub fn as_borrowed_into<'o>(&'o self, _out: &mut CodecVariantTagExceptByEncVariantIn<::sce_forge_runtime::codec::Lent<'o, S>>) {
        match self {
            CodecVariantTagExceptByEncOwnedVariant::CodecVariantTagExceptUnit(_b) => {
                *_out = CodecVariantTagExceptByEncVariantIn::CodecVariantTagExceptUnit(Default::default());
                if let CodecVariantTagExceptByEncVariantIn::CodecVariantTagExceptUnit(_o) = _out {
                    *_o = _b.clone();
                }
            }
            CodecVariantTagExceptByEncOwnedVariant::CodecVariantTagExceptQos(_b) => {
                *_out = CodecVariantTagExceptByEncVariantIn::CodecVariantTagExceptQos(Default::default());
                if let CodecVariantTagExceptByEncVariantIn::CodecVariantTagExceptQos(_o) = _out {
                    *_o = _b.clone();
                }
            }
            CodecVariantTagExceptByEncOwnedVariant::CodecVariantTagExceptTimestamp(_b) => {
                *_out = CodecVariantTagExceptByEncVariantIn::CodecVariantTagExceptTimestamp(Default::default());
                if let CodecVariantTagExceptByEncVariantIn::CodecVariantTagExceptTimestamp(_o) = _out {
                    _b.as_borrowed_into(_o);
                }
            }
            CodecVariantTagExceptByEncOwnedVariant::Default { tag, body } => {
                *_out = CodecVariantTagExceptByEncVariantIn::Default { tag: *tag, body: Default::default() };
                if let CodecVariantTagExceptByEncVariantIn::Default { body: _o, .. } = _out {
                    *_o = body.clone();
                }
            }
        }
        
    }
}

// The lent value at any profile `D` that holds its lists: what a decode of a
// frame gives where bytes and text borrow it, `CodecVariantTagExceptByEnc<'a>` being it
// at `Inline` (docs/adr/0077 §7).
#[allow(dead_code)]
impl<'a, D> CodecVariantTagExceptByEncIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecVariantTagExceptByEncLentStorage {
    /// Deep-copy this borrowed zero-copy view into an owned, lifetime-free
    /// [`CodecVariantTagExceptByEncOwned`] held in the given storage profile. Call at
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
    pub fn try_into_owned_in<S: CodecVariantTagExceptByEncFrom<'a>>(self) -> Result<CodecVariantTagExceptByEncOwned<S>, CodecError> {
        Ok(CodecVariantTagExceptByEncOwned {
            body: self.body.try_into_owned_in::<S>()?,
        })
    }

    /// The same projection at the build's default storage profile — growable
    /// where an allocator exists, inline on the heap-free tier.
    pub fn try_into_owned(self) -> Result<CodecVariantTagExceptByEncOwned, CodecError> {
        self.try_into_owned_in()
    }
}

#[allow(dead_code)]
impl<S: CodecVariantTagExceptByEncStorage> CodecVariantTagExceptByEncOwned<S> {
    /// Re-borrow this owned value back into the zero-copy borrowed view —
    /// the inverse of `try_into_owned_in`. `encode` lives only on the
    /// borrowed view (the owned form is read-only), so an owned consumer
    /// reaches it via `as_borrowed` then `encode` / `encode_to_vec`.
    /// Each field is projected by reference — a cheap re-borrow, not a copy.
    pub fn as_borrowed(&self) -> CodecVariantTagExceptByEncIn<::sce_forge_runtime::codec::Lent<'_, S>> {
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
    pub fn as_borrowed_into<'o>(&'o self, _out: &mut CodecVariantTagExceptByEncIn<::sce_forge_runtime::codec::Lent<'o, S>>) {
        self.body.as_borrowed_into(&mut _out.body);
        
    }

    /// Move this value to a different storage profile — growable to inline
    /// when handing it to a path that must not allocate, or inline to
    /// growable when it is leaving that path.
    ///
    /// A checked projection through the borrowed view, not a re-decode: the
    /// bytes are copied once and every destination capacity is enforced, so
    /// a value that cannot fit the target profile is rejected here rather
    /// than truncated.
    pub fn transcode_in<D: for<'x> CodecVariantTagExceptByEncFrom<'x>>(&self) -> Result<CodecVariantTagExceptByEncOwned<D>, CodecError> {
        self.as_borrowed().try_into_owned_in::<D>()
    }
}
