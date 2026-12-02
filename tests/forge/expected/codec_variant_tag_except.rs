#![doc = "SCE-MAP: codec_variant_tag_except:14 :: _forge_body"]
// SCE-MAP: codec_variant_tag_except:14 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

use sce_forge_runtime::codec::{CodecError, SceCursor, SceReader, SceSink};
// RFC §synth-5-B: `VecSink` and the heap-backed `encode_to_vec` facade
// are gated on the `alloc` feature (see
// `backends/rust/forge-runtime/src/codec.rs`). MCU / `no_std` consumers see
// only the sink-based primary `encode` + `SliceSink` paths.
#[cfg(feature = "alloc")]
extern crate alloc;
#[cfg(feature = "alloc")]
use alloc::vec::Vec;
#[cfg(feature = "alloc")]
use sce_forge_runtime::codec::VecSink;

use super::codec_variant_tag_except_qos::CodecVariantTagExceptQos;
use super::codec_variant_tag_except_node_id::CodecVariantTagExceptNodeId;
use super::codec_variant_tag_except_unit::CodecVariantTagExceptUnit;

/// A tag `CodecVariantTagExcept` names no arm for, which its default arm holds: a
/// value inside the 8 bits the tag is read from and outside
/// every arm's tag (docs/adr/0065 §6 R3). A default arm is written with the tag
/// it holds and read back as the default arm, so no tag it holds is refused.
/// The tag leaves the bits 0x80 of its field out (`tag-except`,
/// docs/adr/0100 §1.1), so no tag of it sets one of them.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CodecVariantTagExceptUnknownTag(u8);

#[allow(dead_code)]
impl CodecVariantTagExceptUnknownTag {
    /// `tag` as a tag no arm names, or `None` when it is past the tag's bits,
    /// sets a bit the tag leaves out or is an arm's.
    pub const fn new(tag: u8) -> Option<Self> {
        match tag {
            4 | 33 | 51 | 66 => None,
            _ if tag & 0x80 != 0 => None,
            _ => Some(Self(tag)),
        }
    }

    /// The tag.
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl ::sce_forge_runtime::codec::UnknownTag for CodecVariantTagExceptUnknownTag {
    const SPACE: ::sce_forge_runtime::codec::TagSpace =
        ::sce_forge_runtime::codec::TagSpace::masked(255, 0x80, &[(4, 4), (33, 33), (51, 51), (66, 66)]);

    fn widened(self) -> u64 {
        u64::from(self.0)
    }

    fn from_admitted(tag: u64, _proof: ::sce_forge_runtime::codec::Admitted) -> Self {
        Self(tag as u8)
    }
}

/// The default arm of `CodecVariantTagExcept`: a tag no arm names and the body it
/// holds, whose arm is chosen by the bits of `header.enc` inside the
/// tag (docs/adr/0100 §1.2). A pair is built by [`Self::new`], which
/// refuses a body whose arm is not the one those bits name, so no value
/// holds a tag and a body that disagree.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq)]
#[derive(Copy)]
pub struct CodecVariantTagExceptDefaultArm<B> {
    tag: CodecVariantTagExceptUnknownTag,
    body: B,
}

#[allow(dead_code)]
impl<B> CodecVariantTagExceptDefaultArm<B> {
    /// The tag the arm holds.
    pub const fn tag(&self) -> CodecVariantTagExceptUnknownTag {
        self.tag
    }

    /// The body the arm holds.
    pub const fn body(&self) -> &B {
        &self.body
    }

    /// The body, the pair given up.
    pub fn into_body(self) -> B {
        self.body
    }
}

#[allow(dead_code)]
impl<B: super::codec_variant_tag_except_by_enc::CodecVariantTagExceptByEncSource> CodecVariantTagExceptDefaultArm<B> {
    /// `tag` and `body` as the default arm's value, or `None` where the arm
    /// `body` holds is not the one the bits of `tag` name.
    pub fn new(tag: CodecVariantTagExceptUnknownTag, body: B) -> Option<Self> {
        if super::codec_variant_tag_except_by_enc::CodecVariantTagExceptByEncWire::tag_of(&body) == (tag.get() >> 5) & 0x3 {
            Some(Self { tag, body })
        } else {
            None
        }
    }
}

// pub API: codecs are intended for cross-crate consumption (SCE_FORGE.md
// §6 codec). The kind-agnostic conformance harness only references a
// subset of fixtures, so unused-but-pub fields/methods would otherwise
// trigger dead_code on every codec build.
use super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampOwned;
use super::codec_variant_tag_except_by_enc::CodecVariantTagExceptByEncOwned;
/// What `CodecVariantTagExceptIn` and the codecs it holds ask of a storage profile.
#[allow(dead_code)]
pub trait CodecVariantTagExceptStorage: ::core::fmt::Debug + Clone + PartialEq + super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampStorage + super::codec_variant_tag_except_by_enc::CodecVariantTagExceptByEncStorage {}

impl<S: ::core::fmt::Debug + Clone + PartialEq + super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampStorage + super::codec_variant_tag_except_by_enc::CodecVariantTagExceptByEncStorage> CodecVariantTagExceptStorage for S {}

/// What `CodecVariantTagExceptIn<Lent<'a, D>>` asks of the profile `D`: how it holds
/// the lists of `CodecVariantTagExcept` and of the codecs it holds, since the lent
/// form borrows every byte string and text from the frame (docs/adr/0077 §7).
#[allow(dead_code)]
pub trait CodecVariantTagExceptLentStorage: ::core::fmt::Debug + Clone + PartialEq + super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampLentStorage + super::codec_variant_tag_except_by_enc::CodecVariantTagExceptByEncLentStorage {}

impl<D: ::core::fmt::Debug + Clone + PartialEq + super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampLentStorage + super::codec_variant_tag_except_by_enc::CodecVariantTagExceptByEncLentStorage> CodecVariantTagExceptLentStorage for D {}

/// What a decode of a frame of the lifetime `'f` asks of a storage profile
/// beside CodecVariantTagExceptStorage: how it stores each field of that frame.
/// Where the build reads the value by its table, the profile also states
/// itself (CodecVariantTagExceptStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecVariantTagExceptFrom<'f>: CodecVariantTagExceptStorage + super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampFrom<'f> + super::codec_variant_tag_except_by_enc::CodecVariantTagExceptByEncFrom<'f> {
    /// Read a `CodecVariantTagExceptIn` through `cursor` in the form the build
    /// gives it: by its table, or by its printed body.
    #[doc(hidden)]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecVariantTagExceptIn<Self>
    where
        Self: Sized;

    /// [`Self::read_by_form`] into `out`, which the read writes over.
    #[doc(hidden)]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecVariantTagExceptIn<Self>)
    where
        Self: Sized;
}

impl<'f, S: CodecVariantTagExceptStorage + super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampFrom<'f> + super::codec_variant_tag_except_by_enc::CodecVariantTagExceptByEncFrom<'f>> CodecVariantTagExceptFrom<'f> for S {
    #[inline]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecVariantTagExceptIn<S> {
        CodecVariantTagExceptIn::<S>::read(cursor)
    }

    #[inline]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecVariantTagExceptIn<S>) {
        CodecVariantTagExceptIn::<S>::read_into(cursor, out);
    }
}

/// What a table of `CodecVariantTagExceptIn`, or of a codec it holds, asks of a
/// storage profile beside CodecVariantTagExceptStorage: that the profile and the
/// container of each field state their layouts (docs/adr/0180, D2). The impls
/// that read and write a value by its table ask it, and no public signature
/// does; the profile holds every codec its build keeps printed without it.
#[allow(dead_code)]
pub trait CodecVariantTagExceptStated: CodecVariantTagExceptStorage + ::sce_forge_runtime::table::StatedProfile + super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampStated + super::codec_variant_tag_except_by_enc::CodecVariantTagExceptByEncStated {}

impl<S: CodecVariantTagExceptStorage + ::sce_forge_runtime::table::StatedProfile + super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampStated + super::codec_variant_tag_except_by_enc::CodecVariantTagExceptByEncStated> CodecVariantTagExceptStated for S {}

/// What an encode of `CodecVariantTagExceptIn` asks of a storage profile beside
/// CodecVariantTagExceptStorage: where the build writes the value by its table, that
/// the profile states itself (CodecVariantTagExceptStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecVariantTagExceptWrite: CodecVariantTagExceptStorage {
    /// Write `value` into `w` in the form the build gives it: by its table,
    /// or by its printed body.
    #[doc(hidden)]
    fn write_by_form<K: SceSink>(value: &CodecVariantTagExceptIn<Self>, w: &mut K) -> Result<(), K::Error>
    where
        Self: Sized;
}

impl<S: CodecVariantTagExceptStorage> CodecVariantTagExceptWrite for S {
    #[inline]
    fn write_by_form<K: SceSink>(value: &CodecVariantTagExceptIn<S>, w: &mut K) -> Result<(), K::Error> {
        CodecVariantTagExceptWire::encode_source(value, w)
    }
}
// `CodecVariantTagExceptIn<S>` is the one value this codec has, at the storage
// profile `S` (docs/adr/0077 §7). `CodecVariantTagExcept<'a>` is it on `Lent`, which
// borrows bytes and text from the frame, and `CodecVariantTagExceptOwned<S>` names it
// at a profile that holds them.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
pub struct CodecVariantTagExceptIn<S: CodecVariantTagExceptStorage> {
    pub header: u8,
    pub body: CodecVariantTagExceptVariantIn<S>,
}

/// The eager form: bytes and text borrowed from the frame, lists held inline.
#[allow(dead_code)]
pub type CodecVariantTagExcept<'a> = CodecVariantTagExceptIn<::sce_forge_runtime::codec::Lent<'a>>;

/// The value at a profile that holds its bytes and text.
#[allow(dead_code)]
pub type CodecVariantTagExceptOwned<S = ::sce_forge_runtime::codec::DefaultStorage> = CodecVariantTagExceptIn<S>;

impl<S: CodecVariantTagExceptStorage> Default for CodecVariantTagExceptIn<S> {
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
pub enum CodecVariantTagExceptVariantIn<S: CodecVariantTagExceptStorage> {
    CodecVariantTagExceptQos(CodecVariantTagExceptQos),
    CodecVariantTagExceptTimestamp(CodecVariantTagExceptTimestampOwned<S>),
    CodecVariantTagExceptNodeId(CodecVariantTagExceptNodeId),
    CodecVariantTagExceptByEnc(CodecVariantTagExceptUnit),
    Default(CodecVariantTagExceptDefaultArm<CodecVariantTagExceptByEncOwned<S>>),
}

#[allow(dead_code)]
pub type CodecVariantTagExceptVariant<'a> = CodecVariantTagExceptVariantIn<::sce_forge_runtime::codec::Lent<'a>>;

#[allow(dead_code)]
pub type CodecVariantTagExceptOwnedVariant<S = ::sce_forge_runtime::codec::DefaultStorage> = CodecVariantTagExceptVariantIn<S>;

impl<S: CodecVariantTagExceptStorage> Default for CodecVariantTagExceptVariantIn<S> {
    fn default() -> Self {
        // RFC variant-default-uniformity: pick the declared default
        // arm (`<sce:arm default="true"/>`) so a freshly-constructed
        // envelope round-trips byte-exactly through `encode() ->
        // decode()` — pairs with the inner codec's `<sce:flag value=>`
        // -baked `Default::default()` to close the dispatch loop.
        Self::CodecVariantTagExceptQos(CodecVariantTagExceptQos::default())
    }
}

// `CodecVariantTagExcept` is not a table of its value's layout (docs/adr/0180, D1):
// it has a variant, which no table states, so every build reads and writes it by its printed body.

#[allow(dead_code)]
impl<S: CodecVariantTagExceptStorage> CodecVariantTagExceptIn<S> {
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
    /// more bytes have arrived (RFC §synth-5-B L494-519, docs/adr/0128).
    pub fn decode<'f>(cursor: &mut SceCursor<'f>) -> Result<Self, CodecError> where S: CodecVariantTagExceptFrom<'f> {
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
    pub fn decode_into<'f>(cursor: &mut SceCursor<'f>, _out: &mut Self) -> Result<(), CodecError> where S: CodecVariantTagExceptFrom<'f> {
        cursor.read_frame(|cursor| Self::read_into(cursor, _out))
    }

    /// Read the frame through `cursor`, the frame's reader, into `_out`: every
    /// read total, each refusal recorded in the reader and the first of them
    /// the frame's verdict, which the reader says once the frame is read
    /// (docs/adr/0128). A codec that embeds or dispatches to this one reads it
    /// through its own reader, so one frame has one verdict, and through this
    /// one function, out of line where the set reads it from two sites or more
    /// so that no site holds a copy (docs/adr/0136, docs/adr/0137).
    pub fn read_into<'f>(cursor: &mut SceReader<'f>, _out: &mut Self) where S: CodecVariantTagExceptFrom<'f> {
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
                if !matches!(_out.body, CodecVariantTagExceptVariantIn::CodecVariantTagExceptQos(_)) {
                    _out.body = CodecVariantTagExceptVariantIn::CodecVariantTagExceptQos(CodecVariantTagExceptQos::default());
                }
                if let CodecVariantTagExceptVariantIn::CodecVariantTagExceptQos(_b) = &mut _out.body {
                    CodecVariantTagExceptQos::read_into(cursor, _b);
                }
            }
            66u8 => {
                if !matches!(_out.body, CodecVariantTagExceptVariantIn::CodecVariantTagExceptTimestamp(_)) {
                    _out.body = CodecVariantTagExceptVariantIn::CodecVariantTagExceptTimestamp(CodecVariantTagExceptTimestampOwned::<S>::default());
                }
                if let CodecVariantTagExceptVariantIn::CodecVariantTagExceptTimestamp(_b) = &mut _out.body {
                    CodecVariantTagExceptTimestampOwned::<S>::read_into(cursor, _b);
                }
            }
            51u8 => {
                if !matches!(_out.body, CodecVariantTagExceptVariantIn::CodecVariantTagExceptNodeId(_)) {
                    _out.body = CodecVariantTagExceptVariantIn::CodecVariantTagExceptNodeId(CodecVariantTagExceptNodeId::default());
                }
                if let CodecVariantTagExceptVariantIn::CodecVariantTagExceptNodeId(_b) = &mut _out.body {
                    CodecVariantTagExceptNodeId::read_into(cursor, _b);
                }
            }
            4u8 => {
                if !matches!(_out.body, CodecVariantTagExceptVariantIn::CodecVariantTagExceptByEnc(_)) {
                    _out.body = CodecVariantTagExceptVariantIn::CodecVariantTagExceptByEnc(CodecVariantTagExceptUnit::default());
                }
                if let CodecVariantTagExceptVariantIn::CodecVariantTagExceptByEnc(_b) = &mut _out.body {
                    CodecVariantTagExceptUnit::read_into(cursor, _b);
                }
            }
            other => {
                if let CodecVariantTagExceptVariantIn::Default(CodecVariantTagExceptDefaultArm { tag, .. }) = &mut _out.body {
                    *tag = CodecVariantTagExceptUnknownTag(other);
                } else {
                    _out.body = CodecVariantTagExceptVariantIn::Default(CodecVariantTagExceptDefaultArm {
                        tag: CodecVariantTagExceptUnknownTag(other),
                        body: CodecVariantTagExceptByEncOwned::<S>::default(),
                    });
                }
                if let CodecVariantTagExceptVariantIn::Default(CodecVariantTagExceptDefaultArm { body: _b, .. }) = &mut _out.body {
                    CodecVariantTagExceptByEncOwned::<S>::read_into(cursor, _b, (header >> 5) & 0x3);
                }
            }
        }
        _out.header = header;

    }

    /// [`Self::read_into`] of a value of its own: a list's entry, which the
    /// list then holds.
    pub fn read<'f>(cursor: &mut SceReader<'f>) -> Self where S: CodecVariantTagExceptFrom<'f> {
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

    /// Worst-case encoded byte count for this codec — the upper bound
    /// against which `VecSink::new` reserves capacity in the
    /// `encode_to_vec` facade, and the natural reserve hint for
    /// caller-owned `SliceSink` allocations.
    pub const MAX_ENCODED_BYTES: usize = 26;

    /// Encode `self` into the caller-owned sink. Every value has a frame
    /// (docs/adr/0065), so the only error is the sink's own:
    /// `CodecError::BufferOverflow` from a bounded sink when the destination
    /// has insufficient remaining capacity, and none from a sink that cannot
    /// refuse (`VecSink`, `CountSink`).
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> where S: CodecVariantTagExceptWrite {
        CodecVariantTagExceptWire::encode_source(self, w)
    }

    /// Heap-backed convenience facade. Pre-reserves
    /// `MAX_ENCODED_BYTES` so the worst-case write path performs at
    /// most one allocation, then delegates to `encode` over a
    /// `VecSink`, and returns the freshly-encoded bytes: the encode refuses
    /// no value and the vector cannot run out of room. Callers targeting
    /// zero-alloc hot paths should call `encode` directly against a
    /// caller-owned sink.
    ///
    /// Gated on the `alloc` feature — `VecSink` lives behind the
    /// same gate (see `backends/rust/forge-runtime/src/codec.rs`). MCU /
    /// `no_std` builds without `alloc` only see the sink-based
    /// primary `encode`.
    #[cfg(feature = "alloc")]
    pub fn encode_to_vec(&self) -> Vec<u8> where S: CodecVariantTagExceptWrite {
        let mut _sce_v: Vec<u8> = Vec::with_capacity(Self::MAX_ENCODED_BYTES);
        let Ok(()) = self.encode(&mut VecSink::new(&mut _sce_v));
        _sce_v
    }
}

/// The arm of `CodecVariantTagExcept`'s variant a value holds, each arm's body as the
/// source it says. The tag is not among them: `CodecVariantTagExcept` derives it from
/// the arm, as it derives a length, and a default arm presents the tag
/// it could not name.
// A default arm's tag is read by the codec that embeds this one and
// derives its own carrier bits from the arm, which not every build uses.
#[allow(dead_code)]
pub enum CodecVariantTagExceptVariantSource<'s, A0: ?Sized, A1: ?Sized, A2: ?Sized, A3: ?Sized, D: ?Sized> {
    CodecVariantTagExceptQos(&'s A0),
    CodecVariantTagExceptTimestamp(&'s A1),
    CodecVariantTagExceptNodeId(&'s A2),
    CodecVariantTagExceptByEnc(&'s A3),
    Default(CodecVariantTagExceptDefaultArm<&'s D>),
}

impl<'s, A0: ?Sized, A1: ?Sized, A2: ?Sized, A3: ?Sized, D: ?Sized> CodecVariantTagExceptVariantSource<'s, A0, A1, A2, A3, D> {
    /// The tag of the arm this is: the value the document gives a known
    /// arm, and the tag a default arm holds. It is the tag the encode
    /// writes, or the one a caller hands the decode for a variant whose
    /// wire form carries none.
    pub fn tag(&self) -> u8 {
        match self {
            Self::CodecVariantTagExceptQos(_) => 33,
            Self::CodecVariantTagExceptTimestamp(_) => 66,
            Self::CodecVariantTagExceptNodeId(_) => 51,
            Self::CodecVariantTagExceptByEnc(_) => 4,
            Self::Default(CodecVariantTagExceptDefaultArm { tag, .. }) => tag.get(),
        }
    }
}

/// Flags of `CodecVariantTagExcept` a parent sets in place of the ones a value presents:
/// the end flag of a chain whose entries are `CodecVariantTagExcept`, which the chain
/// derives from where an entry stands.
#[doc(hidden)]
#[derive(Debug, Default, Clone, Copy)]
pub struct CodecVariantTagExceptOverrides {
    /// The `Z` flag of `header`, when a parent sets it.
    pub header_z: Option<bool>,
}

#[allow(dead_code)]
impl CodecVariantTagExceptOverrides {
    /// Sets `Z` of `header` and nothing else.
    #[allow(clippy::needless_update)]
    pub fn header_z(value: bool) -> Self {
        Self { header_z: Some(value), ..Self::default() }
    }
}

// ── Source (ADR 0058) ────────────────────────────────────────────────
/// What a value of `CodecVariantTagExcept` says beside the arm of its variant: its
/// presented fields. A length, a count or the flag a gated field is
/// announced by is not among them; the encode computes those from what
/// is. The entry of an arm (`CodecVariantTagExceptWire::encode_{arm}`) reads them here
/// and the arm's body apart (docs/adr/0171).
pub trait CodecVariantTagExceptEnvelopeSource {
    /// The `header` field.
    fn header(&self) -> u8;
}

/// What a value of `CodecVariantTagExcept` says: its presented fields
/// ([`CodecVariantTagExceptEnvelopeSource`]) and the arm of its variant it holds. A length, a
/// count or the flag a gated field is announced by is not among them;
/// the encode computes those from what is
/// ([`CodecVariantTagExceptWire::encode_source`]).
pub trait CodecVariantTagExceptSource: CodecVariantTagExceptEnvelopeSource {
    /// The arm of the variant this value holds.
    fn body(&self) -> CodecVariantTagExceptVariantSource<'_, impl super::codec_variant_tag_except_qos::CodecVariantTagExceptQosSource, impl super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampSource, impl super::codec_variant_tag_except_node_id::CodecVariantTagExceptNodeIdSource, impl super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitSource, impl super::codec_variant_tag_except_by_enc::CodecVariantTagExceptByEncSource>;
}

impl<T: CodecVariantTagExceptEnvelopeSource + ?Sized> CodecVariantTagExceptEnvelopeSource for &T {
    fn header(&self) -> u8 {
        (**self).header()
    }
}

impl<T: CodecVariantTagExceptSource + ?Sized> CodecVariantTagExceptSource for &T {
    fn body(&self) -> CodecVariantTagExceptVariantSource<'_, impl super::codec_variant_tag_except_qos::CodecVariantTagExceptQosSource, impl super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampSource, impl super::codec_variant_tag_except_node_id::CodecVariantTagExceptNodeIdSource, impl super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitSource, impl super::codec_variant_tag_except_by_enc::CodecVariantTagExceptByEncSource> {
        (**self).body()
    }
}

/// The arm of `CodecVariantTagExcept`'s variant that CodecVariantTagExceptParts holds.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub enum CodecVariantTagExceptPartsBody<'a> {
    CodecVariantTagExceptQos(&'a super::codec_variant_tag_except_qos::CodecVariantTagExceptQosParts),
    CodecVariantTagExceptTimestamp(&'a super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampParts<'a>),
    CodecVariantTagExceptNodeId(&'a super::codec_variant_tag_except_node_id::CodecVariantTagExceptNodeIdParts),
    CodecVariantTagExceptByEnc(&'a super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitParts),
    /// The tag the grammar could not name, and the body it holds.
    Default(CodecVariantTagExceptDefaultArm<&'a super::codec_variant_tag_except_by_enc::CodecVariantTagExceptByEncParts<'a>>),
}

/// A value of `CodecVariantTagExcept` held in the types a caller already has: a source
/// ([`CodecVariantTagExceptSource`]) whose lists are slices within their bounds and whose
/// bodies are references.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub struct CodecVariantTagExceptParts<'a> {
    /// The `header` field.
    pub header: u8,
    /// The arm of the variant this value holds.
    pub body: CodecVariantTagExceptPartsBody<'a>,
}

/// The fields of [`CodecVariantTagExceptParts`] beside the arm of the variant, in the same
/// types: a source of what a value of `CodecVariantTagExcept` says beside its arm
/// ([`CodecVariantTagExceptEnvelopeSource`]), which the entry of an arm is handed with that
/// arm's body (docs/adr/0171).
#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub struct CodecVariantTagExceptEnvelopeParts {
    /// The `header` field.
    pub header: u8,
}

impl<'a> CodecVariantTagExceptEnvelopeSource for CodecVariantTagExceptParts<'a> {
    fn header(&self) -> u8 {
        self.header
    }
}

impl<'a> CodecVariantTagExceptSource for CodecVariantTagExceptParts<'a> {
    fn body(&self) -> CodecVariantTagExceptVariantSource<'_, impl super::codec_variant_tag_except_qos::CodecVariantTagExceptQosSource, impl super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampSource, impl super::codec_variant_tag_except_node_id::CodecVariantTagExceptNodeIdSource, impl super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitSource, impl super::codec_variant_tag_except_by_enc::CodecVariantTagExceptByEncSource> {
        match &self.body {
            CodecVariantTagExceptPartsBody::CodecVariantTagExceptQos(_b) => CodecVariantTagExceptVariantSource::CodecVariantTagExceptQos(*_b),
            CodecVariantTagExceptPartsBody::CodecVariantTagExceptTimestamp(_b) => CodecVariantTagExceptVariantSource::CodecVariantTagExceptTimestamp(*_b),
            CodecVariantTagExceptPartsBody::CodecVariantTagExceptNodeId(_b) => CodecVariantTagExceptVariantSource::CodecVariantTagExceptNodeId(*_b),
            CodecVariantTagExceptPartsBody::CodecVariantTagExceptByEnc(_b) => CodecVariantTagExceptVariantSource::CodecVariantTagExceptByEnc(*_b),
            CodecVariantTagExceptPartsBody::Default(CodecVariantTagExceptDefaultArm { tag, body }) => CodecVariantTagExceptVariantSource::Default(CodecVariantTagExceptDefaultArm { tag: *tag, body: *body }),
        }
    }
}

impl CodecVariantTagExceptEnvelopeSource for CodecVariantTagExceptEnvelopeParts {
    fn header(&self) -> u8 {
        self.header
    }
}

impl<S: CodecVariantTagExceptStorage> CodecVariantTagExceptEnvelopeSource for CodecVariantTagExceptOwned<S> {
    fn header(&self) -> u8 {
        self.header
    }
}

impl<S: CodecVariantTagExceptStorage> CodecVariantTagExceptSource for CodecVariantTagExceptOwned<S> {
    fn body(&self) -> CodecVariantTagExceptVariantSource<'_, impl super::codec_variant_tag_except_qos::CodecVariantTagExceptQosSource, impl super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampSource, impl super::codec_variant_tag_except_node_id::CodecVariantTagExceptNodeIdSource, impl super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitSource, impl super::codec_variant_tag_except_by_enc::CodecVariantTagExceptByEncSource> {
        match &self.body {
            CodecVariantTagExceptOwnedVariant::CodecVariantTagExceptQos(_b) => CodecVariantTagExceptVariantSource::CodecVariantTagExceptQos(_b),
            CodecVariantTagExceptOwnedVariant::CodecVariantTagExceptTimestamp(_b) => CodecVariantTagExceptVariantSource::CodecVariantTagExceptTimestamp(_b),
            CodecVariantTagExceptOwnedVariant::CodecVariantTagExceptNodeId(_b) => CodecVariantTagExceptVariantSource::CodecVariantTagExceptNodeId(_b),
            CodecVariantTagExceptOwnedVariant::CodecVariantTagExceptByEnc(_b) => CodecVariantTagExceptVariantSource::CodecVariantTagExceptByEnc(_b),
            CodecVariantTagExceptOwnedVariant::Default(CodecVariantTagExceptDefaultArm { tag, body }) => CodecVariantTagExceptVariantSource::Default(CodecVariantTagExceptDefaultArm { tag: *tag, body }),
        }
    }
}

/// The codec `CodecVariantTagExcept` itself: what writes a value read through
/// [`CodecVariantTagExceptSource`], holding no value and naming no storage profile. Every
/// form of the value, a parent and a view write through it, so a profile
/// that cannot hold some field is never asked for here (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecVariantTagExceptWire;

#[allow(dead_code)]
impl CodecVariantTagExceptWire {
    /// Encode what `src` says into the caller-owned sink: the bytes
    /// `CodecVariantTagExcept::encode` writes for the value it holds, read through
    /// [`CodecVariantTagExceptSource`]. A length, a count or a gate flag is computed from what
    /// `src` presents. Every value `src` can present has a frame, so the
    /// only error is the sink's (docs/adr/0065).
    pub fn encode_source<S: CodecVariantTagExceptSource + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_source(src, w)
    }

    /// The tag of the arm `src` holds ([`CodecVariantTagExceptVariantSource::tag`]).
    pub fn tag_of<S: CodecVariantTagExceptSource + ?Sized>(src: &S) -> u8 {
        src.body().tag()
    }

    /// [`Self::encode_source`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_source<S: CodecVariantTagExceptSource + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_source_in(src, w, &CodecVariantTagExceptOverrides::default())
    }

    /// [`Self::write_source`] with the flags a parent sets in place of the
    /// ones `src` presents.
    #[doc(hidden)]
    pub fn write_source_in<S: CodecVariantTagExceptSource + ?Sized, K: SceSink>(src: &S, w: &mut K, over: &CodecVariantTagExceptOverrides) -> Result<(), K::Error> {
        let _d_header: u8 = src.body().tag();
        let mut _c_header: u8 = (src.header() & !0x7F) | _d_header;
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        w.write_u8(_c_header)?;
        match src.body() {
            CodecVariantTagExceptVariantSource::CodecVariantTagExceptQos(_b) => super::codec_variant_tag_except_qos::CodecVariantTagExceptQosWire::write_source(_b, w)?,
            CodecVariantTagExceptVariantSource::CodecVariantTagExceptTimestamp(_b) => super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampWire::write_source(_b, w)?,
            CodecVariantTagExceptVariantSource::CodecVariantTagExceptNodeId(_b) => super::codec_variant_tag_except_node_id::CodecVariantTagExceptNodeIdWire::write_source(_b, w)?,
            CodecVariantTagExceptVariantSource::CodecVariantTagExceptByEnc(_b) => super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitWire::write_source(_b, w)?,
            CodecVariantTagExceptVariantSource::Default(CodecVariantTagExceptDefaultArm { body: _b, .. }) => super::codec_variant_tag_except_by_enc::CodecVariantTagExceptByEncWire::write_source(_b, w)?,
        }
        Ok(())
    }

    /// The bytes [`Self::write_source`] writes for `src`, counted with
    /// nothing written.
    #[doc(hidden)]
    pub fn count_source<S: CodecVariantTagExceptSource + ?Sized>(src: &S) -> usize {
        let mut _c = ::sce_forge_runtime::codec::CountSink::new();
        let Ok(()) = Self::write_source(src, &mut _c);
        _c.len()
    }

    /// Encode what `src` says beside the arm and `body`, the body of
    /// the arm `CodecVariantTagExceptVariantSource::CodecVariantTagExceptQos`, into the caller-owned sink: the bytes
    /// [`Self::encode_source`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_variant_tag_except_qos<S: CodecVariantTagExceptEnvelopeSource + ?Sized, B: super::codec_variant_tag_except_qos::CodecVariantTagExceptQosSource + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_variant_tag_except_qos(src, body, w)
    }

    /// [`Self::encode_codec_variant_tag_except_qos`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_variant_tag_except_qos<S: CodecVariantTagExceptEnvelopeSource + ?Sized, B: super::codec_variant_tag_except_qos::CodecVariantTagExceptQosSource + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_variant_tag_except_qos_in(src, body, w, &CodecVariantTagExceptOverrides::default())
    }

    /// [`Self::write_codec_variant_tag_except_qos`] with the flags a parent sets in place of the
    /// ones `src` presents.
    #[doc(hidden)]
    pub fn write_codec_variant_tag_except_qos_in<S: CodecVariantTagExceptEnvelopeSource + ?Sized, B: super::codec_variant_tag_except_qos::CodecVariantTagExceptQosSource + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K, over: &CodecVariantTagExceptOverrides) -> Result<(), K::Error> {
        let _d_header: u8 = 33;
        let mut _c_header: u8 = (src.header() & !0x7F) | _d_header;
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        w.write_u8(_c_header)?;
        super::codec_variant_tag_except_qos::CodecVariantTagExceptQosWire::write_source(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_variant_tag_except_qos`] writes for `src` and `body`,
    /// counted with nothing written.
    #[doc(hidden)]
    pub fn count_codec_variant_tag_except_qos<S: CodecVariantTagExceptEnvelopeSource + ?Sized, B: super::codec_variant_tag_except_qos::CodecVariantTagExceptQosSource + ?Sized>(src: &S, body: &B) -> usize {
        let mut _c = ::sce_forge_runtime::codec::CountSink::new();
        let Ok(()) = Self::write_codec_variant_tag_except_qos(src, body, &mut _c);
        _c.len()
    }

    /// Encode what `src` says beside the arm and `body`, the body of
    /// the arm `CodecVariantTagExceptVariantSource::CodecVariantTagExceptTimestamp`, into the caller-owned sink: the bytes
    /// [`Self::encode_source`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_variant_tag_except_timestamp<S: CodecVariantTagExceptEnvelopeSource + ?Sized, B: super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampSource + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_variant_tag_except_timestamp(src, body, w)
    }

    /// [`Self::encode_codec_variant_tag_except_timestamp`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_variant_tag_except_timestamp<S: CodecVariantTagExceptEnvelopeSource + ?Sized, B: super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampSource + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_variant_tag_except_timestamp_in(src, body, w, &CodecVariantTagExceptOverrides::default())
    }

    /// [`Self::write_codec_variant_tag_except_timestamp`] with the flags a parent sets in place of the
    /// ones `src` presents.
    #[doc(hidden)]
    pub fn write_codec_variant_tag_except_timestamp_in<S: CodecVariantTagExceptEnvelopeSource + ?Sized, B: super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampSource + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K, over: &CodecVariantTagExceptOverrides) -> Result<(), K::Error> {
        let _d_header: u8 = 66;
        let mut _c_header: u8 = (src.header() & !0x7F) | _d_header;
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        w.write_u8(_c_header)?;
        super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampWire::write_source(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_variant_tag_except_timestamp`] writes for `src` and `body`,
    /// counted with nothing written.
    #[doc(hidden)]
    pub fn count_codec_variant_tag_except_timestamp<S: CodecVariantTagExceptEnvelopeSource + ?Sized, B: super::codec_variant_tag_except_timestamp::CodecVariantTagExceptTimestampSource + ?Sized>(src: &S, body: &B) -> usize {
        let mut _c = ::sce_forge_runtime::codec::CountSink::new();
        let Ok(()) = Self::write_codec_variant_tag_except_timestamp(src, body, &mut _c);
        _c.len()
    }

    /// Encode what `src` says beside the arm and `body`, the body of
    /// the arm `CodecVariantTagExceptVariantSource::CodecVariantTagExceptNodeId`, into the caller-owned sink: the bytes
    /// [`Self::encode_source`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_variant_tag_except_node_id<S: CodecVariantTagExceptEnvelopeSource + ?Sized, B: super::codec_variant_tag_except_node_id::CodecVariantTagExceptNodeIdSource + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_variant_tag_except_node_id(src, body, w)
    }

    /// [`Self::encode_codec_variant_tag_except_node_id`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_variant_tag_except_node_id<S: CodecVariantTagExceptEnvelopeSource + ?Sized, B: super::codec_variant_tag_except_node_id::CodecVariantTagExceptNodeIdSource + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_variant_tag_except_node_id_in(src, body, w, &CodecVariantTagExceptOverrides::default())
    }

    /// [`Self::write_codec_variant_tag_except_node_id`] with the flags a parent sets in place of the
    /// ones `src` presents.
    #[doc(hidden)]
    pub fn write_codec_variant_tag_except_node_id_in<S: CodecVariantTagExceptEnvelopeSource + ?Sized, B: super::codec_variant_tag_except_node_id::CodecVariantTagExceptNodeIdSource + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K, over: &CodecVariantTagExceptOverrides) -> Result<(), K::Error> {
        let _d_header: u8 = 51;
        let mut _c_header: u8 = (src.header() & !0x7F) | _d_header;
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        w.write_u8(_c_header)?;
        super::codec_variant_tag_except_node_id::CodecVariantTagExceptNodeIdWire::write_source(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_variant_tag_except_node_id`] writes for `src` and `body`,
    /// counted with nothing written.
    #[doc(hidden)]
    pub fn count_codec_variant_tag_except_node_id<S: CodecVariantTagExceptEnvelopeSource + ?Sized, B: super::codec_variant_tag_except_node_id::CodecVariantTagExceptNodeIdSource + ?Sized>(src: &S, body: &B) -> usize {
        let mut _c = ::sce_forge_runtime::codec::CountSink::new();
        let Ok(()) = Self::write_codec_variant_tag_except_node_id(src, body, &mut _c);
        _c.len()
    }

    /// Encode what `src` says beside the arm and `body`, the body of
    /// the arm `CodecVariantTagExceptVariantSource::CodecVariantTagExceptByEnc`, into the caller-owned sink: the bytes
    /// [`Self::encode_source`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_variant_tag_except_by_enc<S: CodecVariantTagExceptEnvelopeSource + ?Sized, B: super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitSource + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_variant_tag_except_by_enc(src, body, w)
    }

    /// [`Self::encode_codec_variant_tag_except_by_enc`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_variant_tag_except_by_enc<S: CodecVariantTagExceptEnvelopeSource + ?Sized, B: super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitSource + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_variant_tag_except_by_enc_in(src, body, w, &CodecVariantTagExceptOverrides::default())
    }

    /// [`Self::write_codec_variant_tag_except_by_enc`] with the flags a parent sets in place of the
    /// ones `src` presents.
    #[doc(hidden)]
    pub fn write_codec_variant_tag_except_by_enc_in<S: CodecVariantTagExceptEnvelopeSource + ?Sized, B: super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitSource + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K, over: &CodecVariantTagExceptOverrides) -> Result<(), K::Error> {
        let _d_header: u8 = 4;
        let mut _c_header: u8 = (src.header() & !0x7F) | _d_header;
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        w.write_u8(_c_header)?;
        super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitWire::write_source(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_variant_tag_except_by_enc`] writes for `src` and `body`,
    /// counted with nothing written.
    #[doc(hidden)]
    pub fn count_codec_variant_tag_except_by_enc<S: CodecVariantTagExceptEnvelopeSource + ?Sized, B: super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitSource + ?Sized>(src: &S, body: &B) -> usize {
        let mut _c = ::sce_forge_runtime::codec::CountSink::new();
        let Ok(()) = Self::write_codec_variant_tag_except_by_enc(src, body, &mut _c);
        _c.len()
    }

    /// Encode what `src` says beside the arm and `body`, the body of
    /// the default arm, whose tag and body are the pair `default`, into the caller-owned sink: the bytes
    /// [`Self::encode_source`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_default<S: CodecVariantTagExceptEnvelopeSource + ?Sized, B: super::codec_variant_tag_except_by_enc::CodecVariantTagExceptByEncSource + ?Sized, K: SceSink>(src: &S, default: CodecVariantTagExceptDefaultArm<&B>, w: &mut K) -> Result<(), K::Error> {
        Self::write_default(src, default, w)
    }

    /// [`Self::encode_default`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_default<S: CodecVariantTagExceptEnvelopeSource + ?Sized, B: super::codec_variant_tag_except_by_enc::CodecVariantTagExceptByEncSource + ?Sized, K: SceSink>(src: &S, default: CodecVariantTagExceptDefaultArm<&B>, w: &mut K) -> Result<(), K::Error> {
        Self::write_default_in(src, default, w, &CodecVariantTagExceptOverrides::default())
    }

    /// [`Self::write_default`] with the flags a parent sets in place of the
    /// ones `src` presents.
    #[doc(hidden)]
    pub fn write_default_in<S: CodecVariantTagExceptEnvelopeSource + ?Sized, B: super::codec_variant_tag_except_by_enc::CodecVariantTagExceptByEncSource + ?Sized, K: SceSink>(src: &S, default: CodecVariantTagExceptDefaultArm<&B>, w: &mut K, over: &CodecVariantTagExceptOverrides) -> Result<(), K::Error> {
        let (tag, body) = (default.tag(), *default.body());
        let _d_header: u8 = tag.get();
        let mut _c_header: u8 = (src.header() & !0x7F) | _d_header;
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        w.write_u8(_c_header)?;
        super::codec_variant_tag_except_by_enc::CodecVariantTagExceptByEncWire::write_source(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_default`] writes for `src` and `body`,
    /// counted with nothing written.
    #[doc(hidden)]
    pub fn count_default<S: CodecVariantTagExceptEnvelopeSource + ?Sized, B: super::codec_variant_tag_except_by_enc::CodecVariantTagExceptByEncSource + ?Sized>(src: &S, default: CodecVariantTagExceptDefaultArm<&B>) -> usize {
        let mut _c = ::sce_forge_runtime::codec::CountSink::new();
        let Ok(()) = Self::write_default(src, default, &mut _c);
        _c.len()
    }
}

impl<S: CodecVariantTagExceptSource + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S> for CodecVariantTagExceptWire {
    type Error<E> = E;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> where CodecError: From<K::Error> {
        Self::write_source(src, w)
    }
}

#[allow(dead_code)]
impl CodecVariantTagExceptWire {
    /// The size of the frame [`Self::encode_source`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: CodecVariantTagExceptSource + ?Sized>(src: &S) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: CodecVariantTagExceptSource + ?Sized>(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        Self::write_source(src, &mut sink)?;
        Ok(sink.position())
    }
}


// ── Owned projection (storage-parameterised native form) ─────────────
// `CodecVariantTagExcept<'a>` above is a zero-copy view borrowing the decode
// buffer. Consumers that persist a decoded value beyond the buffer's
// lifetime — including the self-contained bounded-collection that stores
// elements by value — call `.try_into_owned()` for this lifetime-free
// `CodecVariantTagExceptOwned`. The rkyv-style Archived(borrowed) ↔ native
// (owned) split, both generated from the one SCXML source (SSOT).
//
// The owned form is parameterised by a storage profile rather than fixed at
// build-configuration time: `CodecVariantTagExceptOwned<Heap>` holds growable
// containers with the declared capacities advisory, `CodecVariantTagExceptOwned<Inline>`
// holds every field inline at its declared capacity and never allocates, and
// both exist in the same binary. `CodecVariantTagExceptOwned` alone is the build's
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
// `let v: CodecVariantTagExceptOwned = CodecVariantTagExceptOwned { .. };`
// — because the fields reach the profile through its associated container
// types, which cannot be run backwards to recover the profile from a value.
// Naming it once is also what lets each field's container infer, so no call
// site repeats a capacity. A capacity is not in this file at all except as
// what `Inline` holds: a deployment answers for the same tags from its own.

#[allow(dead_code)]
impl<'a, D> CodecVariantTagExceptVariantIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecVariantTagExceptLentStorage {
    /// Deep-copy this borrowed variant body into its owned mirror at the
    /// given storage profile. Fallible because a borrowed arm body's own
    /// projection re-checks its declared capacities (the same bounds decode
    /// enforces) — on the growable profile no check can fire.
    pub fn try_into_owned_in<S: CodecVariantTagExceptFrom<'a>>(self) -> Result<CodecVariantTagExceptOwnedVariant<S>, CodecError> {
        Ok(match self {
            Self::CodecVariantTagExceptQos(_b) => CodecVariantTagExceptOwnedVariant::CodecVariantTagExceptQos(_b),
            Self::CodecVariantTagExceptTimestamp(_b) => CodecVariantTagExceptOwnedVariant::CodecVariantTagExceptTimestamp(_b.try_into_owned_in::<S>()?),
            Self::CodecVariantTagExceptNodeId(_b) => CodecVariantTagExceptOwnedVariant::CodecVariantTagExceptNodeId(_b),
            Self::CodecVariantTagExceptByEnc(_b) => CodecVariantTagExceptOwnedVariant::CodecVariantTagExceptByEnc(_b),
            Self::Default(CodecVariantTagExceptDefaultArm { tag, body }) => CodecVariantTagExceptOwnedVariant::Default(CodecVariantTagExceptDefaultArm { tag, body: body.try_into_owned_in::<S>()? }),
        })
    }

    /// The same projection at the build's default storage profile.
    pub fn try_into_owned(self) -> Result<CodecVariantTagExceptOwnedVariant, CodecError> {
        self.try_into_owned_in()
    }
}

#[allow(dead_code)]
impl<S: CodecVariantTagExceptStorage> CodecVariantTagExceptOwnedVariant<S> {
    /// Re-borrow this owned variant body back into its borrowed mirror —
    /// the inverse of the projection above. Reuses the borrowed view's
    /// single `encode`; the owned form deliberately carries no encode of
    /// its own.
    pub fn as_borrowed(&self) -> CodecVariantTagExceptVariantIn<::sce_forge_runtime::codec::Lent<'_, S>> {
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
    pub fn as_borrowed_into<'o>(&'o self, _out: &mut CodecVariantTagExceptVariantIn<::sce_forge_runtime::codec::Lent<'o, S>>) {
        match self {
            CodecVariantTagExceptOwnedVariant::CodecVariantTagExceptQos(_b) => {
                *_out = CodecVariantTagExceptVariantIn::CodecVariantTagExceptQos(Default::default());
                if let CodecVariantTagExceptVariantIn::CodecVariantTagExceptQos(_o) = _out {
                    *_o = _b.clone();
                }
            }
            CodecVariantTagExceptOwnedVariant::CodecVariantTagExceptTimestamp(_b) => {
                *_out = CodecVariantTagExceptVariantIn::CodecVariantTagExceptTimestamp(Default::default());
                if let CodecVariantTagExceptVariantIn::CodecVariantTagExceptTimestamp(_o) = _out {
                    _b.as_borrowed_into(_o);
                }
            }
            CodecVariantTagExceptOwnedVariant::CodecVariantTagExceptNodeId(_b) => {
                *_out = CodecVariantTagExceptVariantIn::CodecVariantTagExceptNodeId(Default::default());
                if let CodecVariantTagExceptVariantIn::CodecVariantTagExceptNodeId(_o) = _out {
                    *_o = _b.clone();
                }
            }
            CodecVariantTagExceptOwnedVariant::CodecVariantTagExceptByEnc(_b) => {
                *_out = CodecVariantTagExceptVariantIn::CodecVariantTagExceptByEnc(Default::default());
                if let CodecVariantTagExceptVariantIn::CodecVariantTagExceptByEnc(_o) = _out {
                    *_o = _b.clone();
                }
            }
            CodecVariantTagExceptOwnedVariant::Default(CodecVariantTagExceptDefaultArm { tag, body }) => {
                *_out = CodecVariantTagExceptVariantIn::Default(CodecVariantTagExceptDefaultArm { tag: *tag, body: Default::default() });
                if let CodecVariantTagExceptVariantIn::Default(CodecVariantTagExceptDefaultArm { body: _o, .. }) = _out {
                    body.as_borrowed_into(_o);
                }
            }
        }
        
    }
}

// The lent value at any profile `D` that holds its lists: what a decode of a
// frame gives where bytes and text borrow it, `CodecVariantTagExcept<'a>` being it
// at `Inline` (docs/adr/0077 §7).
#[allow(dead_code)]
impl<'a, D> CodecVariantTagExceptIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecVariantTagExceptLentStorage {
    /// Deep-copy this borrowed zero-copy view into an owned, lifetime-free
    /// [`CodecVariantTagExceptOwned`] held in the given storage profile. Call at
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
    pub fn try_into_owned_in<S: CodecVariantTagExceptFrom<'a>>(self) -> Result<CodecVariantTagExceptOwned<S>, CodecError> {
        Ok(CodecVariantTagExceptOwned {
            header: self.header,
            body: self.body.try_into_owned_in::<S>()?,
        })
    }

    /// The same projection at the build's default storage profile — growable
    /// where an allocator exists, inline on the heap-free tier.
    pub fn try_into_owned(self) -> Result<CodecVariantTagExceptOwned, CodecError> {
        self.try_into_owned_in()
    }
}

#[allow(dead_code)]
impl<S: CodecVariantTagExceptStorage> CodecVariantTagExceptOwned<S> {
    /// Re-borrow this owned value back into the zero-copy borrowed view —
    /// the inverse of `try_into_owned_in`. `encode` lives only on the
    /// borrowed view (the owned form is read-only), so an owned consumer
    /// reaches it via `as_borrowed` then `encode` / `encode_to_vec`.
    /// Each field is projected by reference — a cheap re-borrow, not a copy.
    pub fn as_borrowed(&self) -> CodecVariantTagExceptIn<::sce_forge_runtime::codec::Lent<'_, S>> {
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
    pub fn as_borrowed_into<'o>(&'o self, _out: &mut CodecVariantTagExceptIn<::sce_forge_runtime::codec::Lent<'o, S>>) {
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
    pub fn transcode_in<D: for<'x> CodecVariantTagExceptFrom<'x>>(&self) -> Result<CodecVariantTagExceptOwned<D>, CodecError> {
        self.as_borrowed().try_into_owned_in::<D>()
    }
}
