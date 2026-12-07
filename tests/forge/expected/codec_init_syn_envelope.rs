#![doc = "SCE-MAP: codec_init_syn_envelope:24 :: _forge_body"]
// SCE-MAP: codec_init_syn_envelope:24 :: _forge_body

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

use super::codec_init_syn_body::CodecInitSynBody;

/// A tag `CodecInitSynEnvelope` names no arm for, which its default arm holds: a
/// value inside the 5 bits the tag is read from and outside
/// every arm's tag (docs/adr/0065 §6 R3). A default arm is written with the tag
/// it holds and read back as the default arm, so no tag it holds is refused.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct CodecInitSynEnvelopeUnknownTag(u8);

#[allow(dead_code)]
impl CodecInitSynEnvelopeUnknownTag {
    /// `tag` as a tag no arm names, or `None` when it is past the tag's bits or
    /// is an arm's.
    pub const fn new(tag: u8) -> Option<Self> {
        match tag {
            1 => None,
            _ if tag > 31 => None,
            _ => Some(Self(tag)),
        }
    }

    /// The tag.
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl ::sce_forge_runtime::codec::UnknownTag for CodecInitSynEnvelopeUnknownTag {
    const SPACE: ::sce_forge_runtime::codec::TagSpace =
        ::sce_forge_runtime::codec::TagSpace::new(31, &[(1, 1)]);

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
pub enum CodecInitSynEnvelopeVariant {
    CodecInitSynBody(CodecInitSynBody),
    Default {
        tag: CodecInitSynEnvelopeUnknownTag,
        body: CodecInitSynBody,
    },
}

impl Default for CodecInitSynEnvelopeVariant {
    fn default() -> Self {
        // RFC variant-default-uniformity: pick the declared default
        // arm (`<sce:arm default="true"/>`) so a freshly-constructed
        // envelope round-trips byte-exactly through `encode() ->
        // decode()` — pairs with the inner codec's `<sce:flag value=>`
        // -baked `Default::default()` to close the dispatch loop.
        Self::CodecInitSynBody(CodecInitSynBody::default())
    }
}

// pub API: codecs are intended for cross-crate consumption (SCE_FORGE.md
// §6 codec). The kind-agnostic conformance harness only references a
// subset of fixtures, so unused-but-pub fields/methods would otherwise
// trigger dead_code on every codec build.
#[allow(dead_code)]
#[repr(C)]
#[derive(Default, Debug, Clone, PartialEq)]
pub struct CodecInitSynEnvelope {
    pub header: u8,
    pub body: CodecInitSynEnvelopeVariant,
}

// `CodecInitSynEnvelope` is not a table of its value's layout (docs/adr/0180, D1):
// the number `header.S` is an input a held codec says, which no table derives, so every build reads and writes it by its printed body.

#[allow(dead_code)]
impl CodecInitSynEnvelope {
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
                if !matches!(_out.body, CodecInitSynEnvelopeVariant::CodecInitSynBody(_)) {
                    _out.body = CodecInitSynEnvelopeVariant::CodecInitSynBody(CodecInitSynBody::default());
                }
                if let CodecInitSynEnvelopeVariant::CodecInitSynBody(_b) = &mut _out.body {
                    CodecInitSynBody::read_into(cursor, _b, (header >> 6) & 0x1);
                }
            }
            other => {
                if let CodecInitSynEnvelopeVariant::Default { tag, .. } = &mut _out.body {
                    *tag = CodecInitSynEnvelopeUnknownTag(other);
                } else {
                    _out.body = CodecInitSynEnvelopeVariant::Default {
                        tag: CodecInitSynEnvelopeUnknownTag(other),
                        body: CodecInitSynBody::default(),
                    };
                }
                if let CodecInitSynEnvelopeVariant::Default { body: _b, .. } = &mut _out.body {
                    CodecInitSynBody::read_into(cursor, _b, (header >> 6) & 0x1);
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

    pub fn s(&self) -> bool {
        (self.header & 0x40) != 0
    }

    pub fn set_s(&mut self, v: bool) {
        if v {
            self.header |= 0x40;
        } else {
            self.header &= !0x40;
        }
    }

    /// Worst-case encoded byte count for this codec — the upper bound
    /// against which `VecSink::new` reserves capacity in the
    /// `encode_to_vec` facade, and the natural reserve hint for
    /// caller-owned `SliceSink` allocations.
    pub const MAX_ENCODED_BYTES: usize = 5;

    /// Encode `self` into the caller-owned sink. Every value has a frame
    /// (docs/adr/0065), so the only error is the sink's own:
    /// `CodecError::BufferOverflow` from a bounded sink when the destination
    /// has insufficient remaining capacity, and none from a sink that cannot
    /// refuse (`VecSink`, `CountSink`).
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecInitSynEnvelopeWire::encode_form(self, w)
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

/// The arm of `CodecInitSynEnvelope`'s variant a value holds, each arm's body as the
/// source it says. The tag is not among them: `CodecInitSynEnvelope` derives it from
/// the arm, as it derives a length, and a default arm presents the tag
/// it could not name.
// A default arm's tag is read by the codec that embeds this one and
// derives its own carrier bits from the arm, which not every build uses.
#[allow(dead_code)]
pub enum CodecInitSynEnvelopeVariantForm<'s, A0: ?Sized, D: ?Sized> {
    CodecInitSynBody(&'s A0),
    Default { tag: CodecInitSynEnvelopeUnknownTag, body: &'s D },
}

impl<'s, A0: ?Sized, D: ?Sized> CodecInitSynEnvelopeVariantForm<'s, A0, D> {
    /// The tag of the arm this is: the value the document gives a known
    /// arm, and the tag a default arm holds. It is the tag the encode
    /// writes, or the one a caller hands the decode for a variant whose
    /// wire form carries none.
    pub fn tag(&self) -> u8 {
        match self {
            Self::CodecInitSynBody(_) => 1,
            Self::Default { tag, .. } => tag.get(),
        }
    }
}

// ── Form (docs/adr/0180, D5) ─────────────────────────────────────────
/// What a form of `CodecInitSynEnvelope` says beside the arm of its variant: its presented
/// fields, which the entry of an arm (`CodecInitSynEnvelopeWire::encode_{arm}`) reads
/// apart from the arm's body (docs/adr/0171).
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecInitSynEnvelopeSource`], by filling the
/// parts ([`CodecInitSynEnvelopeParts::of`]).
#[doc(hidden)]
pub trait CodecInitSynEnvelopeEnvelopeForm: ::sce_forge_runtime::__private::Form {
    /// The `header` field.
    fn header(&self) -> u8;
}

/// The forms of `CodecInitSynEnvelope` its printed body writes: their fields
/// ([`CodecInitSynEnvelopeEnvelopeForm`]) and the arm of the variant each holds, written by the
/// form the build gives the codec.
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecInitSynEnvelopeSource`], by filling the
/// parts ([`CodecInitSynEnvelopeParts::of`]).
#[doc(hidden)]
pub trait CodecInitSynEnvelopeForm: CodecInitSynEnvelopeEnvelopeForm {
    /// The arm of the variant this value holds.
    fn body(&self) -> CodecInitSynEnvelopeVariantForm<'_, impl super::codec_init_syn_body::CodecInitSynBodyForm, impl super::codec_init_syn_body::CodecInitSynBodyForm>;

    /// Write the value into `w` by the form the build gives the codec: its
    /// printed body, or its table. A parent writes a value it holds
    /// through this, whatever form the value is in.
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error>;
}

impl<T: CodecInitSynEnvelopeEnvelopeForm + ?Sized> CodecInitSynEnvelopeEnvelopeForm for &T {
    fn header(&self) -> u8 {
        (**self).header()
    }
}

impl<T: CodecInitSynEnvelopeForm + ?Sized> CodecInitSynEnvelopeForm for &T {
    fn body(&self) -> CodecInitSynEnvelopeVariantForm<'_, impl super::codec_init_syn_body::CodecInitSynBodyForm, impl super::codec_init_syn_body::CodecInitSynBodyForm> {
        (**self).body()
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        (**self).write_form(w)
    }
}

// ── Source (ADR 0058) ────────────────────────────────────────────────
/// What a value of `CodecInitSynEnvelope` says beside the arm of its variant: its presented
/// fields, each in the type its parts hold it in.
/// A consumer's type implements it, and its value reaches the encode through
/// the parts it fills ([`CodecInitSynEnvelopeParts::of`]), the one way in. A length, a count or
/// the flag a gated field is announced by is not among them; the encode
/// computes those from what is.
pub trait CodecInitSynEnvelopeEnvelopeSource {
    /// The `header` field.
    fn header(&self) -> u8;
}

/// What a value of `CodecInitSynEnvelope` says: its presented fields ([`CodecInitSynEnvelopeEnvelopeSource`]) and
/// the arm of its variant it holds, as its parts hold it.
pub trait CodecInitSynEnvelopeSource: CodecInitSynEnvelopeEnvelopeSource {
    /// The arm of the variant this value holds.
    fn body(&self) -> CodecInitSynEnvelopePartsBody;
}

/// The arm of `CodecInitSynEnvelope`'s variant that [`CodecInitSynEnvelopeParts`] holds, its body in place.
// The arms hold bodies of different sizes in place, as the value's enum
// does, which a table reads by its layout.
#[allow(dead_code, clippy::large_enum_variant)]
#[repr(C, u8)]
#[derive(Debug, Clone)]
pub enum CodecInitSynEnvelopePartsBody {
    CodecInitSynBody(super::codec_init_syn_body::CodecInitSynBodyParts) = 0,
    /// The tag the grammar could not name, and the body it holds.
    Default { tag: CodecInitSynEnvelopeUnknownTag, body: super::codec_init_syn_body::CodecInitSynBodyParts } = 1,
}

/// A value of `CodecInitSynEnvelope` held in the types a caller already has, which the
/// encode alone reads (docs/adr/0180, D5): each list a slice of its
/// entries' parts within its bound, each body its own parts in place and
/// each byte string a run of slices. A consumer's value is read into it
/// by [`Self::of`], the one way it reaches the encode.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecInitSynEnvelopeParts {
    /// The `header` field.
    pub header: u8,
    /// The arm of the variant this value holds.
    pub body: CodecInitSynEnvelopePartsBody,
}

/// The fields of [`CodecInitSynEnvelopeParts`] beside the arm of the variant, in the same
/// types: what the entry of an arm is handed with that arm's body
/// (docs/adr/0171).
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecInitSynEnvelopeEnvelopeParts {
    /// The `header` field.
    pub header: u8,
}

impl ::sce_forge_runtime::__private::Form for CodecInitSynEnvelopeParts {}

impl ::sce_forge_runtime::__private::Form for CodecInitSynEnvelopeEnvelopeParts {}

impl CodecInitSynEnvelopeEnvelopeForm for CodecInitSynEnvelopeParts {
    fn header(&self) -> u8 {
        self.header
    }
}

impl CodecInitSynEnvelopeForm for CodecInitSynEnvelopeParts {
    fn body(&self) -> CodecInitSynEnvelopeVariantForm<'_, impl super::codec_init_syn_body::CodecInitSynBodyForm, impl super::codec_init_syn_body::CodecInitSynBodyForm> {
        match &self.body {
            CodecInitSynEnvelopePartsBody::CodecInitSynBody(_b) => CodecInitSynEnvelopeVariantForm::CodecInitSynBody(_b),
            CodecInitSynEnvelopePartsBody::Default { tag, body } => CodecInitSynEnvelopeVariantForm::Default { tag: *tag, body },
        }
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecInitSynEnvelopeWire::write_printed(self, w)
    }
}

impl CodecInitSynEnvelopeEnvelopeForm for CodecInitSynEnvelopeEnvelopeParts {
    fn header(&self) -> u8 {
        self.header
    }
}

#[allow(dead_code)]
impl CodecInitSynEnvelopeParts {
    /// The parts of what `src` says, each accessor of [`CodecInitSynEnvelopeSource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecInitSynEnvelopeSource + ?Sized>(src: &S) -> Self {
        Self {
            header: src.header(),
            body: src.body(),
        }
    }

    /// Encode the parts into the caller-owned sink: the bytes the codec's
    /// `encode` writes for the value they hold, by the form the build gives
    /// the codec.
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecInitSynEnvelopeWire::encode_form(self, w)
    }
}

#[allow(dead_code)]
impl CodecInitSynEnvelopeEnvelopeParts {
    /// The parts of what `src` says, each accessor of [`CodecInitSynEnvelopeEnvelopeSource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecInitSynEnvelopeEnvelopeSource + ?Sized>(src: &S) -> Self {
        Self {
            header: src.header(),
        }
    }
}

impl ::sce_forge_runtime::__private::Form for CodecInitSynEnvelope {}

impl CodecInitSynEnvelopeEnvelopeForm for CodecInitSynEnvelope {
    fn header(&self) -> u8 {
        self.header
    }
}

impl CodecInitSynEnvelopeForm for CodecInitSynEnvelope {
    fn body(&self) -> CodecInitSynEnvelopeVariantForm<'_, impl super::codec_init_syn_body::CodecInitSynBodyForm, impl super::codec_init_syn_body::CodecInitSynBodyForm> {
        match &self.body {
            CodecInitSynEnvelopeVariant::CodecInitSynBody(_b) => CodecInitSynEnvelopeVariantForm::CodecInitSynBody(_b),
            CodecInitSynEnvelopeVariant::Default { tag, body } => CodecInitSynEnvelopeVariantForm::Default { tag: *tag, body },
        }
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecInitSynEnvelopeWire::write_printed(self, w)
    }
}

/// The codec `CodecInitSynEnvelope` itself: what writes a form of its value (its value,
/// its view or its parts, [`CodecInitSynEnvelopeParts`]), holding no value and naming no
/// storage profile. A parent and every form write through it, so a
/// profile that cannot hold some field is never asked for here
/// (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecInitSynEnvelopeWire;

#[allow(dead_code)]
impl CodecInitSynEnvelopeWire {
    /// Encode the value `src` holds into the caller-owned sink: the bytes
    /// `CodecInitSynEnvelope::encode` writes for it. A length, a count or a gate flag is
    /// computed from what
    /// `src` holds. Every value `src` can hold has a frame, so the
    /// only error is the sink's (docs/adr/0065).
    pub fn encode_form<S: CodecInitSynEnvelopeForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed(src, w)
    }

    /// The tag of the arm `src` holds ([`CodecInitSynEnvelopeVariantForm::tag`]).
    pub fn tag_of<S: CodecInitSynEnvelopeForm + ?Sized>(src: &S) -> u8 {
        src.body().tag()
    }

    /// [`Self::encode_form`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_printed<S: CodecInitSynEnvelopeForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        let _d_header_mid: u8 = src.body().tag();
        let _n_d_header_s_arm: usize = match src.body() {
            CodecInitSynEnvelopeVariantForm::CodecInitSynBody(_b) => usize::from(super::codec_init_syn_body::CodecInitSynBodyWire::input_s(_b)),
            CodecInitSynEnvelopeVariantForm::Default { body: _b, .. } => usize::from(super::codec_init_syn_body::CodecInitSynBodyWire::input_s(_b)),
        };
        let _v_header_s: u8 = _n_d_header_s_arm as u8;
        let _c_header: u8 = (((src.header() & !0x1F) | _d_header_mid) & !0x40) | (_v_header_s << 6);
        w.write_u8(_c_header)?;
        match src.body() {
            CodecInitSynEnvelopeVariantForm::CodecInitSynBody(_b) => super::codec_init_syn_body::CodecInitSynBodyForm::write_form(_b, w)?,
            CodecInitSynEnvelopeVariantForm::Default { body: _b, .. } => super::codec_init_syn_body::CodecInitSynBodyForm::write_form(_b, w)?,
        }
        Ok(())
    }

    /// The bytes [`Self::encode_form`] writes for `src`, found without
    /// writing them: the sum of the widths of its fields, each codec it
    /// holds by its own `size_of` (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    pub fn size_of<S: CodecInitSynEnvelopeForm + ?Sized>(src: &S) -> usize {
        let mut _n: usize = 0;
        let _d_header_mid: u8 = src.body().tag();
        let _n_d_header_s_arm: usize = match src.body() {
            CodecInitSynEnvelopeVariantForm::CodecInitSynBody(_b) => usize::from(super::codec_init_syn_body::CodecInitSynBodyWire::input_s(_b)),
            CodecInitSynEnvelopeVariantForm::Default { body: _b, .. } => usize::from(super::codec_init_syn_body::CodecInitSynBodyWire::input_s(_b)),
        };
        let _v_header_s: u8 = _n_d_header_s_arm as u8;
        let _c_header: u8 = (((src.header() & !0x1F) | _d_header_mid) & !0x40) | (_v_header_s << 6);
        _n += 1;
        _n += match src.body() {
            CodecInitSynEnvelopeVariantForm::CodecInitSynBody(_b) => super::codec_init_syn_body::CodecInitSynBodyWire::size_of(_b),
            CodecInitSynEnvelopeVariantForm::Default { body: _b, .. } => super::codec_init_syn_body::CodecInitSynBodyWire::size_of(_b),
        };
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecInitSynEnvelopePartsBody::CodecInitSynBody`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_init_syn_body<K: SceSink>(src: &CodecInitSynEnvelopeEnvelopeParts, body: &super::codec_init_syn_body::CodecInitSynBodyParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_init_syn_body(src, body, w)
    }

    /// [`Self::encode_codec_init_syn_body`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_init_syn_body<K: SceSink>(src: &CodecInitSynEnvelopeEnvelopeParts, body: &super::codec_init_syn_body::CodecInitSynBodyParts, w: &mut K) -> Result<(), K::Error> {
        let _d_header_mid: u8 = 1;
        let _n_d_header_s_arm: usize = usize::from(super::codec_init_syn_body::CodecInitSynBodyWire::input_s(body));
        let _v_header_s: u8 = _n_d_header_s_arm as u8;
        let _c_header: u8 = (((src.header() & !0x1F) | _d_header_mid) & !0x40) | (_v_header_s << 6);
        w.write_u8(_c_header)?;
        super::codec_init_syn_body::CodecInitSynBodyForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_init_syn_body`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_init_syn_body(src: &CodecInitSynEnvelopeEnvelopeParts, body: &super::codec_init_syn_body::CodecInitSynBodyParts) -> usize {
        let mut _n: usize = 0;
        let _d_header_mid: u8 = 1;
        let _n_d_header_s_arm: usize = usize::from(super::codec_init_syn_body::CodecInitSynBodyWire::input_s(body));
        let _v_header_s: u8 = _n_d_header_s_arm as u8;
        let _c_header: u8 = (((src.header() & !0x1F) | _d_header_mid) & !0x40) | (_v_header_s << 6);
        _n += 1;
        _n += super::codec_init_syn_body::CodecInitSynBodyWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the default arm, whose tag is `tag`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_default<K: SceSink>(src: &CodecInitSynEnvelopeEnvelopeParts, tag: CodecInitSynEnvelopeUnknownTag, body: &super::codec_init_syn_body::CodecInitSynBodyParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_default(src, tag, body, w)
    }

    /// [`Self::encode_default`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_default<K: SceSink>(src: &CodecInitSynEnvelopeEnvelopeParts, tag: CodecInitSynEnvelopeUnknownTag, body: &super::codec_init_syn_body::CodecInitSynBodyParts, w: &mut K) -> Result<(), K::Error> {
        let _d_header_mid: u8 = tag.get();
        let _n_d_header_s_arm: usize = usize::from(super::codec_init_syn_body::CodecInitSynBodyWire::input_s(body));
        let _v_header_s: u8 = _n_d_header_s_arm as u8;
        let _c_header: u8 = (((src.header() & !0x1F) | _d_header_mid) & !0x40) | (_v_header_s << 6);
        w.write_u8(_c_header)?;
        super::codec_init_syn_body::CodecInitSynBodyForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_default`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_default(src: &CodecInitSynEnvelopeEnvelopeParts, tag: CodecInitSynEnvelopeUnknownTag, body: &super::codec_init_syn_body::CodecInitSynBodyParts) -> usize {
        let mut _n: usize = 0;
        let _d_header_mid: u8 = tag.get();
        let _n_d_header_s_arm: usize = usize::from(super::codec_init_syn_body::CodecInitSynBodyWire::input_s(body));
        let _v_header_s: u8 = _n_d_header_s_arm as u8;
        let _c_header: u8 = (((src.header() & !0x1F) | _d_header_mid) & !0x40) | (_v_header_s << 6);
        _n += 1;
        _n += super::codec_init_syn_body::CodecInitSynBodyWire::size_of(body);
        _n
    }
}

impl<S: CodecInitSynEnvelopeForm + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S> for CodecInitSynEnvelopeWire {
    type Error<E> = E;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> where CodecError: From<K::Error> {
        <S as CodecInitSynEnvelopeForm>::write_form(src, w)
    }

    #[inline]
    fn size(src: &S) -> Result<usize, Self::Error<::core::convert::Infallible>> {
        Ok(Self::size_of(src))
    }
}

#[allow(dead_code)]
impl CodecInitSynEnvelopeWire {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: CodecInitSynEnvelopeForm + ?Sized>(src: &S) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: CodecInitSynEnvelopeForm + ?Sized>(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        <S as CodecInitSynEnvelopeForm>::write_form(src, &mut sink)?;
        Ok(sink.position())
    }
}
