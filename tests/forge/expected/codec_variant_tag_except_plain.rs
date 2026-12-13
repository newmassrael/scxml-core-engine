#![doc = "SCE-MAP: codec_variant_tag_except_plain:8 :: _forge_body"]
// SCE-MAP: codec_variant_tag_except_plain:8 :: _forge_body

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

use super::codec_variant_tag_except_qos::CodecVariantTagExceptQos;
use super::codec_variant_tag_except_unit::CodecVariantTagExceptUnit;

/// A tag `CodecVariantTagExceptPlain` names no arm for, which its default arm holds: a
/// value inside the 8 bits the tag is read from and outside
/// every arm's tag (docs/adr/0065 §6 R3). A default arm is written with the tag
/// it holds and read back as the default arm, so no tag it holds is refused.
/// The tag leaves the bits 0x80 of its field out (`tag-except`,
/// docs/adr/0100 §1.1), so no tag of it sets one of them.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct CodecVariantTagExceptPlainUnknownTag(u8);

#[allow(dead_code)]
impl CodecVariantTagExceptPlainUnknownTag {
    /// `tag` as a tag no arm names, or `None` when it is past the tag's bits,
    /// sets a bit the tag leaves out or is an arm's.
    pub const fn new(tag: u8) -> Option<Self> {
        match tag {
            33 | 66 => None,
            _ if tag & 0x80 != 0 => None,
            _ => Some(Self(tag)),
        }
    }

    /// The tag.
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl ::sce_forge_runtime::codec::UnknownTag for CodecVariantTagExceptPlainUnknownTag {
    const SPACE: ::sce_forge_runtime::codec::TagSpace =
        ::sce_forge_runtime::codec::TagSpace::masked(255, 0x80, &[(33, 33), (66, 66)]);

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
/// What `CodecVariantTagExceptPlainIn` and the codecs it holds ask of a storage profile.
#[allow(dead_code)]
pub trait CodecVariantTagExceptPlainStorage: ::core::fmt::Debug + Clone + PartialEq + super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampStorage {}

impl<S: ::core::fmt::Debug + Clone + PartialEq + super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampStorage> CodecVariantTagExceptPlainStorage for S {}

/// What `CodecVariantTagExceptPlainIn<Lent<'a, D>>` asks of the profile `D`: how it holds
/// the lists of `CodecVariantTagExceptPlain` and of the codecs it holds, since the lent
/// form borrows every byte string and text from the frame (docs/adr/0077 §7).
#[allow(dead_code)]
pub trait CodecVariantTagExceptPlainLentStorage: ::core::fmt::Debug + Clone + PartialEq + super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampLentStorage {}

impl<D: ::core::fmt::Debug + Clone + PartialEq + super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampLentStorage> CodecVariantTagExceptPlainLentStorage for D {}

/// What a decode of a frame of the lifetime `'f` asks of a storage profile
/// beside CodecVariantTagExceptPlainStorage: how it stores each field of that frame.
/// Where the build reads the value by its table, the profile also states
/// itself (CodecVariantTagExceptPlainStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecVariantTagExceptPlainFrom<'f>: CodecVariantTagExceptPlainStorage + super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampFrom<'f> {
    /// Read a `CodecVariantTagExceptPlainIn` through `cursor` in the form the build
    /// gives it: by its table, or by its printed body.
    #[doc(hidden)]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecVariantTagExceptPlainIn<Self>
    where
        Self: Sized;

    /// [`Self::read_by_form`] into `out`, which the read writes over.
    #[doc(hidden)]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecVariantTagExceptPlainIn<Self>)
    where
        Self: Sized;
}

impl<'f, S: CodecVariantTagExceptPlainStorage + super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampFrom<'f>> CodecVariantTagExceptPlainFrom<'f> for S {
    #[inline]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecVariantTagExceptPlainIn<S> {
        CodecVariantTagExceptPlainIn::<S>::read(cursor)
    }

    #[inline]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecVariantTagExceptPlainIn<S>) {
        CodecVariantTagExceptPlainIn::<S>::read_into(cursor, out);
    }
}

/// What a table of `CodecVariantTagExceptPlainIn`, or of a codec it holds, asks of a
/// storage profile beside CodecVariantTagExceptPlainStorage: that the profile and the
/// container of each field state their layouts (docs/adr/0180, D2). The impls
/// that read and write a value by its table ask it, and no public signature
/// does; the profile holds every codec its build keeps printed without it.
#[allow(dead_code)]
pub trait CodecVariantTagExceptPlainStated: CodecVariantTagExceptPlainStorage + ::sce_forge_runtime::table::StatedProfile + super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampStated {}

impl<S: CodecVariantTagExceptPlainStorage + ::sce_forge_runtime::table::StatedProfile + super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampStated> CodecVariantTagExceptPlainStated for S {}

/// What an encode of `CodecVariantTagExceptPlainIn` asks of a storage profile beside
/// CodecVariantTagExceptPlainStorage: that each codec it holds is written at the profile
/// too, and where the build writes the value by its table, that the profile
/// states itself (CodecVariantTagExceptPlainStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecVariantTagExceptPlainWrite: CodecVariantTagExceptPlainStorage + super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampWrite {
    /// Write `value` into `w` in the form the build gives it: by its table,
    /// or by its printed body, with the flags a parent sets where the codec
    /// has any (docs/adr/0180, D5).
    #[doc(hidden)]
    fn write_by_form<K: SceSink>(value: &CodecVariantTagExceptPlainIn<Self>, w: &mut K, over: &CodecVariantTagExceptPlainOverrides) -> Result<(), K::Error>
    where
        Self: Sized;
}

impl<S: CodecVariantTagExceptPlainStorage + super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampWrite> CodecVariantTagExceptPlainWrite for S {
    #[inline]
    fn write_by_form<K: SceSink>(value: &CodecVariantTagExceptPlainIn<S>, w: &mut K, over: &CodecVariantTagExceptPlainOverrides) -> Result<(), K::Error> {
        CodecVariantTagExceptPlainWire::write_printed_in(value, w, over)
    }
}
// `CodecVariantTagExceptPlainIn<S>` is the one value this codec has, at the storage
// profile `S` (docs/adr/0077 §7). `CodecVariantTagExceptPlain<'a>` is it on `Lent`, which
// borrows bytes and text from the frame, and `CodecVariantTagExceptPlainOwned<S>` names it
// at a profile that holds them.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
pub struct CodecVariantTagExceptPlainIn<S: CodecVariantTagExceptPlainStorage> {
    pub header: u8,
    pub body: CodecVariantTagExceptPlainVariantIn<S>,
}

/// The eager form: bytes and text borrowed from the frame, lists held inline.
#[allow(dead_code)]
pub type CodecVariantTagExceptPlain<'a> = CodecVariantTagExceptPlainIn<::sce_forge_runtime::codec::Lent<'a>>;

/// The value at a profile that holds its bytes and text.
#[allow(dead_code)]
pub type CodecVariantTagExceptPlainOwned<S = ::sce_forge_runtime::codec::DefaultStorage> = CodecVariantTagExceptPlainIn<S>;

impl<S: CodecVariantTagExceptPlainStorage> Default for CodecVariantTagExceptPlainIn<S> {
    fn default() -> Self {
        Self {
            header: Default::default(),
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
pub enum CodecVariantTagExceptPlainVariantIn<S: CodecVariantTagExceptPlainStorage> {
    CodecVariantTagExceptQos(CodecVariantTagExceptQos) = 0,
    CodecVariantTagExceptTimestamp(CodecVariantTagExceptTimestampOwned<S>) = 1,
    Default {
        tag: CodecVariantTagExceptPlainUnknownTag,
        body: CodecVariantTagExceptUnit,
    } = 2,
}

#[allow(dead_code)]
pub type CodecVariantTagExceptPlainVariant<'a> = CodecVariantTagExceptPlainVariantIn<::sce_forge_runtime::codec::Lent<'a>>;

#[allow(dead_code)]
pub type CodecVariantTagExceptPlainOwnedVariant<S = ::sce_forge_runtime::codec::DefaultStorage> = CodecVariantTagExceptPlainVariantIn<S>;

impl<S: CodecVariantTagExceptPlainStorage> Default for CodecVariantTagExceptPlainVariantIn<S> {
    fn default() -> Self {
        // RFC variant-default-uniformity: pick the declared default
        // arm (`<sce:arm default="true"/>`) so a freshly-constructed
        // envelope round-trips byte-exactly through `encode() ->
        // decode()` — pairs with the inner codec's `<sce:flag value=>`
        // -baked `Default::default()` to close the dispatch loop.
        Self::CodecVariantTagExceptQos(CodecVariantTagExceptQos::default())
    }
}

#[allow(dead_code)]
impl<S: CodecVariantTagExceptPlainStorage> CodecVariantTagExceptPlainIn<S> {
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
    pub fn decode<'f>(cursor: &mut SceCursor<'f>) -> Result<Self, CodecError> where S: CodecVariantTagExceptPlainFrom<'f> {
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
    pub fn decode_into<'f>(cursor: &mut SceCursor<'f>, _out: &mut Self) -> Result<(), CodecError> where S: CodecVariantTagExceptPlainFrom<'f> {
        cursor.read_frame(|cursor| Self::read_into(cursor, _out))
    }

    /// Read the frame through `cursor`, the frame's reader, into `_out`: every
    /// read total, each refusal recorded in the reader and the first of them
    /// the frame's verdict, which the reader says once the frame is read
    /// (docs/adr/0128). A codec that embeds or dispatches to this one reads it
    /// through its own reader, so one frame has one verdict, and through this
    /// one function, out of line where the set reads it from two sites or more
    /// so that no site holds a copy (docs/adr/0136, docs/adr/0137).
    pub fn read_into<'f>(cursor: &mut SceReader<'f>, _out: &mut Self) where S: CodecVariantTagExceptPlainFrom<'f> {
        // Decode fixed prefix (RFC §synth-5-B variant primitive: fields
        // sit before the variant suffix on the wire).
        let raw = cursor.take_array::<1>();
        let header = raw[0];
        // Dispatch on the tag field; each arm reads its body codec from the
        // reader where `_out.body` holds it, so no arm body is returned up
        // through the variant wrapper (docs/adr/0049). An arm is installed,
        // holding its body's default, only where `_out.body` holds another
        // arm: a destination that holds the arm already, as one a caller
        // reads frame after frame into does, is read into as it is, every
        // field of the body written by its read (docs/adr/0128). The default
        // arm (when declared) carries the runtime tag value so encode can
        // round-trip it back onto the wire.
        match header & 0x7F {
            33u8 => {
                if !matches!(_out.body, CodecVariantTagExceptPlainVariantIn::CodecVariantTagExceptQos(_)) {
                    _out.body = CodecVariantTagExceptPlainVariantIn::CodecVariantTagExceptQos(CodecVariantTagExceptQos::default());
                }
                if let CodecVariantTagExceptPlainVariantIn::CodecVariantTagExceptQos(_b) = &mut _out.body {
                    CodecVariantTagExceptQos::read_into(cursor, _b);
                }
            }
            66u8 => {
                if !matches!(_out.body, CodecVariantTagExceptPlainVariantIn::CodecVariantTagExceptTimestamp(_)) {
                    _out.body = CodecVariantTagExceptPlainVariantIn::CodecVariantTagExceptTimestamp(CodecVariantTagExceptTimestampOwned::<S>::default());
                }
                if let CodecVariantTagExceptPlainVariantIn::CodecVariantTagExceptTimestamp(_b) = &mut _out.body {
                    CodecVariantTagExceptTimestampOwned::<S>::read_into(cursor, _b);
                }
            }
            other => {
                if let CodecVariantTagExceptPlainVariantIn::Default { tag, .. } = &mut _out.body {
                    *tag = CodecVariantTagExceptPlainUnknownTag(other);
                } else {
                    _out.body = CodecVariantTagExceptPlainVariantIn::Default {
                        tag: CodecVariantTagExceptPlainUnknownTag(other),
                        body: CodecVariantTagExceptUnit::default(),
                    };
                }
                if let CodecVariantTagExceptPlainVariantIn::Default { body: _b, .. } = &mut _out.body {
                    CodecVariantTagExceptUnit::read_into(cursor, _b);
                }
            }
        }
        _out.header = header;

    }

    /// [`Self::read_into`] of a value of its own: a list's entry, which the
    /// list then holds.
    pub fn read<'f>(cursor: &mut SceReader<'f>) -> Self where S: CodecVariantTagExceptPlainFrom<'f> {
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
    pub fn ext_id(&self) -> u8 {
        self.header & 0x0F
    }

    pub fn set_ext_id(&mut self, v: u8) {
        self.header = (self.header & !0x0F) | (v & 0x0F);
    }

    pub fn m(&self) -> bool {
        (self.header & 0x10) != 0
    }

    pub fn set_m(&mut self, v: bool) {
        if v {
            self.header |= 0x10;
        } else {
            self.header &= !0x10;
        }
    }

    pub fn enc(&self) -> u8 {
        (self.header >> 5) & 0x03
    }

    pub fn set_enc(&mut self, v: u8) {
        self.header = (self.header & !0x60) | ((v & 0x03) << 5);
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

    /// The largest frame of this codec: no value encodes to more bytes.
    /// What `encode_to_vec` reserves, and the size of a caller-owned
    /// `SliceSink` that holds every frame.
    pub const MAX_ENCODED_BYTES: usize = 26;

    /// Encode `self` into the caller-owned sink. Every value has a frame
    /// (docs/adr/0065), so the only error is the sink's own:
    /// `CodecError::BufferOverflow` from a bounded sink when the destination
    /// has insufficient remaining capacity, and none from a sink that cannot
    /// refuse (`VecSink`, `CountSink`).
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> where S: CodecVariantTagExceptPlainWrite {
        CodecVariantTagExceptPlainWire::encode_form(self, w)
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
        pub fn encode_to_vec(&self) -> Vec<u8> where S: CodecVariantTagExceptPlainWrite {
            let mut _sce_v: Vec<u8> = Vec::with_capacity(Self::MAX_ENCODED_BYTES);
            let Ok(()) = self.encode(&mut VecSink::new(&mut _sce_v));
            _sce_v
        }
    }
}

/// The arm of `CodecVariantTagExceptPlain`'s variant a value holds, each arm's body as the
/// source it says. The tag is not among them: `CodecVariantTagExceptPlain` derives it from
/// the arm, as it derives a length, and a default arm presents the tag
/// it could not name.
// A default arm's tag is read by the codec that embeds this one and
// derives its own carrier bits from the arm, which not every build uses.
#[allow(dead_code)]
pub enum CodecVariantTagExceptPlainVariantForm<'s, A0: ?Sized, A1: ?Sized, D: ?Sized> {
    CodecVariantTagExceptQos(&'s A0),
    CodecVariantTagExceptTimestamp(&'s A1),
    Default { tag: CodecVariantTagExceptPlainUnknownTag, body: &'s D },
}

impl<'s, A0: ?Sized, A1: ?Sized, D: ?Sized> CodecVariantTagExceptPlainVariantForm<'s, A0, A1, D> {
    /// The tag of the arm this is: the value the document gives a known
    /// arm, and the tag a default arm holds. It is the tag the encode
    /// writes, or the one a caller hands the decode for a variant whose
    /// wire form carries none.
    pub fn tag(&self) -> u8 {
        match self {
            Self::CodecVariantTagExceptQos(_) => 33,
            Self::CodecVariantTagExceptTimestamp(_) => 66,
            Self::Default { tag, .. } => tag.get(),
        }
    }
}

/// Flags of `CodecVariantTagExceptPlain` a parent sets in place of the ones a value presents:
/// the end flag of a chain whose entries are `CodecVariantTagExceptPlain`, which the chain
/// derives from where an entry stands.
#[doc(hidden)]
#[derive(Debug, Default, Clone, Copy)]
pub struct CodecVariantTagExceptPlainOverrides {
    /// The `Z` flag of `header`, when a parent sets it.
    pub header_z: Option<bool>,
}

#[allow(dead_code)]
impl CodecVariantTagExceptPlainOverrides {
    /// Sets `Z` of `header` and nothing else.
    #[allow(clippy::needless_update)]
    pub fn header_z(value: bool) -> Self {
        Self { header_z: Some(value), ..Self::default() }
    }
}

// ── Form (docs/adr/0180, D5) ─────────────────────────────────────────
/// What a form of `CodecVariantTagExceptPlain` says beside the arm of its variant: its presented
/// fields, which the entry of an arm (`CodecVariantTagExceptPlainWire::encode_{arm}`) reads
/// apart from the arm's body (docs/adr/0171).
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecVariantTagExceptPlainSource`], by filling the
/// parts ([`CodecVariantTagExceptPlainParts::of`]).
#[doc(hidden)]
pub trait CodecVariantTagExceptPlainEnvelopeForm: ::sce_forge_runtime::__private::Form {
    /// The `header` field.
    fn header(&self) -> u8;
}

/// The forms of `CodecVariantTagExceptPlain` its printed body writes: their fields
/// ([`CodecVariantTagExceptPlainEnvelopeForm`]) and the arm of the variant each holds, written by the
/// form the build gives the codec.
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecVariantTagExceptPlainSource`], by filling the
/// parts ([`CodecVariantTagExceptPlainParts::of`]).
#[doc(hidden)]
pub trait CodecVariantTagExceptPlainForm: CodecVariantTagExceptPlainEnvelopeForm {
    /// The arm of the variant this value holds.
    fn body(&self) -> CodecVariantTagExceptPlainVariantForm<'_, impl super::codec_variant_tag_except_qos::CodecVariantTagExceptQosForm, impl super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampForm, impl super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm>;

    /// [`Self::write_form`] with the flags a parent sets in place of the
    /// ones the value holds.
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecVariantTagExceptPlainOverrides) -> Result<(), K::Error>;

    /// Write the value into `w` by the form the build gives the codec: its
    /// printed body, or its table. A parent writes a value it holds
    /// through this, whatever form the value is in.
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        self.write_form_in(w, &CodecVariantTagExceptPlainOverrides::default())
    }

    /// The value read into the parts ([`CodecVariantTagExceptPlainParts`]), handed to `then`: the
    /// one form the printed body of a codec that lowers its values writes
    /// (docs/adr/0058).
    fn lowered<R>(&self, then: impl FnOnce(&CodecVariantTagExceptPlainParts<'_>) -> R) -> R;
}

impl<T: CodecVariantTagExceptPlainEnvelopeForm + ?Sized> CodecVariantTagExceptPlainEnvelopeForm for &T {
    fn header(&self) -> u8 {
        (**self).header()
    }
}

impl<T: CodecVariantTagExceptPlainForm + ?Sized> CodecVariantTagExceptPlainForm for &T {
    fn body(&self) -> CodecVariantTagExceptPlainVariantForm<'_, impl super::codec_variant_tag_except_qos::CodecVariantTagExceptQosForm, impl super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampForm, impl super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm> {
        (**self).body()
    }
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecVariantTagExceptPlainOverrides) -> Result<(), K::Error> {
        (**self).write_form_in(w, over)
    }
    fn lowered<R>(&self, then: impl FnOnce(&CodecVariantTagExceptPlainParts<'_>) -> R) -> R {
        (**self).lowered(then)
    }
}

// ── Source (ADR 0058) ────────────────────────────────────────────────
/// What a value of `CodecVariantTagExceptPlain` says beside the arm of its variant: its presented
/// fields, each in the type its parts hold it in.
/// A consumer's type implements it, and its value reaches the encode through
/// the parts it fills ([`CodecVariantTagExceptPlainParts::of`]), the one way in. A length, a count or
/// the flag a gated field is announced by is not among them; the encode
/// computes those from what is.
pub trait CodecVariantTagExceptPlainEnvelopeSource {
    /// The `header` field.
    fn header(&self) -> u8;
}

/// What a value of `CodecVariantTagExceptPlain` says: its presented fields ([`CodecVariantTagExceptPlainEnvelopeSource`]) and
/// the arm of its variant it holds, as its parts hold it.
pub trait CodecVariantTagExceptPlainSource: CodecVariantTagExceptPlainEnvelopeSource {
    /// The arm of the variant this value holds.
    fn body(&self) -> CodecVariantTagExceptPlainPartsBody<'_>;
}

/// The arm of `CodecVariantTagExceptPlain`'s variant that [`CodecVariantTagExceptPlainParts`] holds, its body in place.
// The arms hold bodies of different sizes in place, as the value's enum
// does, which a table reads by its layout.
#[allow(dead_code, clippy::large_enum_variant)]
#[repr(C, u8)]
#[derive(Debug, Clone)]
pub enum CodecVariantTagExceptPlainPartsBody<'a> {
    CodecVariantTagExceptQos(super::codec_variant_tag_except_qos::CodecVariantTagExceptQosParts) = 0,
    CodecVariantTagExceptTimestamp(super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampParts<'a>) = 1,
    /// The tag the grammar could not name, and the body it holds.
    Default { tag: CodecVariantTagExceptPlainUnknownTag, body: super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitParts } = 2,
}

/// A value of `CodecVariantTagExceptPlain` held in the types a caller already has, which the
/// encode alone reads (docs/adr/0180, D5): each list a slice of its
/// entries' parts within its bound, each body its own parts in place and
/// each byte string a run of slices. A consumer's value is read into it
/// by [`Self::of`], the one way it reaches the encode.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecVariantTagExceptPlainParts<'a> {
    /// The `header` field.
    pub header: u8,
    /// The arm of the variant this value holds.
    pub body: CodecVariantTagExceptPlainPartsBody<'a>,
}

/// The fields of [`CodecVariantTagExceptPlainParts`] beside the arm of the variant, in the same
/// types: what the entry of an arm is handed with that arm's body
/// (docs/adr/0171).
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecVariantTagExceptPlainEnvelopeParts {
    /// The `header` field.
    pub header: u8,
}

impl<'a> ::sce_forge_runtime::__private::Form for CodecVariantTagExceptPlainParts<'a> {}

impl ::sce_forge_runtime::__private::Form for CodecVariantTagExceptPlainEnvelopeParts {}

impl<'a> CodecVariantTagExceptPlainEnvelopeForm for CodecVariantTagExceptPlainParts<'a> {
    fn header(&self) -> u8 {
        self.header
    }
}

impl<'a> CodecVariantTagExceptPlainForm for CodecVariantTagExceptPlainParts<'a> {
    fn body(&self) -> CodecVariantTagExceptPlainVariantForm<'_, impl super::codec_variant_tag_except_qos::CodecVariantTagExceptQosForm, impl super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampForm, impl super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm> {
        match &self.body {
            CodecVariantTagExceptPlainPartsBody::CodecVariantTagExceptQos(_b) => CodecVariantTagExceptPlainVariantForm::CodecVariantTagExceptQos(_b),
            CodecVariantTagExceptPlainPartsBody::CodecVariantTagExceptTimestamp(_b) => CodecVariantTagExceptPlainVariantForm::CodecVariantTagExceptTimestamp(_b),
            CodecVariantTagExceptPlainPartsBody::Default { tag, body } => CodecVariantTagExceptPlainVariantForm::Default { tag: *tag, body },
        }
    }
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecVariantTagExceptPlainOverrides) -> Result<(), K::Error> {
        CodecVariantTagExceptPlainWire::write_printed_in(self, w, over)
    }
    fn lowered<R>(&self, then: impl FnOnce(&CodecVariantTagExceptPlainParts<'_>) -> R) -> R {
        then(self)
    }
}

impl CodecVariantTagExceptPlainEnvelopeForm for CodecVariantTagExceptPlainEnvelopeParts {
    fn header(&self) -> u8 {
        self.header
    }
}

#[allow(dead_code)]
impl<'a> CodecVariantTagExceptPlainParts<'a> {
    /// The parts of what `src` says, each accessor of [`CodecVariantTagExceptPlainSource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecVariantTagExceptPlainSource + ?Sized>(src: &'a S) -> Self {
        Self {
            header: src.header(),
            body: src.body(),
        }
    }

    /// Encode the parts into the caller-owned sink: the bytes the codec's
    /// `encode` writes for the value they hold, by the form the build gives
    /// the codec.
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecVariantTagExceptPlainWire::encode_form(self, w)
    }
}

#[allow(dead_code)]
impl CodecVariantTagExceptPlainEnvelopeParts {
    /// The parts of what `src` says, each accessor of [`CodecVariantTagExceptPlainEnvelopeSource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecVariantTagExceptPlainEnvelopeSource + ?Sized>(src: &S) -> Self {
        Self {
            header: src.header(),
        }
    }
}

#[allow(dead_code)]
impl<'a> CodecVariantTagExceptPlainParts<'a> {
    /// The least value of `CodecVariantTagExceptPlain`'s parts: every number zero, every
    /// element a gate decides absent, every list, byte string and text
    /// empty, each body its own least value and the arm of the variant
    /// whose body has one (docs/adr/0180, amendment of 2026-12-13). A
    /// constant, which a writer fills a place no read reads with, as a
    /// slot of a list it stages: the build decided each fact a
    /// constructor of it would check.
    pub const VACANT: Self = Self {
        header: 0,
        body: CodecVariantTagExceptPlainPartsBody::CodecVariantTagExceptQos(<super::codec_variant_tag_except_qos::CodecVariantTagExceptQosParts>::VACANT),
    };
}

impl<S: CodecVariantTagExceptPlainWrite> ::sce_forge_runtime::__private::Form for CodecVariantTagExceptPlainOwned<S> {}

impl<S: CodecVariantTagExceptPlainWrite> CodecVariantTagExceptPlainEnvelopeForm for CodecVariantTagExceptPlainOwned<S> {
    fn header(&self) -> u8 {
        self.header
    }
}

impl<S: CodecVariantTagExceptPlainWrite> CodecVariantTagExceptPlainForm for CodecVariantTagExceptPlainOwned<S> {
    fn body(&self) -> CodecVariantTagExceptPlainVariantForm<'_, impl super::codec_variant_tag_except_qos::CodecVariantTagExceptQosForm, impl super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampForm, impl super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm> {
        match &self.body {
            CodecVariantTagExceptPlainOwnedVariant::CodecVariantTagExceptQos(_b) => CodecVariantTagExceptPlainVariantForm::CodecVariantTagExceptQos(_b),
            CodecVariantTagExceptPlainOwnedVariant::CodecVariantTagExceptTimestamp(_b) => CodecVariantTagExceptPlainVariantForm::CodecVariantTagExceptTimestamp(_b),
            CodecVariantTagExceptPlainOwnedVariant::Default { tag, body } => CodecVariantTagExceptPlainVariantForm::Default { tag: *tag, body },
        }
    }
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecVariantTagExceptPlainOverrides) -> Result<(), K::Error> {
        CodecVariantTagExceptPlainWire::write_printed_in(self, w, over)
    }
    fn lowered<R>(&self, then: impl FnOnce(&CodecVariantTagExceptPlainParts<'_>) -> R) -> R {
        match &self.body {
            CodecVariantTagExceptPlainOwnedVariant::CodecVariantTagExceptQos(_b) => super::codec_variant_tag_except_qos::CodecVariantTagExceptQosForm::lowered(_b, |_p| then(&CodecVariantTagExceptPlainParts { header: self.header, body: CodecVariantTagExceptPlainPartsBody::CodecVariantTagExceptQos(_p.clone()) })),
            CodecVariantTagExceptPlainOwnedVariant::CodecVariantTagExceptTimestamp(_b) => super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampForm::lowered(_b, |_p| then(&CodecVariantTagExceptPlainParts { header: self.header, body: CodecVariantTagExceptPlainPartsBody::CodecVariantTagExceptTimestamp(_p.clone()) })),
            CodecVariantTagExceptPlainOwnedVariant::Default { tag, body: _b } => super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm::lowered(_b, |_p| then(&CodecVariantTagExceptPlainParts { header: self.header, body: CodecVariantTagExceptPlainPartsBody::Default { tag: *tag, body: _p.clone() } })),
        }
    }
}

/// The codec `CodecVariantTagExceptPlain` itself: what writes a form of its value (its value,
/// its view or its parts, [`CodecVariantTagExceptPlainParts`]), holding no value and naming no
/// storage profile. A parent and every form write through it, so a
/// profile that cannot hold some field is never asked for here
/// (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecVariantTagExceptPlainWire;

#[allow(dead_code)]
impl CodecVariantTagExceptPlainWire {
    /// Encode the value `src` holds into the caller-owned sink: the bytes
    /// `CodecVariantTagExceptPlain::encode` writes for it. A length, a count or a gate flag is
    /// computed from what
    /// `src` holds. Every value `src` can hold has a frame, so the
    /// only error is the sink's (docs/adr/0065).
    pub fn encode_form<S: CodecVariantTagExceptPlainForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed(src, w)
    }

    /// The tag of the arm `src` holds ([`CodecVariantTagExceptPlainVariantForm::tag`]).
    pub fn tag_of<S: CodecVariantTagExceptPlainForm + ?Sized>(src: &S) -> u8 {
        src.body().tag()
    }

    /// [`Self::encode_form`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_printed<S: CodecVariantTagExceptPlainForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed_in(src, w, &CodecVariantTagExceptPlainOverrides::default())
    }

    /// [`Self::write_printed`] with the flags a parent sets in place of the
    /// ones `src` holds. `src` is read once into its parts, whatever form
    /// it is in, and the wire is written from that one form
    /// (`write_parts_in`).
    #[doc(hidden)]
    pub fn write_printed_in<S: CodecVariantTagExceptPlainForm + ?Sized, K: SceSink>(src: &S, w: &mut K, over: &CodecVariantTagExceptPlainOverrides) -> Result<(), K::Error> {
        src.lowered(|_p| Self::write_parts_in(_p, w, over))
    }

    /// The wire of `src`, the one form every form of this codec is read
    /// into: one writer for each sink, however many forms are written. It is
    /// out of line unless every write is asked inlined (`--inline-encode`):
    /// inlined into `write_printed_in`, it is copied into each form.
    #[inline(never)]
    fn write_parts_in<K: SceSink>(src: &CodecVariantTagExceptPlainParts<'_>, w: &mut K, over: &CodecVariantTagExceptPlainOverrides) -> Result<(), K::Error> {
        let _d_header: u8 = src.body().tag();
        let mut _c_header: u8 = (src.header() & !0x7F) | _d_header;
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        w.write_u8(_c_header)?;
        match src.body() {
            CodecVariantTagExceptPlainVariantForm::CodecVariantTagExceptQos(_b) => super::codec_variant_tag_except_qos::CodecVariantTagExceptQosForm::write_form(_b, w)?,
            CodecVariantTagExceptPlainVariantForm::CodecVariantTagExceptTimestamp(_b) => super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampForm::write_form(_b, w)?,
            CodecVariantTagExceptPlainVariantForm::Default { body: _b, .. } => super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm::write_form(_b, w)?,
        }
        Ok(())
    }

    /// The bytes [`Self::encode_form`] writes for `src`, found without
    /// writing them: the sum of the widths of its fields, each codec it
    /// holds by its own `size_of` (docs/adr/0200).
    #[inline]
    pub fn size_of<S: CodecVariantTagExceptPlainForm + ?Sized>(src: &S) -> usize {
        Self::size_of_in(src, &CodecVariantTagExceptPlainOverrides::default())
    }

    /// [`Self::size_of`] with the flags a parent sets in place of the
    /// ones `src` holds, the size of `write_printed_in`.
    pub fn size_of_in<S: CodecVariantTagExceptPlainForm + ?Sized>(src: &S, over: &CodecVariantTagExceptPlainOverrides) -> usize {
        src.lowered(|_p| Self::size_parts(_p, over))
    }

    /// The bytes the parts writer writes for the parts `src`.
    #[allow(unused_variables, unused_assignments)]
    fn size_parts(src: &CodecVariantTagExceptPlainParts<'_>, over: &CodecVariantTagExceptPlainOverrides) -> usize {
        let mut _n: usize = 0;
        let _d_header: u8 = src.body().tag();
        let mut _c_header: u8 = (src.header() & !0x7F) | _d_header;
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        _n += 1;
        _n += match src.body() {
            CodecVariantTagExceptPlainVariantForm::CodecVariantTagExceptQos(_b) => super::codec_variant_tag_except_qos::CodecVariantTagExceptQosWire::size_of(_b),
            CodecVariantTagExceptPlainVariantForm::CodecVariantTagExceptTimestamp(_b) => super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampWire::size_of(_b),
            CodecVariantTagExceptPlainVariantForm::Default { body: _b, .. } => super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitWire::size_of(_b),
        };
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecVariantTagExceptPlainPartsBody::CodecVariantTagExceptQos`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_variant_tag_except_qos<K: SceSink>(src: &CodecVariantTagExceptPlainEnvelopeParts, body: &super::codec_variant_tag_except_qos::CodecVariantTagExceptQosParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_variant_tag_except_qos(src, body, w)
    }

    /// [`Self::encode_codec_variant_tag_except_qos`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_variant_tag_except_qos<K: SceSink>(src: &CodecVariantTagExceptPlainEnvelopeParts, body: &super::codec_variant_tag_except_qos::CodecVariantTagExceptQosParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_variant_tag_except_qos_in(src, body, w, &CodecVariantTagExceptPlainOverrides::default())
    }

    /// [`Self::write_codec_variant_tag_except_qos`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_variant_tag_except_qos_in<K: SceSink>(src: &CodecVariantTagExceptPlainEnvelopeParts, body: &super::codec_variant_tag_except_qos::CodecVariantTagExceptQosParts, w: &mut K, over: &CodecVariantTagExceptPlainOverrides) -> Result<(), K::Error> {
        Self::write_parts_in(&CodecVariantTagExceptPlainParts { header: src.header, body: CodecVariantTagExceptPlainPartsBody::CodecVariantTagExceptQos(body.clone()) }, w, over)
    }

    /// The bytes [`Self::write_codec_variant_tag_except_qos`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_variant_tag_except_qos(src: &CodecVariantTagExceptPlainEnvelopeParts, body: &super::codec_variant_tag_except_qos::CodecVariantTagExceptQosParts) -> usize {
        Self::size_parts(&CodecVariantTagExceptPlainParts { header: src.header, body: CodecVariantTagExceptPlainPartsBody::CodecVariantTagExceptQos(body.clone()) }, &CodecVariantTagExceptPlainOverrides::default())
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecVariantTagExceptPlainPartsBody::CodecVariantTagExceptTimestamp`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_variant_tag_except_timestamp<K: SceSink>(src: &CodecVariantTagExceptPlainEnvelopeParts, body: &super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_variant_tag_except_timestamp(src, body, w)
    }

    /// [`Self::encode_codec_variant_tag_except_timestamp`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_variant_tag_except_timestamp<K: SceSink>(src: &CodecVariantTagExceptPlainEnvelopeParts, body: &super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_variant_tag_except_timestamp_in(src, body, w, &CodecVariantTagExceptPlainOverrides::default())
    }

    /// [`Self::write_codec_variant_tag_except_timestamp`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_variant_tag_except_timestamp_in<K: SceSink>(src: &CodecVariantTagExceptPlainEnvelopeParts, body: &super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampParts<'_>, w: &mut K, over: &CodecVariantTagExceptPlainOverrides) -> Result<(), K::Error> {
        Self::write_parts_in(&CodecVariantTagExceptPlainParts { header: src.header, body: CodecVariantTagExceptPlainPartsBody::CodecVariantTagExceptTimestamp(body.clone()) }, w, over)
    }

    /// The bytes [`Self::write_codec_variant_tag_except_timestamp`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_variant_tag_except_timestamp(src: &CodecVariantTagExceptPlainEnvelopeParts, body: &super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampParts<'_>) -> usize {
        Self::size_parts(&CodecVariantTagExceptPlainParts { header: src.header, body: CodecVariantTagExceptPlainPartsBody::CodecVariantTagExceptTimestamp(body.clone()) }, &CodecVariantTagExceptPlainOverrides::default())
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the default arm, whose tag is `tag`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_default<K: SceSink>(src: &CodecVariantTagExceptPlainEnvelopeParts, tag: CodecVariantTagExceptPlainUnknownTag, body: &super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_default(src, tag, body, w)
    }

    /// [`Self::encode_default`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_default<K: SceSink>(src: &CodecVariantTagExceptPlainEnvelopeParts, tag: CodecVariantTagExceptPlainUnknownTag, body: &super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_default_in(src, tag, body, w, &CodecVariantTagExceptPlainOverrides::default())
    }

    /// [`Self::write_default`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_default_in<K: SceSink>(src: &CodecVariantTagExceptPlainEnvelopeParts, tag: CodecVariantTagExceptPlainUnknownTag, body: &super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitParts, w: &mut K, over: &CodecVariantTagExceptPlainOverrides) -> Result<(), K::Error> {
        Self::write_parts_in(&CodecVariantTagExceptPlainParts { header: src.header, body: CodecVariantTagExceptPlainPartsBody::Default { tag, body: body.clone() } }, w, over)
    }

    /// The bytes [`Self::write_default`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_default(src: &CodecVariantTagExceptPlainEnvelopeParts, tag: CodecVariantTagExceptPlainUnknownTag, body: &super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitParts) -> usize {
        Self::size_parts(&CodecVariantTagExceptPlainParts { header: src.header, body: CodecVariantTagExceptPlainPartsBody::Default { tag, body: body.clone() } }, &CodecVariantTagExceptPlainOverrides::default())
    }
}

impl<S: CodecVariantTagExceptPlainForm + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S> for CodecVariantTagExceptPlainWire {
    type Error<E> = E;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> where CodecError: From<K::Error> {
        <S as CodecVariantTagExceptPlainForm>::write_form(src, w)
    }

    #[inline]
    fn size(src: &S) -> Result<usize, Self::Error<::core::convert::Infallible>> {
        Ok(Self::size_of(src))
    }
}

#[allow(dead_code)]
impl CodecVariantTagExceptPlainWire {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: CodecVariantTagExceptPlainForm + ?Sized>(src: &S) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: CodecVariantTagExceptPlainForm + ?Sized>(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        <S as CodecVariantTagExceptPlainForm>::write_form(src, &mut sink)?;
        Ok(sink.position())
    }
}


// ── Owned projection (storage-parameterised native form) ─────────────
// `CodecVariantTagExceptPlain<'a>` above is a zero-copy view borrowing the decode
// buffer. Consumers that persist a decoded value beyond the buffer's
// lifetime — including the self-contained bounded-collection that stores
// elements by value — call `.try_into_owned()` for this lifetime-free
// `CodecVariantTagExceptPlainOwned`. The rkyv-style Archived(borrowed) ↔ native
// (owned) split, both generated from the one SCXML source (SSOT).
//
// The owned form is parameterised by a storage profile rather than fixed at
// build-configuration time: `CodecVariantTagExceptPlainOwned<Heap>` holds growable
// containers with the declared capacities advisory, `CodecVariantTagExceptPlainOwned<Inline>`
// holds every field inline at its declared capacity and never allocates, and
// both exist in the same binary. `CodecVariantTagExceptPlainOwned` alone is the build's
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
// `let v: CodecVariantTagExceptPlainOwned = CodecVariantTagExceptPlainOwned { .. };`
// — because the fields reach the profile through its associated container
// types, which cannot be run backwards to recover the profile from a value.
// Naming it once is also what lets each field's container infer, so no call
// site repeats a capacity. A capacity is not in this file at all except as
// what `Inline` holds: a deployment answers for the same tags from its own.

#[allow(dead_code)]
impl<'a, D> CodecVariantTagExceptPlainVariantIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecVariantTagExceptPlainLentStorage {
    /// Deep-copy this borrowed variant body into its owned mirror at the
    /// given storage profile. Fallible because a borrowed arm body's own
    /// projection re-checks its declared capacities (the same bounds decode
    /// enforces) — on the growable profile no check can fire.
    pub fn try_into_owned_in<S: CodecVariantTagExceptPlainFrom<'a>>(self) -> Result<CodecVariantTagExceptPlainOwnedVariant<S>, CodecError> {
        Ok(match self {
            Self::CodecVariantTagExceptQos(_b) => CodecVariantTagExceptPlainOwnedVariant::CodecVariantTagExceptQos(_b),
            Self::CodecVariantTagExceptTimestamp(_b) => CodecVariantTagExceptPlainOwnedVariant::CodecVariantTagExceptTimestamp(_b.try_into_owned_in::<S>()?),
            Self::Default { tag, body } => CodecVariantTagExceptPlainOwnedVariant::Default { tag, body },
        })
    }

    /// The same projection at the build's default storage profile.
    pub fn try_into_owned(self) -> Result<CodecVariantTagExceptPlainOwnedVariant, CodecError> {
        self.try_into_owned_in()
    }
}

#[allow(dead_code)]
impl<S: CodecVariantTagExceptPlainStorage> CodecVariantTagExceptPlainOwnedVariant<S> {
    /// Re-borrow this owned variant body back into its borrowed mirror —
    /// the inverse of the projection above. Reuses the borrowed view's
    /// single `encode`; the owned form deliberately carries no encode of
    /// its own.
    pub fn as_borrowed(&self) -> CodecVariantTagExceptPlainVariantIn<::sce_forge_runtime::codec::Lent<'_, S>> {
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
    pub fn as_borrowed_into<'o>(&'o self, _out: &mut CodecVariantTagExceptPlainVariantIn<::sce_forge_runtime::codec::Lent<'o, S>>) {
        match self {
            CodecVariantTagExceptPlainOwnedVariant::CodecVariantTagExceptQos(_b) => {
                *_out = CodecVariantTagExceptPlainVariantIn::CodecVariantTagExceptQos(Default::default());
                if let CodecVariantTagExceptPlainVariantIn::CodecVariantTagExceptQos(_o) = _out {
                    *_o = _b.clone();
                }
            }
            CodecVariantTagExceptPlainOwnedVariant::CodecVariantTagExceptTimestamp(_b) => {
                *_out = CodecVariantTagExceptPlainVariantIn::CodecVariantTagExceptTimestamp(Default::default());
                if let CodecVariantTagExceptPlainVariantIn::CodecVariantTagExceptTimestamp(_o) = _out {
                    _b.as_borrowed_into(_o);
                }
            }
            CodecVariantTagExceptPlainOwnedVariant::Default { tag, body } => {
                *_out = CodecVariantTagExceptPlainVariantIn::Default { tag: *tag, body: Default::default() };
                if let CodecVariantTagExceptPlainVariantIn::Default { body: _o, .. } = _out {
                    *_o = body.clone();
                }
            }
        }
        
    }
}

// The lent value at any profile `D` that holds its lists: what a decode of a
// frame gives where bytes and text borrow it, `CodecVariantTagExceptPlain<'a>` being it
// at `Inline` (docs/adr/0077 §7).
#[allow(dead_code)]
impl<'a, D> CodecVariantTagExceptPlainIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecVariantTagExceptPlainLentStorage {
    /// Deep-copy this borrowed zero-copy view into an owned, lifetime-free
    /// [`CodecVariantTagExceptPlainOwned`] held in the given storage profile. Call at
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
    pub fn try_into_owned_in<S: CodecVariantTagExceptPlainFrom<'a>>(self) -> Result<CodecVariantTagExceptPlainOwned<S>, CodecError> {
        Ok(CodecVariantTagExceptPlainOwned {
            header: self.header,
            body: self.body.try_into_owned_in::<S>()?,
        })
    }

    /// The same projection at the build's default storage profile — growable
    /// where an allocator exists, inline on the heap-free tier.
    pub fn try_into_owned(self) -> Result<CodecVariantTagExceptPlainOwned, CodecError> {
        self.try_into_owned_in()
    }
}

#[allow(dead_code)]
impl<S: CodecVariantTagExceptPlainStorage> CodecVariantTagExceptPlainOwned<S> {
    /// Re-borrow this owned value back into the zero-copy borrowed view —
    /// the inverse of `try_into_owned_in`. `encode` lives only on the
    /// borrowed view (the owned form is read-only), so an owned consumer
    /// reaches it via `as_borrowed` then `encode` / `encode_to_vec`.
    /// Each field is projected by reference — a cheap re-borrow, not a copy.
    pub fn as_borrowed(&self) -> CodecVariantTagExceptPlainIn<::sce_forge_runtime::codec::Lent<'_, S>> {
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
    pub fn as_borrowed_into<'o>(&'o self, _out: &mut CodecVariantTagExceptPlainIn<::sce_forge_runtime::codec::Lent<'o, S>>) {
        _out.header = self.header;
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
    pub fn transcode_in<D: for<'x> CodecVariantTagExceptPlainFrom<'x>>(&self) -> Result<CodecVariantTagExceptPlainOwned<D>, CodecError> {
        self.as_borrowed().try_into_owned_in::<D>()
    }
}
