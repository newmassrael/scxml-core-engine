#![doc = "SCE-MAP: codec_zenoh_push_body:30 :: _forge_body"]
// SCE-MAP: codec_zenoh_push_body:30 :: _forge_body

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
    /// more bytes have arrived (RFC §synth-5-B, docs/adr/0128).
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

    /// The largest frame of this codec: no value encodes to more bytes.
    /// What `encode_to_vec` reserves, and the size of a caller-owned
    /// `SliceSink` that holds every frame.
    pub const MAX_ENCODED_BYTES: usize = 2;

    /// Encode `self` into the caller-owned sink. Every value has a frame
    /// (docs/adr/0065), so the only error is the sink's own:
    /// `CodecError::BufferOverflow` from a bounded sink when the destination
    /// has insufficient remaining capacity, and none from a sink that cannot
    /// refuse (`VecSink`, `CountSink`).
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecZenohPushBodyWire::encode_form(self, w)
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
        pub fn encode_to_vec(&self) -> Vec<u8> {
            let mut _sce_v: Vec<u8> = Vec::with_capacity(Self::MAX_ENCODED_BYTES);
            let Ok(()) = self.encode(&mut VecSink::new(&mut _sce_v));
            _sce_v
        }
    }
}

/// The arm of `CodecZenohPushBody`'s variant a value holds, each arm's body as the
/// source it says. The tag is not among them: `CodecZenohPushBody` derives it from
/// the arm, as it derives a length, and a default arm presents the tag
/// it could not name.
// A default arm's tag is read by the codec that embeds this one and
// derives its own carrier bits from the arm, which not every build uses.
#[allow(dead_code)]
pub enum CodecZenohPushBodyVariantForm<'s, A0: ?Sized, A1: ?Sized, D: ?Sized> {
    CodecZenohPut(&'s A0),
    CodecZenohDel(&'s A1),
    Default { tag: CodecZenohPushBodyUnknownTag, body: &'s D },
}

impl<'s, A0: ?Sized, A1: ?Sized, D: ?Sized> CodecZenohPushBodyVariantForm<'s, A0, A1, D> {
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

// ── Form (docs/adr/0180, D5) ─────────────────────────────────────────
/// What a form of `CodecZenohPushBody` says beside the arm of its variant: its presented
/// fields, which the entry of an arm (`CodecZenohPushBodyWire::encode_{arm}`) reads
/// apart from the arm's body (docs/adr/0171).
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecZenohPushBodySource`], by filling the
/// parts ([`CodecZenohPushBodyParts::of`]).
#[doc(hidden)]
pub trait CodecZenohPushBodyEnvelopeForm: ::sce_forge_runtime::__private::Form {
    /// The `header` field.
    fn header(&self) -> u8;
}

/// The forms of `CodecZenohPushBody` its printed body writes: their fields
/// ([`CodecZenohPushBodyEnvelopeForm`]) and the arm of the variant each holds, written by the
/// form the build gives the codec.
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecZenohPushBodySource`], by filling the
/// parts ([`CodecZenohPushBodyParts::of`]).
#[doc(hidden)]
pub trait CodecZenohPushBodyForm: CodecZenohPushBodyEnvelopeForm {
    /// The arm of the variant this value holds.
    fn body(&self) -> CodecZenohPushBodyVariantForm<'_, impl super::codec_zenoh_put::CodecZenohPutForm, impl super::codec_zenoh_del::CodecZenohDelForm, impl super::codec_zenoh_put::CodecZenohPutForm>;

    /// Write the value into `w` by the form the build gives the codec: its
    /// printed body, or its table. A parent writes a value it holds
    /// through this, whatever form the value is in.
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error>;
}

impl<T: CodecZenohPushBodyEnvelopeForm + ?Sized> CodecZenohPushBodyEnvelopeForm for &T {
    fn header(&self) -> u8 {
        (**self).header()
    }
}

impl<T: CodecZenohPushBodyForm + ?Sized> CodecZenohPushBodyForm for &T {
    fn body(&self) -> CodecZenohPushBodyVariantForm<'_, impl super::codec_zenoh_put::CodecZenohPutForm, impl super::codec_zenoh_del::CodecZenohDelForm, impl super::codec_zenoh_put::CodecZenohPutForm> {
        (**self).body()
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        (**self).write_form(w)
    }
}

// ── Source (ADR 0058) ────────────────────────────────────────────────
/// What a value of `CodecZenohPushBody` says beside the arm of its variant: its presented
/// fields, each in the type its parts hold it in.
/// A consumer's type implements it, and its value reaches the encode through
/// the parts it fills ([`CodecZenohPushBodyParts::of`]), the one way in. A length, a count or
/// the flag a gated field is announced by is not among them; the encode
/// computes those from what is.
pub trait CodecZenohPushBodyEnvelopeSource {
    /// The `header` field.
    fn header(&self) -> u8;
}

/// What a value of `CodecZenohPushBody` says: its presented fields ([`CodecZenohPushBodyEnvelopeSource`]) and
/// the arm of its variant it holds, as its parts hold it.
pub trait CodecZenohPushBodySource: CodecZenohPushBodyEnvelopeSource {
    /// The arm of the variant this value holds.
    fn body(&self) -> CodecZenohPushBodyPartsBody;
}

/// The arm of `CodecZenohPushBody`'s variant that [`CodecZenohPushBodyParts`] holds, its body in place.
// The arms hold bodies of different sizes in place, as the value's enum
// does, which a table reads by its layout.
#[allow(dead_code, clippy::large_enum_variant)]
#[repr(C, u8)]
#[derive(Debug, Clone)]
pub enum CodecZenohPushBodyPartsBody {
    CodecZenohPut(super::codec_zenoh_put::CodecZenohPutParts) = 0,
    CodecZenohDel(super::codec_zenoh_del::CodecZenohDelParts) = 1,
    /// The tag the grammar could not name, and the body it holds.
    Default { tag: CodecZenohPushBodyUnknownTag, body: super::codec_zenoh_put::CodecZenohPutParts } = 2,
}

/// A value of `CodecZenohPushBody` held in the types a caller already has, which the
/// encode alone reads (docs/adr/0180, D5): each list a slice of its
/// entries' parts within its bound, each body its own parts in place and
/// each byte string a run of slices. A consumer's value is read into it
/// by [`Self::of`], the one way it reaches the encode.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecZenohPushBodyParts {
    /// The `header` field.
    pub header: u8,
    /// The arm of the variant this value holds.
    pub body: CodecZenohPushBodyPartsBody,
}

/// The fields of [`CodecZenohPushBodyParts`] beside the arm of the variant, in the same
/// types: what the entry of an arm is handed with that arm's body
/// (docs/adr/0171).
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecZenohPushBodyEnvelopeParts {
    /// The `header` field.
    pub header: u8,
}

impl ::sce_forge_runtime::__private::Form for CodecZenohPushBodyParts {}

impl ::sce_forge_runtime::__private::Form for CodecZenohPushBodyEnvelopeParts {}

impl CodecZenohPushBodyEnvelopeForm for CodecZenohPushBodyParts {
    fn header(&self) -> u8 {
        self.header
    }
}

impl CodecZenohPushBodyForm for CodecZenohPushBodyParts {
    fn body(&self) -> CodecZenohPushBodyVariantForm<'_, impl super::codec_zenoh_put::CodecZenohPutForm, impl super::codec_zenoh_del::CodecZenohDelForm, impl super::codec_zenoh_put::CodecZenohPutForm> {
        match &self.body {
            CodecZenohPushBodyPartsBody::CodecZenohPut(_b) => CodecZenohPushBodyVariantForm::CodecZenohPut(_b),
            CodecZenohPushBodyPartsBody::CodecZenohDel(_b) => CodecZenohPushBodyVariantForm::CodecZenohDel(_b),
            CodecZenohPushBodyPartsBody::Default { tag, body } => CodecZenohPushBodyVariantForm::Default { tag: *tag, body },
        }
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecZenohPushBodyWire::write_printed(self, w)
    }
}

impl CodecZenohPushBodyEnvelopeForm for CodecZenohPushBodyEnvelopeParts {
    fn header(&self) -> u8 {
        self.header
    }
}

#[allow(dead_code)]
impl CodecZenohPushBodyParts {
    /// The parts of what `src` says, each accessor of [`CodecZenohPushBodySource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecZenohPushBodySource + ?Sized>(src: &S) -> Self {
        Self {
            header: src.header(),
            body: src.body(),
        }
    }

    /// Encode the parts into the caller-owned sink: the bytes the codec's
    /// `encode` writes for the value they hold, by the form the build gives
    /// the codec.
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecZenohPushBodyWire::encode_form(self, w)
    }
}

#[allow(dead_code)]
impl CodecZenohPushBodyEnvelopeParts {
    /// The parts of what `src` says, each accessor of [`CodecZenohPushBodyEnvelopeSource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecZenohPushBodyEnvelopeSource + ?Sized>(src: &S) -> Self {
        Self {
            header: src.header(),
        }
    }
}

impl ::sce_forge_runtime::__private::Form for CodecZenohPushBody {}

impl CodecZenohPushBodyEnvelopeForm for CodecZenohPushBody {
    fn header(&self) -> u8 {
        self.header
    }
}

impl CodecZenohPushBodyForm for CodecZenohPushBody {
    fn body(&self) -> CodecZenohPushBodyVariantForm<'_, impl super::codec_zenoh_put::CodecZenohPutForm, impl super::codec_zenoh_del::CodecZenohDelForm, impl super::codec_zenoh_put::CodecZenohPutForm> {
        match &self.body {
            CodecZenohPushBodyVariant::CodecZenohPut(_b) => CodecZenohPushBodyVariantForm::CodecZenohPut(_b),
            CodecZenohPushBodyVariant::CodecZenohDel(_b) => CodecZenohPushBodyVariantForm::CodecZenohDel(_b),
            CodecZenohPushBodyVariant::Default { tag, body } => CodecZenohPushBodyVariantForm::Default { tag: *tag, body },
        }
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecZenohPushBodyWire::write_printed(self, w)
    }
}

impl ::sce_forge_runtime::__private::Form for CodecZenohPushBodyView {}

impl CodecZenohPushBodyEnvelopeForm for CodecZenohPushBodyView {
    fn header(&self) -> u8 {
        self.header
    }
}

impl CodecZenohPushBodyForm for CodecZenohPushBodyView {
    fn body(&self) -> CodecZenohPushBodyVariantForm<'_, impl super::codec_zenoh_put::CodecZenohPutForm, impl super::codec_zenoh_del::CodecZenohDelForm, impl super::codec_zenoh_put::CodecZenohPutForm> {
        match &self.body {
            CodecZenohPushBodyViewVariant::CodecZenohPut(_b) => CodecZenohPushBodyVariantForm::CodecZenohPut(_b),
            CodecZenohPushBodyViewVariant::CodecZenohDel(_b) => CodecZenohPushBodyVariantForm::CodecZenohDel(_b),
            CodecZenohPushBodyViewVariant::Default { tag, body } => CodecZenohPushBodyVariantForm::Default { tag: *tag, body },
        }
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecZenohPushBodyWire::write_printed(self, w)
    }
}

/// The codec `CodecZenohPushBody` itself: what writes a form of its value (its value,
/// its view or its parts, [`CodecZenohPushBodyParts`]), holding no value and naming no
/// storage profile. A parent and every form write through it, so a
/// profile that cannot hold some field is never asked for here
/// (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecZenohPushBodyWire;

#[allow(dead_code)]
impl CodecZenohPushBodyWire {
    /// Encode the value `src` holds into the caller-owned sink: the bytes
    /// `CodecZenohPushBody::encode` writes for it. A length, a count or a gate flag is
    /// computed from what
    /// `src` holds. Every value `src` can hold has a frame, so the
    /// only error is the sink's (docs/adr/0065).
    pub fn encode_form<S: CodecZenohPushBodyForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed(src, w)
    }

    /// The tag of the arm `src` holds ([`CodecZenohPushBodyVariantForm::tag`]).
    pub fn tag_of<S: CodecZenohPushBodyForm + ?Sized>(src: &S) -> u8 {
        src.body().tag()
    }

    /// [`Self::encode_form`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_printed<S: CodecZenohPushBodyForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        let _d_header_mid: u8 = src.body().tag();
        let _c_header: u8 = (src.header() & !0x1F) | _d_header_mid;
        w.write_u8(_c_header)?;
        match src.body() {
            CodecZenohPushBodyVariantForm::CodecZenohPut(_b) => super::codec_zenoh_put::CodecZenohPutForm::write_form(_b, w)?,
            CodecZenohPushBodyVariantForm::CodecZenohDel(_b) => super::codec_zenoh_del::CodecZenohDelForm::write_form(_b, w)?,
            CodecZenohPushBodyVariantForm::Default { body: _b, .. } => super::codec_zenoh_put::CodecZenohPutForm::write_form(_b, w)?,
        }
        Ok(())
    }

    /// The bytes [`Self::encode_form`] writes for `src`, found without
    /// writing them: the sum of the widths of its fields, each codec it
    /// holds by its own `size_of` (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    pub fn size_of<S: CodecZenohPushBodyForm + ?Sized>(src: &S) -> usize {
        let mut _n: usize = 0;
        let _d_header_mid: u8 = src.body().tag();
        let _c_header: u8 = (src.header() & !0x1F) | _d_header_mid;
        _n += 1;
        _n += match src.body() {
            CodecZenohPushBodyVariantForm::CodecZenohPut(_b) => super::codec_zenoh_put::CodecZenohPutWire::size_of(_b),
            CodecZenohPushBodyVariantForm::CodecZenohDel(_b) => super::codec_zenoh_del::CodecZenohDelWire::size_of(_b),
            CodecZenohPushBodyVariantForm::Default { body: _b, .. } => super::codec_zenoh_put::CodecZenohPutWire::size_of(_b),
        };
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecZenohPushBodyPartsBody::CodecZenohPut`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_put<K: SceSink>(src: &CodecZenohPushBodyEnvelopeParts, body: &super::codec_zenoh_put::CodecZenohPutParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_put(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_put`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_put<K: SceSink>(src: &CodecZenohPushBodyEnvelopeParts, body: &super::codec_zenoh_put::CodecZenohPutParts, w: &mut K) -> Result<(), K::Error> {
        let _d_header_mid: u8 = 1;
        let _c_header: u8 = (src.header() & !0x1F) | _d_header_mid;
        w.write_u8(_c_header)?;
        super::codec_zenoh_put::CodecZenohPutForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_put`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_put(src: &CodecZenohPushBodyEnvelopeParts, body: &super::codec_zenoh_put::CodecZenohPutParts) -> usize {
        let mut _n: usize = 0;
        let _d_header_mid: u8 = 1;
        let _c_header: u8 = (src.header() & !0x1F) | _d_header_mid;
        _n += 1;
        _n += super::codec_zenoh_put::CodecZenohPutWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecZenohPushBodyPartsBody::CodecZenohDel`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_del<K: SceSink>(src: &CodecZenohPushBodyEnvelopeParts, body: &super::codec_zenoh_del::CodecZenohDelParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_del(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_del`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_del<K: SceSink>(src: &CodecZenohPushBodyEnvelopeParts, body: &super::codec_zenoh_del::CodecZenohDelParts, w: &mut K) -> Result<(), K::Error> {
        let _d_header_mid: u8 = 2;
        let _c_header: u8 = (src.header() & !0x1F) | _d_header_mid;
        w.write_u8(_c_header)?;
        super::codec_zenoh_del::CodecZenohDelForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_del`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_del(src: &CodecZenohPushBodyEnvelopeParts, body: &super::codec_zenoh_del::CodecZenohDelParts) -> usize {
        let mut _n: usize = 0;
        let _d_header_mid: u8 = 2;
        let _c_header: u8 = (src.header() & !0x1F) | _d_header_mid;
        _n += 1;
        _n += super::codec_zenoh_del::CodecZenohDelWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the default arm, whose tag is `tag`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_default<K: SceSink>(src: &CodecZenohPushBodyEnvelopeParts, tag: CodecZenohPushBodyUnknownTag, body: &super::codec_zenoh_put::CodecZenohPutParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_default(src, tag, body, w)
    }

    /// [`Self::encode_default`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_default<K: SceSink>(src: &CodecZenohPushBodyEnvelopeParts, tag: CodecZenohPushBodyUnknownTag, body: &super::codec_zenoh_put::CodecZenohPutParts, w: &mut K) -> Result<(), K::Error> {
        let _d_header_mid: u8 = tag.get();
        let _c_header: u8 = (src.header() & !0x1F) | _d_header_mid;
        w.write_u8(_c_header)?;
        super::codec_zenoh_put::CodecZenohPutForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_default`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_default(src: &CodecZenohPushBodyEnvelopeParts, tag: CodecZenohPushBodyUnknownTag, body: &super::codec_zenoh_put::CodecZenohPutParts) -> usize {
        let mut _n: usize = 0;
        let _d_header_mid: u8 = tag.get();
        let _c_header: u8 = (src.header() & !0x1F) | _d_header_mid;
        _n += 1;
        _n += super::codec_zenoh_put::CodecZenohPutWire::size_of(body);
        _n
    }
}

impl<S: CodecZenohPushBodyForm + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S> for CodecZenohPushBodyWire {
    type Error<E> = E;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> where CodecError: From<K::Error> {
        <S as CodecZenohPushBodyForm>::write_form(src, w)
    }

    #[inline]
    fn size(src: &S) -> Result<usize, Self::Error<::core::convert::Infallible>> {
        Ok(Self::size_of(src))
    }
}

#[allow(dead_code)]
impl CodecZenohPushBodyWire {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: CodecZenohPushBodyForm + ?Sized>(src: &S) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: CodecZenohPushBodyForm + ?Sized>(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        <S as CodecZenohPushBodyForm>::write_form(src, &mut sink)?;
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

    /// The set of rules the `ChainHook` of the type of `entry` judges the entries
    /// of the chain `site` by (docs/adr/0199, D1); `None` for an entry of a type no
    /// chain the read reaches holds.
    #[doc(hidden)]
    fn table_admission(
        &self,
        entry: &'static ::sce_forge_runtime::table::TableKey,
        site: ::sce_forge_runtime::codec::ChainSite,
    ) -> Option<&'static ::sce_forge_runtime::codec::AdmissionSet> {
        if let Some(set) = <Self as super::codec_zenoh_put::CodecZenohPutHook<'f>>::table_admission(self, entry, site) {
            return Some(set);
        }
        if let Some(set) = <Self as super::codec_zenoh_del::CodecZenohDelHook<'f>>::table_admission(self, entry, site) {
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
        <Self as super::codec_zenoh_put::CodecZenohPutHook<'f>>::table_refused(self, entry, site, refused)
            || <Self as super::codec_zenoh_del::CodecZenohDelHook<'f>>::table_refused(self, entry, site, refused)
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

    fn admission(
        &self,
        entry: &'static ::sce_forge_runtime::table::TableKey,
        site: ::sce_forge_runtime::codec::ChainSite,
    ) -> &'static ::sce_forge_runtime::codec::AdmissionSet {
        <H as CodecZenohPushBodyHook<'f>>::table_admission(self.0, entry, site)
            .unwrap_or(&::sce_forge_runtime::codec::AdmissionSet::DOCUMENT)
    }

    fn refused(
        &mut self,
        entry: &'static ::sce_forge_runtime::table::TableKey,
        site: ::sce_forge_runtime::codec::ChainSite,
        refused: ::sce_forge_runtime::codec::RefusedEntry,
    ) {
        <H as CodecZenohPushBodyHook<'f>>::table_refused(self.0, entry, site, refused);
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

    /// [`Self::decode`] into a destination the caller owns, read where it
    /// stands ([`Self::read_into`]): no view is built elsewhere and copied in
    /// (docs/adr/0227). On `Err`, `_out` holds what the reads made of the
    /// frame and is not to be read.
    pub fn decode_into(cursor: &mut SceCursor<'_>, _out: &mut Self) -> Result<(), CodecError> {
        cursor.read_frame(|cursor| Self::read_into(cursor, _out))
    }

    /// Read the frame through `cursor`, the frame's reader, as a view built
    /// once from what its reads return (docs/adr/0128): a view is a value of a
    /// few words, so no field of it is written first with a default and then
    /// with what the frame says, and no arm's body is installed before it is
    /// read. Every read is total, each refusal is recorded in the reader and the
    /// first of them is the frame's verdict.
    ///
    /// No read of this view reaches a chain, so no hook is shown an entry: the
    /// body is read here, one function whatever hook [`Self::read_with`] is
    /// handed (docs/adr/0195), and a view that embeds, dispatches to or lists
    /// this one reads it through this one function, out of line where the set
    /// reads it from two sites or more so that no site holds a copy
    /// (docs/adr/0136, docs/adr/0137).
    #[inline(never)]
    pub fn read(cursor: &mut SceReader<'_>) -> Self {
        let _hook = &mut ();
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

    /// [`Self::read`], under the name every view reads with a chain hook
    /// (docs/adr/0130): no read of this view reaches a chain, so `_hook` is
    /// shown nothing and the read is one body whatever the hook
    /// (docs/adr/0195).
    #[inline(always)]
    pub fn read_with<'f, H: CodecZenohPushBodyHook<'f>>(cursor: &mut SceReader<'f>, _hook: &mut H) -> Self {
        Self::read(cursor)
    }

    /// [`Self::read`] into `_out`, the place the caller names
    /// (docs/adr/0227): each field is written there once and each body the
    /// view holds, an arm of its variant or an embedded body, is read where it
    /// stands in `_out`, in place where `_out` holds that arm or a present
    /// body already, as a destination read into frame after frame does, and
    /// otherwise read as a value and moved in once. No default is written
    /// first (docs/adr/0128). On a refusal `_out` holds what the reads made of
    /// the frame and is not to be read.
    ///
    /// No read of this view reaches a chain, so no hook is shown an entry: the
    /// body is read here, one function whatever hook
    /// [`Self::read_into_with`] is handed (docs/adr/0195).
    #[inline(never)]
    pub fn read_into(cursor: &mut SceReader<'_>, _out: &mut Self) {
        let _hook = &mut ();
        // Decode fixed prefix (RFC §synth-5-B variant primitive: fields
        // sit before the variant suffix on the wire).
        let raw = cursor.take_array::<1>();
        let header = raw[0];
        // Dispatch on the tag field; each arm reads its body's view where
        // `_out.body` holds it (docs/adr/0227): in place where it holds that
        // arm, as a destination read into frame after frame does, and as a
        // value moved in once where it holds another, so no arm is installed
        // holding a default body (docs/adr/0128). The default arm (when
        // declared) carries the runtime tag value so encode can round-trip it
        // back onto the wire.
        match header & 0x1F {
            1u8 => {
                if let CodecZenohPushBodyViewVariant::CodecZenohPut(_b) = &mut _out.body {
                    CodecZenohPutView::read_into_with(cursor, _b, _hook);
                } else {
                    _out.body = CodecZenohPushBodyViewVariant::CodecZenohPut(CodecZenohPutView::read_with(cursor, _hook));
                }
            }
            2u8 => {
                if let CodecZenohPushBodyViewVariant::CodecZenohDel(_b) = &mut _out.body {
                    CodecZenohDelView::read_into_with(cursor, _b, _hook);
                } else {
                    _out.body = CodecZenohPushBodyViewVariant::CodecZenohDel(CodecZenohDelView::read_with(cursor, _hook));
                }
            }
            other => {
                if let CodecZenohPushBodyViewVariant::Default { tag: _t, body: _b } = &mut _out.body {
                    *_t = CodecZenohPushBodyUnknownTag(other);
                    CodecZenohPutView::read_into_with(cursor, _b, _hook);
                } else {
                    _out.body = CodecZenohPushBodyViewVariant::Default {
                        tag: CodecZenohPushBodyUnknownTag(other),
                        body: CodecZenohPutView::read_with(cursor, _hook),
                    };
                }
            }
        }
        _out.header = header;

    }

    /// [`Self::read_into`], under the name every view reads into its place
    /// with a chain hook: no read of this view reaches a chain, so `_hook` is
    /// shown nothing and the read is one body whatever the hook
    /// (docs/adr/0195, docs/adr/0227).
    #[inline(always)]
    pub fn read_into_with<'f, H: CodecZenohPushBodyHook<'f>>(cursor: &mut SceReader<'f>, _out: &mut Self, _hook: &mut H) {
        Self::read_into(cursor, _out);
    }

    /// [`Self::decode_into`] with each chain entry shown to `hook`
    /// ([`Self::read_into_with`]), read where `_out` stands
    /// (docs/adr/0227); the frame's verdict is the first refusal, the hook's
    /// among them.
    pub fn decode_with<'f, H: CodecZenohPushBodyHook<'f>>(cursor: &mut SceCursor<'f>, _out: &mut Self, hook: &mut H) -> Result<(), CodecError> {
        cursor.read_frame(|cursor| Self::read_into_with(cursor, _out, hook))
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
        CodecZenohPushBodyWire::encode_form(self, w)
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

    pub fn mid(&self) -> u8 {
        self.header & 0x1F
    }

    pub fn rest(&self) -> u8 {
        (self.header >> 5) & 0x07
    }

}
