#![doc = "SCE-MAP: codec_zenoh_push_body:30 :: _forge_body"]
// SCE-MAP: codec_zenoh_push_body:30 :: _forge_body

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

use super::codec_zenoh_put::CodecZenohPut;
use super::codec_zenoh_del::CodecZenohDel;

use super::codec_zenoh_put::CodecZenohPutView;
use super::codec_zenoh_del::CodecZenohDelView;

/// A tag `CodecZenohPushBody` names no arm for, which its default arm holds: a
/// value inside the 5 bits the tag is read from and outside
/// every arm's tag (docs/adr/0065 §6 R3). A default arm is written with the tag
/// it holds and read back as the default arm, so no tag it holds is refused.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct CodecZenohPushBodyUnknownTag(u8);

#[allow(dead_code)]
impl CodecZenohPushBodyUnknownTag {
    /// `tag` as a tag no arm names, or `None` when it is past the tag's bits or
    /// is an arm's.
    pub const fn new(tag: u8) -> Option<Self> {
        match tag {
            1..=2 => None,
            _ if tag > 31 => None,
            _ => Some(Self(tag)),
        }
    }

    /// The tag.
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl ::sce_forge_runtime::codec::UnknownTag for CodecZenohPushBodyUnknownTag {
    const SPACE: ::sce_forge_runtime::codec::TagSpace =
        ::sce_forge_runtime::codec::TagSpace::new(31, &[(1, 2)]);

    fn widened(self) -> u64 {
        u64::from(self.0)
    }

    fn from_admitted(tag: u64, _proof: ::sce_forge_runtime::codec::Admitted) -> Self {
        Self(tag as u8)
    }
}

// RFC §synth-5-B variant primitive: discriminated-union body for the
// codec's tag-field suffix. Each arm wraps an imported codec's decoded
// value; the optional Default arm preserves the runtime tag value
// alongside its catch-all body.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq)]
#[repr(C, u8)]
pub enum CodecZenohPushBodyVariant {
    CodecZenohPut(CodecZenohPut) = 0,
    CodecZenohDel(CodecZenohDel) = 1,
    Default {
        tag: CodecZenohPushBodyUnknownTag,
        body: CodecZenohPut,
    } = 2,
}

impl Default for CodecZenohPushBodyVariant {
    fn default() -> Self {
        // RFC variant-default-uniformity: pick the declared default
        // arm (`<sce:arm default="true"/>`) so a freshly-constructed
        // envelope round-trips byte-exactly through `encode() ->
        // decode()` — pairs with the inner codec's `<sce:flag value=>`
        // -baked `Default::default()` to close the dispatch loop.
        Self::CodecZenohPut(CodecZenohPut::default())
    }
}

// pub API: codecs are intended for cross-crate consumption (SCE_FORGE.md
// §6 codec). The kind-agnostic conformance harness only references a
// subset of fixtures, so unused-but-pub fields/methods would otherwise
// trigger dead_code on every codec build.
#[allow(dead_code)]
#[repr(C)]
#[derive(Default, Debug, Clone, PartialEq)]
pub struct CodecZenohPushBody {
    pub header: u8,
    pub body: CodecZenohPushBodyVariant,
}

#[allow(dead_code)]
impl CodecZenohPushBody {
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
    pub fn decode(cursor: &mut SceCursor<'_>) -> Result<Self, CodecError> {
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
    pub fn decode_into(cursor: &mut SceCursor<'_>, _out: &mut Self) -> Result<(), CodecError> {
        cursor.read_frame(|cursor| Self::read_into(cursor, _out))
    }

    /// Read the frame through `cursor`, the frame's reader, into `_out`: every
    /// read total, each refusal recorded in the reader and the first of them
    /// the frame's verdict, which the reader says once the frame is read
    /// (docs/adr/0128). A codec that embeds or dispatches to this one reads it
    /// through its own reader, so one frame has one verdict, and through this
    /// one function, out of line where the set reads it from two sites or more
    /// so that no site holds a copy (docs/adr/0136, docs/adr/0137).
    #[inline(never)]
    pub fn read_into(cursor: &mut SceReader<'_>, _out: &mut Self) {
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
        match header & 0x1F {
            1u8 => {
                if !matches!(_out.body, CodecZenohPushBodyVariant::CodecZenohPut(_)) {
                    _out.body = CodecZenohPushBodyVariant::CodecZenohPut(CodecZenohPut::default());
                }
                if let CodecZenohPushBodyVariant::CodecZenohPut(_b) = &mut _out.body {
                    CodecZenohPut::read_into(cursor, _b);
                }
            }
            2u8 => {
                if !matches!(_out.body, CodecZenohPushBodyVariant::CodecZenohDel(_)) {
                    _out.body = CodecZenohPushBodyVariant::CodecZenohDel(CodecZenohDel::default());
                }
                if let CodecZenohPushBodyVariant::CodecZenohDel(_b) = &mut _out.body {
                    CodecZenohDel::read_into(cursor, _b);
                }
            }
            other => {
                if let CodecZenohPushBodyVariant::Default { tag, .. } = &mut _out.body {
                    *tag = CodecZenohPushBodyUnknownTag(other);
                } else {
                    _out.body = CodecZenohPushBodyVariant::Default {
                        tag: CodecZenohPushBodyUnknownTag(other),
                        body: CodecZenohPut::default(),
                    };
                }
                if let CodecZenohPushBodyVariant::Default { body: _b, .. } = &mut _out.body {
                    CodecZenohPut::read_into(cursor, _b);
                }
            }
        }
        _out.header = header;

    }

    /// [`Self::read_into`] of a value of its own: a list's entry, which the
    /// list then holds.
    pub fn read(cursor: &mut SceReader<'_>) -> Self {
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

    pub fn rest(&self) -> u8 {
        (self.header >> 5) & 0x07
    }

    pub fn set_rest(&mut self, v: u8) {
        self.header = (self.header & !0xE0) | ((v & 0x07) << 5);
    }

    /// Worst-case encoded byte count for this codec — the upper bound
    /// against which `VecSink::new` reserves capacity in the
    /// `encode_to_vec` facade, and the natural reserve hint for
    /// caller-owned `SliceSink` allocations.
    pub const MAX_ENCODED_BYTES: usize = 2;

    /// Encode `self` into the caller-owned sink. Every value has a frame
    /// (docs/adr/0065), so the only error is the sink's own:
    /// `CodecError::BufferOverflow` from a bounded sink when the destination
    /// has insufficient remaining capacity, and none from a sink that cannot
    /// refuse (`VecSink`, `CountSink`).
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecZenohPushBodyWire::encode_source(self, w)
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
    pub fn encode_to_vec(&self) -> Vec<u8> {
        let mut _sce_v: Vec<u8> = Vec::with_capacity(Self::MAX_ENCODED_BYTES);
        let Ok(()) = self.encode(&mut VecSink::new(&mut _sce_v));
        _sce_v
    }
}

/// The arm of `CodecZenohPushBody`'s variant a value holds, each arm's body as the
/// source it says. The tag is not among them: `CodecZenohPushBody` derives it from
/// the arm, as it derives a length, and a default arm presents the tag
/// it could not name.
// A default arm's tag is read by the codec that embeds this one and
// derives its own carrier bits from the arm, which not every build uses.
#[allow(dead_code)]
pub enum CodecZenohPushBodyVariantSource<'s, A0: ?Sized, A1: ?Sized, D: ?Sized> {
    CodecZenohPut(&'s A0),
    CodecZenohDel(&'s A1),
    Default { tag: CodecZenohPushBodyUnknownTag, body: &'s D },
}

impl<'s, A0: ?Sized, A1: ?Sized, D: ?Sized> CodecZenohPushBodyVariantSource<'s, A0, A1, D> {
    /// The tag of the arm this is: the value the document gives a known
    /// arm, and the tag a default arm holds. It is the tag the encode
    /// writes, or the one a caller hands the decode for a variant whose
    /// wire form carries none.
    pub fn tag(&self) -> u8 {
        match self {
            Self::CodecZenohPut(_) => 1,
            Self::CodecZenohDel(_) => 2,
            Self::Default { tag, .. } => tag.get(),
        }
    }
}

// ── Source (ADR 0058) ────────────────────────────────────────────────
/// What a value of `CodecZenohPushBody` says beside the arm of its variant: its
/// presented fields. A length, a count or the flag a gated field is
/// announced by is not among them; the encode computes those from what
/// is. The entry of an arm (`CodecZenohPushBodyWire::encode_{arm}`) reads them here
/// and the arm's body apart (docs/adr/0171).
pub trait CodecZenohPushBodyEnvelopeSource {
    /// The `header` field.
    fn header(&self) -> u8;
}

/// What a value of `CodecZenohPushBody` says: its presented fields
/// ([`CodecZenohPushBodyEnvelopeSource`]) and the arm of its variant it holds. A length, a
/// count or the flag a gated field is announced by is not among them;
/// the encode computes those from what is
/// ([`CodecZenohPushBodyWire::encode_source`]).
pub trait CodecZenohPushBodySource: CodecZenohPushBodyEnvelopeSource {
    /// The arm of the variant this value holds.
    fn body(&self) -> CodecZenohPushBodyVariantSource<'_, impl super::codec_zenoh_put::CodecZenohPutSource, impl super::codec_zenoh_del::CodecZenohDelSource, impl super::codec_zenoh_put::CodecZenohPutSource>;
}

impl<T: CodecZenohPushBodyEnvelopeSource + ?Sized> CodecZenohPushBodyEnvelopeSource for &T {
    fn header(&self) -> u8 {
        (**self).header()
    }
}

impl<T: CodecZenohPushBodySource + ?Sized> CodecZenohPushBodySource for &T {
    fn body(&self) -> CodecZenohPushBodyVariantSource<'_, impl super::codec_zenoh_put::CodecZenohPutSource, impl super::codec_zenoh_del::CodecZenohDelSource, impl super::codec_zenoh_put::CodecZenohPutSource> {
        (**self).body()
    }
}

/// The arm of `CodecZenohPushBody`'s variant that CodecZenohPushBodyParts holds.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub enum CodecZenohPushBodyPartsBody<'a> {
    CodecZenohPut(&'a super::codec_zenoh_put::CodecZenohPutParts),
    CodecZenohDel(&'a super::codec_zenoh_del::CodecZenohDelParts),
    /// The tag the grammar could not name, and the body it holds.
    Default { tag: CodecZenohPushBodyUnknownTag, body: &'a super::codec_zenoh_put::CodecZenohPutParts },
}

/// A value of `CodecZenohPushBody` held in the types a caller already has: a source
/// ([`CodecZenohPushBodySource`]) whose lists are slices within their bounds and whose
/// bodies are references.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub struct CodecZenohPushBodyParts<'a> {
    /// The `header` field.
    pub header: u8,
    /// The arm of the variant this value holds.
    pub body: CodecZenohPushBodyPartsBody<'a>,
}

/// The fields of [`CodecZenohPushBodyParts`] beside the arm of the variant, in the same
/// types: a source of what a value of `CodecZenohPushBody` says beside its arm
/// ([`CodecZenohPushBodyEnvelopeSource`]), which the entry of an arm is handed with that
/// arm's body (docs/adr/0171).
#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub struct CodecZenohPushBodyEnvelopeParts {
    /// The `header` field.
    pub header: u8,
}

impl<'a> CodecZenohPushBodyEnvelopeSource for CodecZenohPushBodyParts<'a> {
    fn header(&self) -> u8 {
        self.header
    }
}

impl<'a> CodecZenohPushBodySource for CodecZenohPushBodyParts<'a> {
    fn body(&self) -> CodecZenohPushBodyVariantSource<'_, impl super::codec_zenoh_put::CodecZenohPutSource, impl super::codec_zenoh_del::CodecZenohDelSource, impl super::codec_zenoh_put::CodecZenohPutSource> {
        match &self.body {
            CodecZenohPushBodyPartsBody::CodecZenohPut(_b) => CodecZenohPushBodyVariantSource::CodecZenohPut(*_b),
            CodecZenohPushBodyPartsBody::CodecZenohDel(_b) => CodecZenohPushBodyVariantSource::CodecZenohDel(*_b),
            CodecZenohPushBodyPartsBody::Default { tag, body } => CodecZenohPushBodyVariantSource::Default { tag: *tag, body: *body },
        }
    }
}

impl CodecZenohPushBodyEnvelopeSource for CodecZenohPushBodyEnvelopeParts {
    fn header(&self) -> u8 {
        self.header
    }
}

impl CodecZenohPushBodyEnvelopeSource for CodecZenohPushBody {
    fn header(&self) -> u8 {
        self.header
    }
}

impl CodecZenohPushBodySource for CodecZenohPushBody {
    fn body(&self) -> CodecZenohPushBodyVariantSource<'_, impl super::codec_zenoh_put::CodecZenohPutSource, impl super::codec_zenoh_del::CodecZenohDelSource, impl super::codec_zenoh_put::CodecZenohPutSource> {
        match &self.body {
            CodecZenohPushBodyVariant::CodecZenohPut(_b) => CodecZenohPushBodyVariantSource::CodecZenohPut(_b),
            CodecZenohPushBodyVariant::CodecZenohDel(_b) => CodecZenohPushBodyVariantSource::CodecZenohDel(_b),
            CodecZenohPushBodyVariant::Default { tag, body } => CodecZenohPushBodyVariantSource::Default { tag: *tag, body },
        }
    }
}

impl CodecZenohPushBodyEnvelopeSource for CodecZenohPushBodyView {
    fn header(&self) -> u8 {
        self.header
    }
}

impl CodecZenohPushBodySource for CodecZenohPushBodyView {
    fn body(&self) -> CodecZenohPushBodyVariantSource<'_, impl super::codec_zenoh_put::CodecZenohPutSource, impl super::codec_zenoh_del::CodecZenohDelSource, impl super::codec_zenoh_put::CodecZenohPutSource> {
        match &self.body {
            CodecZenohPushBodyViewVariant::CodecZenohPut(_b) => CodecZenohPushBodyVariantSource::CodecZenohPut(_b),
            CodecZenohPushBodyViewVariant::CodecZenohDel(_b) => CodecZenohPushBodyVariantSource::CodecZenohDel(_b),
            CodecZenohPushBodyViewVariant::Default { tag, body } => CodecZenohPushBodyVariantSource::Default { tag: *tag, body },
        }
    }
}

/// The codec `CodecZenohPushBody` itself: what writes a value read through
/// [`CodecZenohPushBodySource`], holding no value and naming no storage profile. Every
/// form of the value, a parent and a view write through it, so a profile
/// that cannot hold some field is never asked for here (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecZenohPushBodyWire;

#[allow(dead_code)]
impl CodecZenohPushBodyWire {
    /// Encode what `src` says into the caller-owned sink: the bytes
    /// `CodecZenohPushBody::encode` writes for the value it holds, read through
    /// [`CodecZenohPushBodySource`]. A length, a count or a gate flag is computed from what
    /// `src` presents. Every value `src` can present has a frame, so the
    /// only error is the sink's (docs/adr/0065).
    pub fn encode_source<S: CodecZenohPushBodySource + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_source(src, w)
    }

    /// The tag of the arm `src` holds ([`CodecZenohPushBodyVariantSource::tag`]).
    pub fn tag_of<S: CodecZenohPushBodySource + ?Sized>(src: &S) -> u8 {
        src.body().tag()
    }

    /// [`Self::encode_source`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_source<S: CodecZenohPushBodySource + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        let _d_header_mid: u8 = src.body().tag();
        let _c_header: u8 = (src.header() & !0x1F) | _d_header_mid;
        w.write_u8(_c_header)?;
        match src.body() {
            CodecZenohPushBodyVariantSource::CodecZenohPut(_b) => super::codec_zenoh_put::CodecZenohPutWire::write_source(_b, w)?,
            CodecZenohPushBodyVariantSource::CodecZenohDel(_b) => super::codec_zenoh_del::CodecZenohDelWire::write_source(_b, w)?,
            CodecZenohPushBodyVariantSource::Default { body: _b, .. } => super::codec_zenoh_put::CodecZenohPutWire::write_source(_b, w)?,
        }
        Ok(())
    }

    /// The bytes [`Self::write_source`] writes for `src`, counted with
    /// nothing written.
    #[doc(hidden)]
    pub fn count_source<S: CodecZenohPushBodySource + ?Sized>(src: &S) -> usize {
        let mut _c = ::sce_forge_runtime::codec::CountSink::new();
        let Ok(()) = Self::write_source(src, &mut _c);
        _c.len()
    }

    /// Encode what `src` says beside the arm and `body`, the body of
    /// the arm `CodecZenohPushBodyVariantSource::CodecZenohPut`, into the caller-owned sink: the bytes
    /// [`Self::encode_source`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_put<S: CodecZenohPushBodyEnvelopeSource + ?Sized, B: super::codec_zenoh_put::CodecZenohPutSource + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_put(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_put`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_put<S: CodecZenohPushBodyEnvelopeSource + ?Sized, B: super::codec_zenoh_put::CodecZenohPutSource + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {
        let _d_header_mid: u8 = 1;
        let _c_header: u8 = (src.header() & !0x1F) | _d_header_mid;
        w.write_u8(_c_header)?;
        super::codec_zenoh_put::CodecZenohPutWire::write_source(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_put`] writes for `src` and `body`,
    /// counted with nothing written.
    #[doc(hidden)]
    pub fn count_codec_zenoh_put<S: CodecZenohPushBodyEnvelopeSource + ?Sized, B: super::codec_zenoh_put::CodecZenohPutSource + ?Sized>(src: &S, body: &B) -> usize {
        let mut _c = ::sce_forge_runtime::codec::CountSink::new();
        let Ok(()) = Self::write_codec_zenoh_put(src, body, &mut _c);
        _c.len()
    }

    /// Encode what `src` says beside the arm and `body`, the body of
    /// the arm `CodecZenohPushBodyVariantSource::CodecZenohDel`, into the caller-owned sink: the bytes
    /// [`Self::encode_source`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_del<S: CodecZenohPushBodyEnvelopeSource + ?Sized, B: super::codec_zenoh_del::CodecZenohDelSource + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_del(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_del`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_del<S: CodecZenohPushBodyEnvelopeSource + ?Sized, B: super::codec_zenoh_del::CodecZenohDelSource + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {
        let _d_header_mid: u8 = 2;
        let _c_header: u8 = (src.header() & !0x1F) | _d_header_mid;
        w.write_u8(_c_header)?;
        super::codec_zenoh_del::CodecZenohDelWire::write_source(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_del`] writes for `src` and `body`,
    /// counted with nothing written.
    #[doc(hidden)]
    pub fn count_codec_zenoh_del<S: CodecZenohPushBodyEnvelopeSource + ?Sized, B: super::codec_zenoh_del::CodecZenohDelSource + ?Sized>(src: &S, body: &B) -> usize {
        let mut _c = ::sce_forge_runtime::codec::CountSink::new();
        let Ok(()) = Self::write_codec_zenoh_del(src, body, &mut _c);
        _c.len()
    }

    /// Encode what `src` says beside the arm and `body`, the body of
    /// the default arm, whose tag is `tag`, into the caller-owned sink: the bytes
    /// [`Self::encode_source`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_default<S: CodecZenohPushBodyEnvelopeSource + ?Sized, B: super::codec_zenoh_put::CodecZenohPutSource + ?Sized, K: SceSink>(src: &S, tag: CodecZenohPushBodyUnknownTag, body: &B, w: &mut K) -> Result<(), K::Error> {
        Self::write_default(src, tag, body, w)
    }

    /// [`Self::encode_default`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_default<S: CodecZenohPushBodyEnvelopeSource + ?Sized, B: super::codec_zenoh_put::CodecZenohPutSource + ?Sized, K: SceSink>(src: &S, tag: CodecZenohPushBodyUnknownTag, body: &B, w: &mut K) -> Result<(), K::Error> {
        let _d_header_mid: u8 = tag.get();
        let _c_header: u8 = (src.header() & !0x1F) | _d_header_mid;
        w.write_u8(_c_header)?;
        super::codec_zenoh_put::CodecZenohPutWire::write_source(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_default`] writes for `src` and `body`,
    /// counted with nothing written.
    #[doc(hidden)]
    pub fn count_default<S: CodecZenohPushBodyEnvelopeSource + ?Sized, B: super::codec_zenoh_put::CodecZenohPutSource + ?Sized>(src: &S, tag: CodecZenohPushBodyUnknownTag, body: &B) -> usize {
        let mut _c = ::sce_forge_runtime::codec::CountSink::new();
        let Ok(()) = Self::write_default(src, tag, body, &mut _c);
        _c.len()
    }
}

impl<S: CodecZenohPushBodySource + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S> for CodecZenohPushBodyWire {
    type Error<E> = E;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> where CodecError: From<K::Error> {
        Self::write_source(src, w)
    }
}

#[allow(dead_code)]
impl CodecZenohPushBodyWire {
    /// The size of the frame [`Self::encode_source`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: CodecZenohPushBodySource + ?Sized>(src: &S) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: CodecZenohPushBodySource + ?Sized>(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        Self::write_source(src, &mut sink)?;
        Ok(sink.position())
    }
}


// ── View (ADR 0049) ──────────────────────────────────────────────────
/// What a read of `CodecZenohPushBodyView` asks of the hook it shows each chain entry to
/// (docs/adr/0171): a `ChainHook` of the entry of every chain the read reaches, this
/// codec's and those of every codec it reads. Every type that is all of them is one,
/// `()` among them. The view's table shows each entry it reads to the `ChainHook` of
/// the entry's type, which the trait answers (docs/adr/0180, D4).
#[allow(dead_code)]
pub trait CodecZenohPushBodyHook<'f>: super::codec_zenoh_put::CodecZenohPutHook<'f> + super::codec_zenoh_del::CodecZenohDelHook<'f> {
    /// Whether the `ChainHook` of the type of `entry`, an entry the view's table
    /// reads, judges the entries of a chain by what it admits; `None` for an entry
    /// of a type no chain the read reaches holds.
    #[doc(hidden)]
    fn table_admits(&self, entry: &'static ::sce_forge_runtime::table::TableKey) -> Option<bool> {
        if let Some(admits) = <Self as super::codec_zenoh_put::CodecZenohPutHook<'f>>::table_admits(self, entry) {
            return Some(admits);
        }
        if let Some(admits) = <Self as super::codec_zenoh_del::CodecZenohDelHook<'f>>::table_admits(self, entry) {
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
        if let Some(shown) = <Self as super::codec_zenoh_put::CodecZenohPutHook<'f>>::show_table_entry(self, site, bytes, entry) {
            return Some(shown);
        }
        if let Some(shown) = <Self as super::codec_zenoh_del::CodecZenohDelHook<'f>>::show_table_entry(self, site, bytes, entry) {
            return Some(shown);
        }
        None
    }
}

impl<'f, H: ?Sized> CodecZenohPushBodyHook<'f> for H where H: super::codec_zenoh_put::CodecZenohPutHook<'f> + super::codec_zenoh_del::CodecZenohDelHook<'f> {}

/// A `CodecZenohPushBodyHook` as the hook the table of `CodecZenohPushBodyView` shows each chain entry to
/// (docs/adr/0180, D4): each entry is shown to the `ChainHook` of its type, as the
/// printed read shows it, and judged by what its chain admits where that hook reads
/// as a participant.
#[allow(dead_code)]
pub struct CodecZenohPushBodyTableHook<'h, H: ?Sized>(pub &'h mut H);

impl<'f, H: ?Sized + CodecZenohPushBodyHook<'f>> ::sce_forge_runtime::table::TableHook<'f> for CodecZenohPushBodyTableHook<'_, H> {
    fn admits(&self, entry: &'static ::sce_forge_runtime::table::TableKey) -> bool {
        <H as CodecZenohPushBodyHook<'f>>::table_admits(self.0, entry).unwrap_or(true)
    }

    fn entry(
        &mut self,
        site: ::sce_forge_runtime::codec::ChainSite,
        bytes: &'f [u8],
        entry: ::sce_forge_runtime::table::ShownEntry<'_, 'f>,
    ) -> Result<(), ::sce_forge_runtime::codec::EntryRefused> {
        <H as CodecZenohPushBodyHook<'f>>::show_table_entry(self.0, site, bytes, entry).unwrap_or(Ok(()))
    }
}

/// How a list of `CodecZenohPushBody` reads its entries when it carries nothing from one
/// entry to the next: one walk for every such list of every codec.
#[allow(dead_code)]
pub struct CodecZenohPushBodyWalk;

impl ::sce_forge_runtime::codec::ListWalk<0> for CodecZenohPushBodyWalk {
    type Entry<'b> = CodecZenohPushBodyView;

    #[inline(always)]
    fn read<'b>(_r: &mut SceReader<'b>, _a: &[u8; 0]) -> Self::Entry<'b> {
        CodecZenohPushBodyView::read_with(_r, &mut ())
    }

    fn advance(_e: &Self::Entry<'_>, _s: &mut [u8; 0]) {  }
}

impl<'f, H: CodecZenohPushBodyHook<'f>> ::sce_forge_runtime::codec::ListWalkWith<'f, H, 0> for CodecZenohPushBodyWalk {
    #[inline(always)]
    fn read_with(_r: &mut SceReader<'f>, _a: &[u8; 0], _h: &mut H) -> Self::Entry<'f> {
        CodecZenohPushBodyView::read_with(_r, _h)
    }
}

/// The number each carrier of `CodecZenohPushBody` holds, by its place among its
/// fields: what the scan of a chain of it reads its rule's ranges off
/// (docs/adr/0173).
impl ::sce_forge_runtime::codec::EntryCarriers for CodecZenohPushBodyView {
    #[inline]
    fn carrier(&self, field: u8) -> u64 {
        match field {
            0 => u64::from(self.header),
            _ => 0,
        }
    }
}
// `CodecZenohPushBodyView` is what a decode of `CodecZenohPushBody` learned, not a
// copy of what the wire repeated: a scalar, a string or a bytes field is held
// as `CodecZenohPushBody` holds it, an embedded body or a variant arm as its
// own view, and a bounded list as the frame it was read from, how many entries
// it holds and what a walk needs to read them again (`ListView`). Its size
// depends on the number of fields and not on any `sce:max-count`, so moving
// one copies a few words however long its lists may be. `decode` refuses the
// frames `CodecZenohPushBody::decode` refuses, with the same error: the entries
// are decoded once to check them, and a walk afterwards cannot fail.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq)]
#[repr(C, u8)]
pub enum CodecZenohPushBodyViewVariant {
    CodecZenohPut(CodecZenohPutView) = 0,
    CodecZenohDel(CodecZenohDelView) = 1,
    Default {
        tag: CodecZenohPushBodyUnknownTag,
        body: CodecZenohPutView,
    } = 2,
}

impl Default for CodecZenohPushBodyViewVariant {
    fn default() -> Self {
        Self::CodecZenohPut(CodecZenohPutView::default())
    }
}

#[allow(dead_code)]
#[repr(C)]
#[derive(Default, Debug, Clone, PartialEq)]
pub struct CodecZenohPushBodyView {
    pub header: u8,
    pub body: CodecZenohPushBodyViewVariant,
}

#[allow(dead_code)]
impl CodecZenohPushBodyView {
    /// A view with every field at its own type's [`Default`]: the destination
    /// [`Self::decode_into`] fills.
    pub fn new() -> Self {
        Self::default()
    }

    /// Decode the next frame from `cursor`: the bytes, the bounds and the
    /// errors of [`CodecZenohPushBody::decode`], held as a view. On success the
    /// cursor advances past the consumed bytes; on a refusal it does not move.
    /// The view is the value its read builds, answered as it is: no default of
    /// it is made first and copied over (docs/adr/0137).
    pub fn decode(cursor: &mut SceCursor<'_>) -> Result<Self, CodecError> {
        cursor.read_frame(Self::read)
    }

    /// [`Self::decode`] into a destination the caller owns. On `Err`, `_out`
    /// holds what the reads made of the frame and is not to be read.
    pub fn decode_into(cursor: &mut SceCursor<'_>, _out: &mut Self) -> Result<(), CodecError> {
        cursor.read_frame(|cursor| *_out = Self::read(cursor))
    }

    /// Read the frame through `cursor`, the frame's reader, as a view built
    /// once from what its reads return (docs/adr/0128): a view is a value of a
    /// few words, so no field of it is written first with a default and then
    /// with what the frame says, and no arm's body is installed before it is
    /// read. Every read is total, each refusal is recorded in the reader and the
    /// first of them is the frame's verdict.
    pub fn read(cursor: &mut SceReader<'_>) -> Self {
        Self::read_with(cursor, &mut ())
    }

    /// [`Self::read`], each entry of every chain the frame holds, this view's
    /// and those of every body it reads, shown to `_hook` right after the entry
    /// is read (docs/adr/0130). What the hook refuses is the frame's refusal.
    /// The hook is generic, so a read with `()` is [`Self::read`] itself. A
    /// view that embeds, dispatches to or lists this one reads it through this
    /// one function, out of line where the set reads it from two sites or more
    /// so that no site holds a copy (docs/adr/0136, docs/adr/0137).
    #[inline(never)]
    pub fn read_with<'f, H: CodecZenohPushBodyHook<'f>>(cursor: &mut SceReader<'f>, _hook: &mut H) -> Self {
        // Decode fixed prefix (RFC §synth-5-B variant primitive: fields
        // sit before the variant suffix on the wire).
        let raw = cursor.take_array::<1>();
        let header = raw[0];
        // Dispatch on the tag field; each arm reads its body's view as a value
        // from the reader and is made of it once, so no arm is installed
        // holding a default body before its body is read (docs/adr/0128). The
        // default arm (when declared) carries the runtime tag value so encode
        // can round-trip it back onto the wire.
        let body = match header & 0x1F {
            1u8 => CodecZenohPushBodyViewVariant::CodecZenohPut(CodecZenohPutView::read_with(cursor, _hook)),
            2u8 => CodecZenohPushBodyViewVariant::CodecZenohDel(CodecZenohDelView::read_with(cursor, _hook)),
            other => CodecZenohPushBodyViewVariant::Default {
                tag: CodecZenohPushBodyUnknownTag(other),
                body: CodecZenohPutView::read_with(cursor, _hook),
            },
        };
        Self {
            header,
            body,
        }

    }

    /// [`Self::decode_into`] with each chain entry shown to `hook`
    /// ([`Self::read_with`]); the frame's verdict is the first refusal, the
    /// hook's among them.
    pub fn decode_with<'f, H: CodecZenohPushBodyHook<'f>>(cursor: &mut SceCursor<'f>, _out: &mut Self, hook: &mut H) -> Result<(), CodecError> {
        cursor.read_frame(|cursor| *_out = Self::read_with(cursor, hook))
    }

    /// [`Self::read`] into a destination the caller owns.
    pub fn read_into(cursor: &mut SceReader<'_>, _out: &mut Self) {
        *_out = Self::read(cursor);
    }

    /// Fill `_out`, the builder form [`CodecZenohPushBody`] a sender fills and
    /// encodes, with what this view says: every field, each embedded body, the
    /// variant arm, and each list entry as the walk yields it, built in the
    /// destination where it will live. Fails only where the destination cannot
    /// hold it, which a destination of the same declared bounds does.
    // The name every view's method has (ADR 0049), which borrows because a
    // view is read, not consumed. Clippy leaves an exported method's name
    // alone; a crate that includes this module privately is asked to rename
    // it, and the one name is what lets a codec reach every view it holds.
    #[allow(clippy::wrong_self_convention)]
    pub fn into_builder(&self, _out: &mut CodecZenohPushBody) -> Result<(), CodecError> {
        _out.header = self.header;
        match &self.body {
            CodecZenohPushBodyViewVariant::CodecZenohPut(_b) => {
                _out.body = CodecZenohPushBodyVariant::CodecZenohPut(Default::default());
                if let CodecZenohPushBodyVariant::CodecZenohPut(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecZenohPushBodyViewVariant::CodecZenohDel(_b) => {
                _out.body = CodecZenohPushBodyVariant::CodecZenohDel(Default::default());
                if let CodecZenohPushBodyVariant::CodecZenohDel(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecZenohPushBodyViewVariant::Default { tag, body } => {
                _out.body = CodecZenohPushBodyVariant::Default {
                    tag: *tag,
                    body: Default::default(),
                };
                if let CodecZenohPushBodyVariant::Default { body: _o, .. } = &mut _out.body {
                    body.into_builder(_o)?;
                }
            }
        }
        Ok(())
    }

    /// Worst-case encoded byte count for this codec, as
    /// [`CodecZenohPushBody::MAX_ENCODED_BYTES`].
    pub const MAX_ENCODED_BYTES: usize = 2;

    /// Encode what this view says into the caller-owned sink: the bytes
    /// [`CodecZenohPushBody::encode`] writes for the value [`Self::into_builder`]
    /// fills, written straight from the view, walking each list, without the
    /// builder. It writes the canonical wire, not the frame the view was decoded
    /// from, so a frame `decode` accepted in a form that is not canonical is
    /// not passed on as it came.
    pub fn encode<S: SceSink>(&self, w: &mut S) -> Result<(), S::Error> {
        CodecZenohPushBodyWire::encode_source(self, w)
    }

    /// Heap-backed convenience facade over [`Self::encode`], which refuses no
    /// value (docs/adr/0065).
    #[cfg(feature = "alloc")]
    pub fn encode_to_vec(&self) -> Vec<u8> {
        let mut _sce_v: Vec<u8> = Vec::with_capacity(Self::MAX_ENCODED_BYTES);
        let Ok(()) = self.encode(&mut VecSink::new(&mut _sce_v));
        _sce_v
    }

    pub fn mid(&self) -> u8 {
        self.header & 0x1F
    }

    pub fn rest(&self) -> u8 {
        (self.header >> 5) & 0x07
    }

}
