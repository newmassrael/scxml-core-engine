#![doc = "SCE-MAP: codec_variant_refuse_by_enc:9 :: _forge_body"]
// SCE-MAP: codec_variant_refuse_by_enc:9 :: _forge_body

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

/// A tag `CodecVariantRefuseByEnc` names no arm for, which its default arm holds: a
/// value inside the 8 bits the tag is read from and outside
/// every arm's tag (docs/adr/0065 §6 R3). A default arm is written with the tag
/// it holds and read back as the default arm, so no tag it holds is refused.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct CodecVariantRefuseByEncUnknownTag(u8);

#[allow(dead_code)]
impl CodecVariantRefuseByEncUnknownTag {
    /// `tag` as a tag no arm names, or `None` when it is past the tag's bits or
    /// is an arm's.
    /// A tag a `<sce:refuse>` in force in this build covers is `None` too
    /// (docs/adr/0100 §2.3).
    pub const fn new(tag: u8) -> Option<Self> {
        match tag {
            0..=1 => None,
            _ if ::sce_forge_runtime::codec::TagSpace::rule_covers(tag as u64, 0x3, 0x3) => None,
            _ => Some(Self(tag)),
        }
    }

    /// The tag.
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl ::sce_forge_runtime::codec::UnknownTag for CodecVariantRefuseByEncUnknownTag {
    const SPACE: ::sce_forge_runtime::codec::TagSpace =
        ::sce_forge_runtime::codec::TagSpace::new(255, &[(0, 1)])            .refusing(&[(0x3, 0x3, true)]);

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
pub enum CodecVariantRefuseByEncVariant {
    CodecVariantTagExceptUnit(CodecVariantTagExceptUnit),
    CodecVariantTagExceptQos(CodecVariantTagExceptQos),
    Default {
        tag: CodecVariantRefuseByEncUnknownTag,
        body: CodecVariantTagExceptUnit,
    },
}

impl Default for CodecVariantRefuseByEncVariant {
    fn default() -> Self {
        // RFC variant-default-uniformity: pick the declared default
        // arm (`<sce:arm default="true"/>`) so a freshly-constructed
        // envelope round-trips byte-exactly through `encode() ->
        // decode()` — pairs with the inner codec's `<sce:flag value=>`
        // -baked `Default::default()` to close the dispatch loop.
        Self::CodecVariantTagExceptUnit(CodecVariantTagExceptUnit::default())
    }
}

// pub API: codecs are intended for cross-crate consumption (SCE_FORGE.md
// §6 codec). The kind-agnostic conformance harness only references a
// subset of fixtures, so unused-but-pub fields/methods would otherwise
// trigger dead_code on every codec build.
#[allow(dead_code)]
#[repr(C)]
#[derive(Default, Debug, Clone, PartialEq)]
pub struct CodecVariantRefuseByEnc {
    pub body: CodecVariantRefuseByEncVariant,
}

// `CodecVariantRefuseByEnc` is not a table of its value's layout (docs/adr/0180, D1):
// its variant refuses tags by rule (docs/adr/0100 §2), which no table's row states, so every build reads and writes it by its printed body.

#[allow(dead_code)]
impl CodecVariantRefuseByEnc {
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
    pub fn decode(cursor: &mut SceCursor<'_>, tag: u8) -> Result<Self, CodecError> {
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
    pub fn decode_into(cursor: &mut SceCursor<'_>, _out: &mut Self, tag: u8) -> Result<(), CodecError> {
        cursor.read_frame(|cursor| Self::read_into(cursor, _out, tag))
    }

    /// Read the frame through `cursor`, the frame's reader, into `_out`: every
    /// read total, each refusal recorded in the reader and the first of them
    /// the frame's verdict, which the reader says once the frame is read
    /// (docs/adr/0128). A codec that embeds or dispatches to this one reads it
    /// through its own reader, so one frame has one verdict, and through this
    /// one function, out of line where the set reads it from two sites or more
    /// so that no site holds a copy (docs/adr/0136, docs/adr/0137).
    pub fn read_into(cursor: &mut SceReader<'_>, _out: &mut Self, tag: u8) {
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
                if !matches!(_out.body, CodecVariantRefuseByEncVariant::CodecVariantTagExceptUnit(_)) {
                    _out.body = CodecVariantRefuseByEncVariant::CodecVariantTagExceptUnit(CodecVariantTagExceptUnit::default());
                }
                if let CodecVariantRefuseByEncVariant::CodecVariantTagExceptUnit(_b) = &mut _out.body {
                    CodecVariantTagExceptUnit::read_into(cursor, _b);
                }
            }
            1u8 => {
                if !matches!(_out.body, CodecVariantRefuseByEncVariant::CodecVariantTagExceptQos(_)) {
                    _out.body = CodecVariantRefuseByEncVariant::CodecVariantTagExceptQos(CodecVariantTagExceptQos::default());
                }
                if let CodecVariantRefuseByEncVariant::CodecVariantTagExceptQos(_b) = &mut _out.body {
                    CodecVariantTagExceptQos::read_into(cursor, _b);
                }
            }
            _t if ::sce_forge_runtime::codec::TagSpace::rule_covers(u64::from(_t), 0x3, 0x3) => cursor.fail(CodecError::TagRefused { rule: 0 }),
            other => {
                if let CodecVariantRefuseByEncVariant::Default { tag, .. } = &mut _out.body {
                    *tag = CodecVariantRefuseByEncUnknownTag(other);
                } else {
                    _out.body = CodecVariantRefuseByEncVariant::Default {
                        tag: CodecVariantRefuseByEncUnknownTag(other),
                        body: CodecVariantTagExceptUnit::default(),
                    };
                }
                if let CodecVariantRefuseByEncVariant::Default { body: _b, .. } = &mut _out.body {
                    CodecVariantTagExceptUnit::read_into(cursor, _b);
                }
            }
        }

    }

    /// [`Self::read_into`] of a value of its own: a list's entry, which the
    /// list then holds.
    pub fn read(cursor: &mut SceReader<'_>, tag: u8) -> Self {
        let mut _out = Self::default();
        Self::read_into(cursor, &mut _out, tag);
        _out
    }

    /// The largest frame of this codec: no value encodes to more bytes.
    /// What `encode_to_vec` reserves, and the size of a caller-owned
    /// `SliceSink` that holds every frame.
    pub const MAX_ENCODED_BYTES: usize = 9;

    /// The rules of the variant's `<sce:refuse>` children, `(mask, value)`,
    /// by ordinal, in every build: the rule a
    /// `CodecError::TagRefused { rule }` names, which refuses the tags `t`
    /// with `t & mask == value` that no arm names (docs/adr/0100 §8).
    pub const REFUSALS: &[(u64, u64)] = &[(0x3, 0x3)];

    /// Encode `self` into the caller-owned sink. Every value has a frame
    /// (docs/adr/0065), so the only error is the sink's own:
    /// `CodecError::BufferOverflow` from a bounded sink when the destination
    /// has insufficient remaining capacity, and none from a sink that cannot
    /// refuse (`VecSink`, `CountSink`).
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecVariantRefuseByEncWire::encode_form(self, w)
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

/// The arm of `CodecVariantRefuseByEnc`'s variant a value holds, each arm's body as the
/// source it says. The tag is not among them: `CodecVariantRefuseByEnc` derives it from
/// the arm, as it derives a length, and a default arm presents the tag
/// it could not name.
// A default arm's tag is read by the codec that embeds this one and
// derives its own carrier bits from the arm, which not every build uses.
#[allow(dead_code)]
pub enum CodecVariantRefuseByEncVariantForm<'s, A0: ?Sized, A1: ?Sized, D: ?Sized> {
    CodecVariantTagExceptUnit(&'s A0),
    CodecVariantTagExceptQos(&'s A1),
    Default { tag: CodecVariantRefuseByEncUnknownTag, body: &'s D },
}

impl<'s, A0: ?Sized, A1: ?Sized, D: ?Sized> CodecVariantRefuseByEncVariantForm<'s, A0, A1, D> {
    /// The tag of the arm this is: the value the document gives a known
    /// arm, and the tag a default arm holds. It is the tag the encode
    /// writes, or the one a caller hands the decode for a variant whose
    /// wire form carries none.
    pub fn tag(&self) -> u8 {
        match self {
            Self::CodecVariantTagExceptUnit(_) => 0,
            Self::CodecVariantTagExceptQos(_) => 1,
            Self::Default { tag, .. } => tag.get(),
        }
    }
}

// ── Source (docs/adr/0232) ───────────────────────────────────────────
/// What a value of `CodecVariantRefuseByEnc` says beside the arm of its variant: its
/// presented fields, which the entry of an arm (`CodecVariantRefuseByEncWire::encode_{arm}`)
/// reads apart from the arm's body (docs/adr/0171).
/// The codec's writer reads each accessor once where the value lies and
/// builds no parts (docs/adr/0232). A consumer's type implements it, as
/// the codec's own value, view and parts do. A length, a count or the
/// flag a gated field is announced by is not among them; the encode
/// computes those from what is.
pub trait CodecVariantRefuseByEncEnvelopeSource {
}

/// What a value of `CodecVariantRefuseByEnc` says: its presented fields
/// ([`CodecVariantRefuseByEncEnvelopeSource`]) and the arm of its variant it holds, each
/// arm's body a source of the arm's codec.
pub trait CodecVariantRefuseByEncSource: CodecVariantRefuseByEncEnvelopeSource {
    /// The arm of the variant this value holds.
    fn body(&self) -> CodecVariantRefuseByEncVariantForm<'_, impl super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm, impl super::codec_variant_tag_except_qos::CodecVariantTagExceptQosForm, impl super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm>;

    /// Write the value into `w` by the codec's printed body, which reads
    /// each accessor where the value lies. A parent writes a value it
    /// holds through this, whatever type holds it.
    #[doc(hidden)]
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecVariantRefuseByEncWire::write_printed(self, w)
    }
}

#[doc(hidden)]
pub use self::CodecVariantRefuseByEncEnvelopeSource as CodecVariantRefuseByEncEnvelopeForm;

#[doc(hidden)]
pub use self::CodecVariantRefuseByEncSource as CodecVariantRefuseByEncForm;

impl<T: CodecVariantRefuseByEncEnvelopeForm + ?Sized> CodecVariantRefuseByEncEnvelopeForm for &T {
}

impl<T: CodecVariantRefuseByEncForm + ?Sized> CodecVariantRefuseByEncForm for &T {
    fn body(&self) -> CodecVariantRefuseByEncVariantForm<'_, impl super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm, impl super::codec_variant_tag_except_qos::CodecVariantTagExceptQosForm, impl super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm> {
        (**self).body()
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        (**self).write_form(w)
    }
}

/// The arm of `CodecVariantRefuseByEnc`'s variant that [`CodecVariantRefuseByEncParts`] holds, its body in place.
// The arms hold bodies of different sizes in place, as the value's enum
// does, which a table reads by its layout.
#[allow(dead_code, clippy::large_enum_variant)]
#[repr(C, u8)]
#[derive(Debug, Clone)]
pub enum CodecVariantRefuseByEncPartsBody {
    CodecVariantTagExceptUnit(super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitParts) = 0,
    CodecVariantTagExceptQos(super::codec_variant_tag_except_qos::CodecVariantTagExceptQosParts) = 1,
    /// The tag the grammar could not name, and the body it holds.
    Default { tag: CodecVariantRefuseByEncUnknownTag, body: super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitParts } = 2,
}

/// A value of `CodecVariantRefuseByEnc` held in the types a caller already has, which the
/// encode alone reads (docs/adr/0180, D5): each list a slice of its
/// entries' parts within its bound, each body its own parts in place and
/// each byte string a run of slices. It is one form of the value, written
/// by the codec's source trait as a consumer's own value is
/// (docs/adr/0232).
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecVariantRefuseByEncParts {
    /// The arm of the variant this value holds.
    pub body: CodecVariantRefuseByEncPartsBody,
}

/// The fields of [`CodecVariantRefuseByEncParts`] beside the arm of the variant, in the same
/// types: what the entry of an arm is handed with that arm's body
/// (docs/adr/0171).
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecVariantRefuseByEncEnvelopeParts {
}

impl CodecVariantRefuseByEncEnvelopeForm for CodecVariantRefuseByEncParts {
}

impl CodecVariantRefuseByEncForm for CodecVariantRefuseByEncParts {
    fn body(&self) -> CodecVariantRefuseByEncVariantForm<'_, impl super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm, impl super::codec_variant_tag_except_qos::CodecVariantTagExceptQosForm, impl super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm> {
        match &self.body {
            CodecVariantRefuseByEncPartsBody::CodecVariantTagExceptUnit(_b) => CodecVariantRefuseByEncVariantForm::CodecVariantTagExceptUnit(_b),
            CodecVariantRefuseByEncPartsBody::CodecVariantTagExceptQos(_b) => CodecVariantRefuseByEncVariantForm::CodecVariantTagExceptQos(_b),
            CodecVariantRefuseByEncPartsBody::Default { tag, body } => CodecVariantRefuseByEncVariantForm::Default { tag: *tag, body },
        }
    }
}

impl CodecVariantRefuseByEncEnvelopeForm for CodecVariantRefuseByEncEnvelopeParts {
}

#[allow(dead_code)]
impl CodecVariantRefuseByEncParts {
    /// Encode the parts into the caller-owned sink: the bytes the codec's
    /// `encode` writes for the value they hold, by the form the build gives
    /// the codec.
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecVariantRefuseByEncWire::encode_form(self, w)
    }
}

#[allow(dead_code)]
impl CodecVariantRefuseByEncParts {
    /// The least value of `CodecVariantRefuseByEnc`'s parts: every number zero, every
    /// element a gate decides absent, every list, byte string and text
    /// empty, each body its own least value and the arm of the variant
    /// whose body has one (docs/adr/0180, amendment of 2026-12-13). A
    /// constant, which a writer fills a place no read reads with, as a
    /// slot of a list it stages: the build decided each fact a
    /// constructor of it would check.
    pub const VACANT: Self = Self {
        body: CodecVariantRefuseByEncPartsBody::CodecVariantTagExceptUnit(<super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitParts>::VACANT),
    };
}

impl CodecVariantRefuseByEncEnvelopeForm for CodecVariantRefuseByEnc {
}

impl CodecVariantRefuseByEncForm for CodecVariantRefuseByEnc {
    fn body(&self) -> CodecVariantRefuseByEncVariantForm<'_, impl super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm, impl super::codec_variant_tag_except_qos::CodecVariantTagExceptQosForm, impl super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm> {
        match &self.body {
            CodecVariantRefuseByEncVariant::CodecVariantTagExceptUnit(_b) => CodecVariantRefuseByEncVariantForm::CodecVariantTagExceptUnit(_b),
            CodecVariantRefuseByEncVariant::CodecVariantTagExceptQos(_b) => CodecVariantRefuseByEncVariantForm::CodecVariantTagExceptQos(_b),
            CodecVariantRefuseByEncVariant::Default { tag, body } => CodecVariantRefuseByEncVariantForm::Default { tag: *tag, body },
        }
    }
}

/// The codec `CodecVariantRefuseByEnc` itself: what writes a form of its value (its value,
/// its view or its parts, [`CodecVariantRefuseByEncParts`]), holding no value and naming no
/// storage profile. A parent and every form write through it, so a
/// profile that cannot hold some field is never asked for here
/// (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecVariantRefuseByEncWire;

#[allow(dead_code)]
impl CodecVariantRefuseByEncWire {
    /// Encode the value `src` holds into the caller-owned sink: the bytes
    /// `CodecVariantRefuseByEnc::encode` writes for it. A length, a count or a gate flag is
    /// computed from what
    /// `src` holds. Every value `src` can hold has a frame, so the
    /// only error is the sink's (docs/adr/0065).
    pub fn encode_form<S: CodecVariantRefuseByEncForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed(src, w)
    }

    /// The tag of the arm `src` holds ([`CodecVariantRefuseByEncVariantForm::tag`]).
    pub fn tag_of<S: CodecVariantRefuseByEncForm + ?Sized>(src: &S) -> u8 {
        src.body().tag()
    }

    /// [`Self::encode_form`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_printed<S: CodecVariantRefuseByEncForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        match src.body() {
            CodecVariantRefuseByEncVariantForm::CodecVariantTagExceptUnit(_b) => super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm::write_form(_b, w)?,
            CodecVariantRefuseByEncVariantForm::CodecVariantTagExceptQos(_b) => super::codec_variant_tag_except_qos::CodecVariantTagExceptQosForm::write_form(_b, w)?,
            CodecVariantRefuseByEncVariantForm::Default { body: _b, .. } => super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm::write_form(_b, w)?,
        }
        Ok(())
    }

    /// The bytes [`Self::encode_form`] writes for `src`, found without
    /// writing them: the sum of the widths of its fields, each codec it
    /// holds by its own `size_of` (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    pub fn size_of<S: CodecVariantRefuseByEncForm + ?Sized>(src: &S) -> usize {
        let mut _n: usize = 0;
        _n += match src.body() {
            CodecVariantRefuseByEncVariantForm::CodecVariantTagExceptUnit(_b) => super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitWire::size_of(_b),
            CodecVariantRefuseByEncVariantForm::CodecVariantTagExceptQos(_b) => super::codec_variant_tag_except_qos::CodecVariantTagExceptQosWire::size_of(_b),
            CodecVariantRefuseByEncVariantForm::Default { body: _b, .. } => super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitWire::size_of(_b),
        };
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecVariantRefuseByEncPartsBody::CodecVariantTagExceptUnit`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_variant_tag_except_unit<S: CodecVariantRefuseByEncEnvelopeForm + ?Sized, B: super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_variant_tag_except_unit(src, body, w)
    }

    /// [`Self::encode_codec_variant_tag_except_unit`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_variant_tag_except_unit<S: CodecVariantRefuseByEncEnvelopeForm + ?Sized, B: super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {
        let _ = src;
        super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_variant_tag_except_unit`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_variant_tag_except_unit<S: CodecVariantRefuseByEncEnvelopeForm + ?Sized, B: super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm + ?Sized>(src: &S, body: &B) -> usize {
        let _ = src;
        let mut _n: usize = 0;
        _n += super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecVariantRefuseByEncPartsBody::CodecVariantTagExceptQos`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_variant_tag_except_qos<S: CodecVariantRefuseByEncEnvelopeForm + ?Sized, B: super::codec_variant_tag_except_qos::CodecVariantTagExceptQosForm + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_variant_tag_except_qos(src, body, w)
    }

    /// [`Self::encode_codec_variant_tag_except_qos`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_variant_tag_except_qos<S: CodecVariantRefuseByEncEnvelopeForm + ?Sized, B: super::codec_variant_tag_except_qos::CodecVariantTagExceptQosForm + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {
        let _ = src;
        super::codec_variant_tag_except_qos::CodecVariantTagExceptQosForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_variant_tag_except_qos`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_variant_tag_except_qos<S: CodecVariantRefuseByEncEnvelopeForm + ?Sized, B: super::codec_variant_tag_except_qos::CodecVariantTagExceptQosForm + ?Sized>(src: &S, body: &B) -> usize {
        let _ = src;
        let mut _n: usize = 0;
        _n += super::codec_variant_tag_except_qos::CodecVariantTagExceptQosWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the default arm, whose tag is `tag`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_default<S: CodecVariantRefuseByEncEnvelopeForm + ?Sized, B: super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm + ?Sized, K: SceSink>(src: &S, tag: CodecVariantRefuseByEncUnknownTag, body: &B, w: &mut K) -> Result<(), K::Error> {
        Self::write_default(src, tag, body, w)
    }

    /// [`Self::encode_default`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_default<S: CodecVariantRefuseByEncEnvelopeForm + ?Sized, B: super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm + ?Sized, K: SceSink>(src: &S, tag: CodecVariantRefuseByEncUnknownTag, body: &B, w: &mut K) -> Result<(), K::Error> {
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
    pub fn count_default<S: CodecVariantRefuseByEncEnvelopeForm + ?Sized, B: super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitForm + ?Sized>(src: &S, tag: CodecVariantRefuseByEncUnknownTag, body: &B) -> usize {
        let _ = src;
        let _ = tag;
        let mut _n: usize = 0;
        _n += super::codec_variant_tag_except_unit::CodecVariantTagExceptUnitWire::size_of(body);
        _n
    }
}

impl<S: CodecVariantRefuseByEncForm + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S> for CodecVariantRefuseByEncWire {
    type Error<E> = E;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> where CodecError: From<K::Error> {
        <S as CodecVariantRefuseByEncForm>::write_form(src, w)
    }

    #[inline]
    fn size(src: &S) -> Result<usize, Self::Error<::core::convert::Infallible>> {
        Ok(Self::size_of(src))
    }
}

#[allow(dead_code)]
impl CodecVariantRefuseByEncWire {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: CodecVariantRefuseByEncForm + ?Sized>(src: &S) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: CodecVariantRefuseByEncForm + ?Sized>(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        <S as CodecVariantRefuseByEncForm>::write_form(src, &mut sink)?;
        Ok(sink.position())
    }
}
