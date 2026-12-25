#![doc = "SCE-MAP: codec_variant_peek_basic:29 :: _forge_body"]
// SCE-MAP: codec_variant_peek_basic:29 :: _forge_body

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

use super::codec_peek_arm_a::CodecPeekArmA;
use super::codec_peek_arm_b::CodecPeekArmB;

use super::codec_peek_arm_a::CodecPeekArmAView;
use super::codec_peek_arm_b::CodecPeekArmBView;

// RFC §synth-5-B variant primitive: discriminated-union body for the
// codec's tag-field suffix. Each arm wraps an imported codec's decoded
// value; the optional Default arm preserves the runtime tag value
// alongside its catch-all body.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq)]
pub enum CodecVariantPeekBasicVariant {
    CodecPeekArmA(CodecPeekArmA),
    CodecPeekArmB(CodecPeekArmB),
}

impl Default for CodecVariantPeekBasicVariant {
    fn default() -> Self {
        // RFC variant-default-uniformity: pick the declared default
        // arm (`<sce:arm default="true"/>`) so a freshly-constructed
        // envelope round-trips byte-exactly through `encode() ->
        // decode()` — pairs with the inner codec's `<sce:flag value=>`
        // -baked `Default::default()` to close the dispatch loop.
        Self::CodecPeekArmA(CodecPeekArmA::default())
    }
}

// pub API: codecs are intended for cross-crate consumption (SCE_FORGE.md
// §6 codec). The kind-agnostic conformance harness only references a
// subset of fixtures, so unused-but-pub fields/methods would otherwise
// trigger dead_code on every codec build.
#[allow(dead_code)]
#[repr(C)]
#[derive(Default, Debug, Clone, PartialEq)]
pub struct CodecVariantPeekBasic {
    pub body: CodecVariantPeekBasicVariant,
}

// `CodecVariantPeekBasic` is not a table of its value's layout (docs/adr/0180, D1):
// its variant's tag is a byte its arm's body reads again, which no table states, so every build reads and writes it by its printed body.

#[allow(dead_code)]
impl CodecVariantPeekBasic {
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
        // RFC §synth-5-B peek-byte / streaming-prefix:
        // streaming prefix decode (variable-length fields supported via
        // per-field present_if/tlv-chain/embed/repeat helpers). Peek-byte
        // mode additionally peeks the cursor's next byte for the variant
        // tag without advancing — the arm body decoder reads the peeked
        // byte as its own header byte (Zenoh response/request body MID
        // dispatch shape per network.c:347-364 + 220-235).
        let _peek = cursor.peek_u8();
        // Dispatch on the tag field; each arm reads its body codec from the
        // reader where `_out.body` holds it, so no arm body is returned up
        // through the variant wrapper (docs/adr/0049). An arm is installed,
        // holding its body's default, only where `_out.body` holds another
        // arm: a destination that holds the arm already, as one a caller
        // reads frame after frame into does, is read into as it is, every
        // field of the body written by its read (docs/adr/0128). The default
        // arm (when declared) carries the runtime tag value so encode can
        // round-trip it back onto the wire.
        match _peek & 0x01 {
            0u8 => {
                if !matches!(_out.body, CodecVariantPeekBasicVariant::CodecPeekArmA(_)) {
                    _out.body = CodecVariantPeekBasicVariant::CodecPeekArmA(CodecPeekArmA::default());
                }
                if let CodecVariantPeekBasicVariant::CodecPeekArmA(_b) = &mut _out.body {
                    CodecPeekArmA::read_into(cursor, _b);
                }
            }
            1u8 => {
                if !matches!(_out.body, CodecVariantPeekBasicVariant::CodecPeekArmB(_)) {
                    _out.body = CodecVariantPeekBasicVariant::CodecPeekArmB(CodecPeekArmB::default());
                }
                if let CodecVariantPeekBasicVariant::CodecPeekArmB(_b) = &mut _out.body {
                    CodecPeekArmB::read_into(cursor, _b);
                }
            }
            // Build-time `codec/variant-arm-unreachable` proves the
            // arm set covers the tag domain without a default, so no tag
            // read from its bits reaches here; a tag outside the arms is a
            // value the tag's set does not hold, recorded as that refusal.
            _ => cursor.fail(CodecError::UndeclaredEnumValue),
        }

    }

    /// [`Self::read_into`] of a value of its own: a list's entry, which the
    /// list then holds.
    pub fn read(cursor: &mut SceReader<'_>) -> Self {
        let mut _out = Self::default();
        Self::read_into(cursor, &mut _out);
        _out
    }

    /// The largest frame of this codec: no value encodes to more bytes.
    /// What `encode_to_vec` reserves, and the size of a caller-owned
    /// `SliceSink` that holds every frame.
    pub const MAX_ENCODED_BYTES: usize = 3;

    /// Encode `self` into the caller-owned sink. Every value has a frame
    /// (docs/adr/0065), so the only error is the sink's own:
    /// `CodecError::BufferOverflow` from a bounded sink when the destination
    /// has insufficient remaining capacity, and none from a sink that cannot
    /// refuse (`VecSink`, `CountSink`).
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecVariantPeekBasicWire::encode_form(self, w)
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

/// The arm of `CodecVariantPeekBasic`'s variant a value holds, each arm's body as the
/// source it says. The tag is not among them: `CodecVariantPeekBasic` derives it from
/// the arm, as it derives a length, and a default arm presents the tag
/// it could not name.
// A default arm's tag is read by the codec that embeds this one and
// derives its own carrier bits from the arm, which not every build uses.
#[allow(dead_code)]
pub enum CodecVariantPeekBasicVariantForm<'s, A0: ?Sized, A1: ?Sized> {
    CodecPeekArmA(&'s A0),
    CodecPeekArmB(&'s A1),
}

impl<'s, A0: ?Sized, A1: ?Sized> CodecVariantPeekBasicVariantForm<'s, A0, A1> {
    /// The tag of the arm this is: the value the document gives a known
    /// arm, and the tag a default arm holds. It is the tag the encode
    /// writes, or the one a caller hands the decode for a variant whose
    /// wire form carries none.
    pub fn tag(&self) -> u8 {
        match self {
            Self::CodecPeekArmA(_) => 0,
            Self::CodecPeekArmB(_) => 1,
        }
    }
}

// ── Source (docs/adr/0232) ───────────────────────────────────────────
/// What a value of `CodecVariantPeekBasic` says beside the arm of its variant: its
/// presented fields, which the entry of an arm (`CodecVariantPeekBasicWire::encode_{arm}`)
/// reads apart from the arm's body (docs/adr/0171).
/// The codec's writer reads each accessor once where the value lies and
/// builds no parts (docs/adr/0232). A consumer's type implements it, as
/// the codec's own value, view and parts do. A length, a count or the
/// flag a gated field is announced by is not among them; the encode
/// computes those from what is.
pub trait CodecVariantPeekBasicEnvelopeSource {
}

/// What a value of `CodecVariantPeekBasic` says: its presented fields
/// ([`CodecVariantPeekBasicEnvelopeSource`]) and the arm of its variant it holds, each
/// arm's body a source of the arm's codec.
pub trait CodecVariantPeekBasicSource: CodecVariantPeekBasicEnvelopeSource {
    /// The arm of the variant this value holds.
    fn body(&self) -> CodecVariantPeekBasicVariantForm<'_, impl super::codec_peek_arm_a::CodecPeekArmAForm, impl super::codec_peek_arm_b::CodecPeekArmBForm>;

    /// Write the value into `w` by the codec's printed body, which reads
    /// each accessor where the value lies. A parent writes a value it
    /// holds through this, whatever type holds it.
    #[doc(hidden)]
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecVariantPeekBasicWire::write_printed(self, w)
    }
}

#[doc(hidden)]
pub use self::CodecVariantPeekBasicEnvelopeSource as CodecVariantPeekBasicEnvelopeForm;

#[doc(hidden)]
pub use self::CodecVariantPeekBasicSource as CodecVariantPeekBasicForm;

impl<T: CodecVariantPeekBasicEnvelopeForm + ?Sized> CodecVariantPeekBasicEnvelopeForm for &T {
}

impl<T: CodecVariantPeekBasicForm + ?Sized> CodecVariantPeekBasicForm for &T {
    fn body(&self) -> CodecVariantPeekBasicVariantForm<'_, impl super::codec_peek_arm_a::CodecPeekArmAForm, impl super::codec_peek_arm_b::CodecPeekArmBForm> {
        (**self).body()
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        (**self).write_form(w)
    }
}

/// The arm of `CodecVariantPeekBasic`'s variant that [`CodecVariantPeekBasicParts`] holds, its body in place.
// The arms hold bodies of different sizes in place, as the value's enum
// does, which a table reads by its layout.
#[allow(dead_code, clippy::large_enum_variant)]
#[repr(C, u8)]
#[derive(Debug, Clone)]
pub enum CodecVariantPeekBasicPartsBody {
    CodecPeekArmA(super::codec_peek_arm_a::CodecPeekArmAParts) = 0,
    CodecPeekArmB(super::codec_peek_arm_b::CodecPeekArmBParts) = 1,
}

/// A value of `CodecVariantPeekBasic` held in the types a caller already has, which the
/// encode alone reads (docs/adr/0180, D5): each list a slice of its
/// entries' parts within its bound, each body its own parts in place and
/// each byte string a run of slices. It is one form of the value, written
/// by the codec's source trait as a consumer's own value is
/// (docs/adr/0232).
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecVariantPeekBasicParts {
    /// The arm of the variant this value holds.
    pub body: CodecVariantPeekBasicPartsBody,
}

/// The fields of [`CodecVariantPeekBasicParts`] beside the arm of the variant, in the same
/// types: what the entry of an arm is handed with that arm's body
/// (docs/adr/0171).
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecVariantPeekBasicEnvelopeParts {
}

impl CodecVariantPeekBasicEnvelopeForm for CodecVariantPeekBasicParts {
}

impl CodecVariantPeekBasicForm for CodecVariantPeekBasicParts {
    fn body(&self) -> CodecVariantPeekBasicVariantForm<'_, impl super::codec_peek_arm_a::CodecPeekArmAForm, impl super::codec_peek_arm_b::CodecPeekArmBForm> {
        match &self.body {
            CodecVariantPeekBasicPartsBody::CodecPeekArmA(_b) => CodecVariantPeekBasicVariantForm::CodecPeekArmA(_b),
            CodecVariantPeekBasicPartsBody::CodecPeekArmB(_b) => CodecVariantPeekBasicVariantForm::CodecPeekArmB(_b),
        }
    }
}

impl CodecVariantPeekBasicEnvelopeForm for CodecVariantPeekBasicEnvelopeParts {
}

#[allow(dead_code)]
impl CodecVariantPeekBasicParts {
    /// Encode the parts into the caller-owned sink: the bytes the codec's
    /// `encode` writes for the value they hold, by the form the build gives
    /// the codec.
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecVariantPeekBasicWire::encode_form(self, w)
    }
}

#[allow(dead_code)]
impl CodecVariantPeekBasicParts {
    /// The least value of `CodecVariantPeekBasic`'s parts: every number zero, every
    /// element a gate decides absent, every list, byte string and text
    /// empty, each body its own least value and the arm of the variant
    /// whose body has one (docs/adr/0180, amendment of 2026-12-13). A
    /// constant, which a writer fills a place no read reads with, as a
    /// slot of a list it stages: the build decided each fact a
    /// constructor of it would check.
    pub const VACANT: Self = Self {
        body: CodecVariantPeekBasicPartsBody::CodecPeekArmA(<super::codec_peek_arm_a::CodecPeekArmAParts>::VACANT),
    };
}

impl CodecVariantPeekBasicEnvelopeForm for CodecVariantPeekBasic {
}

impl CodecVariantPeekBasicForm for CodecVariantPeekBasic {
    fn body(&self) -> CodecVariantPeekBasicVariantForm<'_, impl super::codec_peek_arm_a::CodecPeekArmAForm, impl super::codec_peek_arm_b::CodecPeekArmBForm> {
        match &self.body {
            CodecVariantPeekBasicVariant::CodecPeekArmA(_b) => CodecVariantPeekBasicVariantForm::CodecPeekArmA(_b),
            CodecVariantPeekBasicVariant::CodecPeekArmB(_b) => CodecVariantPeekBasicVariantForm::CodecPeekArmB(_b),
        }
    }
}

impl CodecVariantPeekBasicEnvelopeForm for CodecVariantPeekBasicView {
}

impl CodecVariantPeekBasicForm for CodecVariantPeekBasicView {
    fn body(&self) -> CodecVariantPeekBasicVariantForm<'_, impl super::codec_peek_arm_a::CodecPeekArmAForm, impl super::codec_peek_arm_b::CodecPeekArmBForm> {
        match &self.body {
            CodecVariantPeekBasicViewVariant::CodecPeekArmA(_b) => CodecVariantPeekBasicVariantForm::CodecPeekArmA(_b),
            CodecVariantPeekBasicViewVariant::CodecPeekArmB(_b) => CodecVariantPeekBasicVariantForm::CodecPeekArmB(_b),
        }
    }
}

/// The codec `CodecVariantPeekBasic` itself: what writes a form of its value (its value,
/// its view or its parts, [`CodecVariantPeekBasicParts`]), holding no value and naming no
/// storage profile. A parent and every form write through it, so a
/// profile that cannot hold some field is never asked for here
/// (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecVariantPeekBasicWire;

#[allow(dead_code)]
impl CodecVariantPeekBasicWire {
    /// Encode the value `src` holds into the caller-owned sink: the bytes
    /// `CodecVariantPeekBasic::encode` writes for it. A length, a count or a gate flag is
    /// computed from what
    /// `src` holds. Every value `src` can hold has a frame, so the
    /// only error is the sink's (docs/adr/0065).
    pub fn encode_form<S: CodecVariantPeekBasicForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed(src, w)
    }

    /// The tag of the arm `src` holds ([`CodecVariantPeekBasicVariantForm::tag`]).
    pub fn tag_of<S: CodecVariantPeekBasicForm + ?Sized>(src: &S) -> u8 {
        src.body().tag()
    }

    /// [`Self::encode_form`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_printed<S: CodecVariantPeekBasicForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        match src.body() {
            CodecVariantPeekBasicVariantForm::CodecPeekArmA(_b) => super::codec_peek_arm_a::CodecPeekArmAForm::write_form(_b, w)?,
            CodecVariantPeekBasicVariantForm::CodecPeekArmB(_b) => super::codec_peek_arm_b::CodecPeekArmBForm::write_form(_b, w)?,
        }
        Ok(())
    }

    /// The bytes [`Self::encode_form`] writes for `src`, found without
    /// writing them: the sum of the widths of its fields, each codec it
    /// holds by its own `size_of` (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    pub fn size_of<S: CodecVariantPeekBasicForm + ?Sized>(src: &S) -> usize {
        let mut _n: usize = 0;
        _n += match src.body() {
            CodecVariantPeekBasicVariantForm::CodecPeekArmA(_b) => super::codec_peek_arm_a::CodecPeekArmAWire::size_of(_b),
            CodecVariantPeekBasicVariantForm::CodecPeekArmB(_b) => super::codec_peek_arm_b::CodecPeekArmBWire::size_of(_b),
        };
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecVariantPeekBasicPartsBody::CodecPeekArmA`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_peek_arm_a<S: CodecVariantPeekBasicEnvelopeForm + ?Sized, B: super::codec_peek_arm_a::CodecPeekArmAForm + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_peek_arm_a(src, body, w)
    }

    /// [`Self::encode_codec_peek_arm_a`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_peek_arm_a<S: CodecVariantPeekBasicEnvelopeForm + ?Sized, B: super::codec_peek_arm_a::CodecPeekArmAForm + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {
        let _ = src;
        super::codec_peek_arm_a::CodecPeekArmAForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_peek_arm_a`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_peek_arm_a<S: CodecVariantPeekBasicEnvelopeForm + ?Sized, B: super::codec_peek_arm_a::CodecPeekArmAForm + ?Sized>(src: &S, body: &B) -> usize {
        let _ = src;
        let mut _n: usize = 0;
        _n += super::codec_peek_arm_a::CodecPeekArmAWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecVariantPeekBasicPartsBody::CodecPeekArmB`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_peek_arm_b<S: CodecVariantPeekBasicEnvelopeForm + ?Sized, B: super::codec_peek_arm_b::CodecPeekArmBForm + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_peek_arm_b(src, body, w)
    }

    /// [`Self::encode_codec_peek_arm_b`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_peek_arm_b<S: CodecVariantPeekBasicEnvelopeForm + ?Sized, B: super::codec_peek_arm_b::CodecPeekArmBForm + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {
        let _ = src;
        super::codec_peek_arm_b::CodecPeekArmBForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_peek_arm_b`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_peek_arm_b<S: CodecVariantPeekBasicEnvelopeForm + ?Sized, B: super::codec_peek_arm_b::CodecPeekArmBForm + ?Sized>(src: &S, body: &B) -> usize {
        let _ = src;
        let mut _n: usize = 0;
        _n += super::codec_peek_arm_b::CodecPeekArmBWire::size_of(body);
        _n
    }
}

impl<S: CodecVariantPeekBasicForm + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S> for CodecVariantPeekBasicWire {
    type Error<E> = E;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> where CodecError: From<K::Error> {
        <S as CodecVariantPeekBasicForm>::write_form(src, w)
    }

    #[inline]
    fn size(src: &S) -> Result<usize, Self::Error<::core::convert::Infallible>> {
        Ok(Self::size_of(src))
    }
}

#[allow(dead_code)]
impl CodecVariantPeekBasicWire {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: CodecVariantPeekBasicForm + ?Sized>(src: &S) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: CodecVariantPeekBasicForm + ?Sized>(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        <S as CodecVariantPeekBasicForm>::write_form(src, &mut sink)?;
        Ok(sink.position())
    }
}


// ── View (ADR 0049) ──────────────────────────────────────────────────
/// What a read of `CodecVariantPeekBasicView` asks of the hook it shows each chain entry to
/// (docs/adr/0171): a `ChainHook` of the entry of every chain the read reaches, this
/// codec's and those of every codec it reads. Every type that is all of them is one,
/// `()` among them. The view's table shows each entry it reads to the `ChainHook` of
/// the entry's type, which the trait answers (docs/adr/0180, D4).
#[allow(dead_code)]
pub trait CodecVariantPeekBasicHook<'f>: super::codec_peek_arm_a::CodecPeekArmAHook<'f> + super::codec_peek_arm_b::CodecPeekArmBHook<'f> {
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
        if let Some(shown) = <Self as super::codec_peek_arm_a::CodecPeekArmAHook<'f>>::show_table_entry(self, site, bytes, entry) {
            return Some(shown);
        }
        if let Some(shown) = <Self as super::codec_peek_arm_b::CodecPeekArmBHook<'f>>::show_table_entry(self, site, bytes, entry) {
            return Some(shown);
        }
        None
    }

    /// Read the body of the entry of the chain `entry_of.0` whose identifier
    /// carrier is `entry_of.1`, which the view's table admitted by `admit` with
    /// the rank `rank` and which occupies `entry`, by the bodies of its set, and
    /// show its view to the hook where it looks at it (docs/adr/0225, D7,
    /// amendments of 2026-12-20 and fifth amendment); a body refused is
    /// recorded in `reader`. `false` where the read reaches no body of the chain.
    #[doc(hidden)]
    fn read_table_body(
        &mut self,
        reader: &mut ::sce_forge_runtime::codec::SceReader<'f>,
        admit: &::sce_forge_runtime::codec::ChainAdmit,
        entry_of: (&'static ::sce_forge_runtime::codec::ChainSite, u64),
        rank: Option<u32>,
        entry: &'f [u8],
    ) -> bool {
        <Self as super::codec_peek_arm_a::CodecPeekArmAHook<'f>>::read_table_body(self, reader, admit, entry_of, rank, entry)
            || <Self as super::codec_peek_arm_b::CodecPeekArmBHook<'f>>::read_table_body(self, reader, admit, entry_of, rank, entry)
    }
}

impl<'f, H: ?Sized> CodecVariantPeekBasicHook<'f> for H where H: super::codec_peek_arm_a::CodecPeekArmAHook<'f> + super::codec_peek_arm_b::CodecPeekArmBHook<'f> {}

/// A `CodecVariantPeekBasicHook` as the hook the table of `CodecVariantPeekBasicView` shows each chain entry to
/// (docs/adr/0180, D4): each entry is shown to the `ChainHook` of its type, as the
/// printed read shows it.
#[allow(dead_code)]
pub struct CodecVariantPeekBasicTableHook<'h, H: ?Sized>(pub &'h mut H);

impl<'f, H: ?Sized + CodecVariantPeekBasicHook<'f>> ::sce_forge_runtime::table::TableHook<'f> for CodecVariantPeekBasicTableHook<'_, H> {
    fn entry(
        &mut self,
        site: ::sce_forge_runtime::codec::ChainSite,
        bytes: &'f [u8],
        entry: ::sce_forge_runtime::table::ShownEntry<'_, 'f>,
    ) -> Result<(), ::sce_forge_runtime::codec::EntryRefused> {
        <H as CodecVariantPeekBasicHook<'f>>::show_table_entry(self.0, site, bytes, entry).unwrap_or(Ok(()))
    }

    fn read_body(
        &mut self,
        reader: &mut ::sce_forge_runtime::codec::SceReader<'f>,
        admit: &::sce_forge_runtime::codec::ChainAdmit,
        entry_of: (&'static ::sce_forge_runtime::codec::ChainSite, u64),
        rank: Option<u32>,
        entry: &'f [u8],
    ) {
        <H as CodecVariantPeekBasicHook<'f>>::read_table_body(self.0, reader, admit, entry_of, rank, entry);
    }
}

/// How a list of `CodecVariantPeekBasic` reads its entries when it carries nothing from one
/// entry to the next: one walk for every such list of every codec.
#[allow(dead_code)]
pub struct CodecVariantPeekBasicWalk;

impl ::sce_forge_runtime::codec::ListWalk<0> for CodecVariantPeekBasicWalk {
    type Entry<'b> = CodecVariantPeekBasicView;

    #[inline(always)]
    fn read<'b>(_r: &mut SceReader<'b>, _a: &[u8; 0]) -> Self::Entry<'b> {
        CodecVariantPeekBasicView::read_with(_r, &mut ())
    }

    fn advance(_e: &Self::Entry<'_>, _s: &mut [u8; 0]) {  }
}

impl<'f, H: CodecVariantPeekBasicHook<'f>> ::sce_forge_runtime::codec::ListWalkWith<'f, H, 0> for CodecVariantPeekBasicWalk {
    #[inline(always)]
    fn read_into_with(_r: &mut SceReader<'f>, _out: &mut Self::Entry<'f>, _a: &[u8; 0], _h: &mut H) {
        CodecVariantPeekBasicView::read_into_with(_r, _out, _h);
    }
}

/// The number each carrier of `CodecVariantPeekBasic` holds, by its place among its
/// fields: what the scan of a chain of it reads its rule's ranges off
/// (docs/adr/0173).
impl ::sce_forge_runtime::codec::EntryCarriers for CodecVariantPeekBasicView {
    #[inline]
    fn carrier(&self, _field: u8) -> u64 {
        0
    }
}
// `CodecVariantPeekBasicView` is what a decode of `CodecVariantPeekBasic` learned, not a
// copy of what the wire repeated: a scalar, a string or a bytes field is held
// as `CodecVariantPeekBasic` holds it, an embedded body or a variant arm as its
// own view, and a bounded list as the frame it was read from, how many entries
// it holds and what a walk needs to read them again (`ListView`). Its size
// depends on the number of fields and not on any `sce:max-count`, so moving
// one copies a few words however long its lists may be. `decode` refuses the
// frames `CodecVariantPeekBasic::decode` refuses, with the same error: the entries
// are decoded once to check them, and a walk afterwards cannot fail.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq)]
pub enum CodecVariantPeekBasicViewVariant {
    CodecPeekArmA(CodecPeekArmAView),
    CodecPeekArmB(CodecPeekArmBView),
}

impl Default for CodecVariantPeekBasicViewVariant {
    fn default() -> Self {
        Self::CodecPeekArmA(CodecPeekArmAView::default())
    }
}

#[allow(dead_code)]
#[repr(C)]
#[derive(Default, Debug, Clone, PartialEq)]
pub struct CodecVariantPeekBasicView {
    pub body: CodecVariantPeekBasicViewVariant,
}
#[allow(dead_code)]
impl CodecVariantPeekBasicView {
    /// A view with every field at its own type's [`Default`]: the destination
    /// [`Self::decode_into`] fills.
    pub fn new() -> Self {
        Self::default()
    }

    /// Decode the next frame from `cursor`: the bytes, the bounds and the
    /// errors of [`CodecVariantPeekBasic::decode`], held as a view. On success the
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

    /// Read the frame through `cursor`, the frame's reader, as a view: the
    /// view's default read into by [`Self::read_into`], the one body of a view
    /// that holds a body, an arm of its variant or an embedded body, read where
    /// it stands (docs/adr/0227, amendment of 2026-12-13). Every read is total,
    /// each refusal is recorded in the reader and the first of them is the
    /// frame's verdict.
    pub fn read(cursor: &mut SceReader<'_>) -> Self {
        let mut _out = Self::default();
        Self::read_into(cursor, &mut _out);
        _out
    }

    /// [`Self::read`], under the name every view reads with a chain hook
    /// (docs/adr/0130): no read of this view reaches a chain, so `_hook` is
    /// shown nothing and the read is one body whatever the hook
    /// (docs/adr/0195).
    #[inline(always)]
    pub fn read_with<'f, H: CodecVariantPeekBasicHook<'f>>(cursor: &mut SceReader<'f>, _hook: &mut H) -> Self {
        Self::read(cursor)
    }

    /// [`Self::read`] into `_out`, the place the caller names
    /// (docs/adr/0227): each field is written there once and each body the
    /// view holds, an arm of its variant or an embedded body, is read where it
    /// stands in `_out`. A body whose view is read by its value read is
    /// stored there by that read, an arm made of it once whatever `_out` held
    /// and a gated body made present holding it, with no default of it made
    /// first (docs/adr/0227, amendment of 2026-12-18). Any other is read in
    /// place where `_out` holds that arm or a present body already, as a
    /// destination read into frame after frame does, and is otherwise first
    /// made holding its body's default. So each body is read by one call, and
    /// this is the one body of the view (docs/adr/0227, amendment of
    /// 2026-12-13).
    /// On a refusal `_out` holds what the reads made of the frame and is not
    /// to be read.
    ///
    /// No read of this view reaches a chain, so no hook is shown an entry: the
    /// body is read here, one function whatever hook
    /// [`Self::read_into_with`] is handed (docs/adr/0195).
    pub fn read_into(cursor: &mut SceReader<'_>, _out: &mut Self) {
        let _hook = &mut ();
        // RFC §synth-5-B peek-byte / streaming-prefix:
        // streaming prefix decode (variable-length fields supported via
        // per-field present_if/tlv-chain/embed/repeat helpers). Peek-byte
        // mode additionally peeks the cursor's next byte for the variant
        // tag without advancing — the arm body decoder reads the peeked
        // byte as its own header byte (Zenoh response/request body MID
        // dispatch shape per network.c:347-364 + 220-235).
        let _peek = cursor.peek_u8();
        // Dispatch on the tag field; each arm makes `_out.body` hold its body's
        // view by one call (docs/adr/0227). A body whose view is read by its
        // value read, which its read into place stores whole, is read so and
        // made the arm once where `_out.body` stands, whatever arm it held: no
        // default of the body is made first (docs/adr/0227, amendment of
        // 2026-12-18). A body whose view is read where it stands is read in
        // place where `_out.body` holds its arm, as a destination read into
        // frame after frame does; where it holds another, the arm is first made
        // holding the body's default, the one payload safe Rust makes an enum
        // hold before a body is read into it, so no value read of the body is
        // reached from here (docs/adr/0227, amendment of 2026-12-13). The
        // default arm (when declared) carries the runtime tag value so encode
        // can round-trip it back onto the wire.
        match _peek & 0x01 {
            0u8 => _out.body = CodecVariantPeekBasicViewVariant::CodecPeekArmA(CodecPeekArmAView::read_with(cursor, _hook)),
            1u8 => _out.body = CodecVariantPeekBasicViewVariant::CodecPeekArmB(CodecPeekArmBView::read_with(cursor, _hook)),
            // Build-time `codec/variant-arm-unreachable` proves the
            // arm set covers the tag domain without a default, so no tag
            // read from its bits reaches here; a tag outside the arms is a
            // value the tag's set does not hold, recorded as that refusal,
            // and `_out` is not to be read.
            _ => cursor.fail(CodecError::UndeclaredEnumValue),
        }

    }

    /// [`Self::read_into`], under the name every view reads into its place
    /// with a chain hook: no read of this view reaches a chain, so `_hook` is
    /// shown nothing and the read is one body whatever the hook
    /// (docs/adr/0195, docs/adr/0227).
    #[inline(always)]
    pub fn read_into_with<'f, H: CodecVariantPeekBasicHook<'f>>(cursor: &mut SceReader<'f>, _out: &mut Self, _hook: &mut H) {
        Self::read_into(cursor, _out);
    }

    /// [`Self::decode_into`] with each chain entry shown to `hook`
    /// ([`Self::read_into_with`]), read where `_out` stands
    /// (docs/adr/0227); the frame's verdict is the first refusal, the hook's
    /// among them.
    pub fn decode_with<'f, H: CodecVariantPeekBasicHook<'f>>(cursor: &mut SceCursor<'f>, _out: &mut Self, hook: &mut H) -> Result<(), CodecError> {
        cursor.read_frame(|cursor| Self::read_into_with(cursor, _out, hook))
    }

    /// Fill `_out`, the builder form [`CodecVariantPeekBasic`] a sender fills and
    /// encodes, with what this view says: every field, each embedded body, the
    /// variant arm, and each list entry as the walk yields it, built in the
    /// destination where it will live. Fails only where the destination cannot
    /// hold it, which a destination of the same declared bounds does.
    // The name every view's method has (ADR 0049), which borrows because a
    // view is read, not consumed. Clippy leaves an exported method's name
    // alone; a crate that includes this module privately is asked to rename
    // it, and the one name is what lets a codec reach every view it holds.
    #[allow(clippy::wrong_self_convention)]
    pub fn into_builder(&self, _out: &mut CodecVariantPeekBasic) -> Result<(), CodecError> {
        match &self.body {
            CodecVariantPeekBasicViewVariant::CodecPeekArmA(_b) => {
                _out.body = CodecVariantPeekBasicVariant::CodecPeekArmA(Default::default());
                if let CodecVariantPeekBasicVariant::CodecPeekArmA(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecVariantPeekBasicViewVariant::CodecPeekArmB(_b) => {
                _out.body = CodecVariantPeekBasicVariant::CodecPeekArmB(Default::default());
                if let CodecVariantPeekBasicVariant::CodecPeekArmB(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
        }
        Ok(())
    }

    /// Worst-case encoded byte count for this codec, as
    /// [`CodecVariantPeekBasic::MAX_ENCODED_BYTES`].
    pub const MAX_ENCODED_BYTES: usize = 3;

    /// Encode what this view says into the caller-owned sink: the bytes
    /// [`CodecVariantPeekBasic::encode`] writes for the value [`Self::into_builder`]
    /// fills, written straight from the view, walking each list, without the
    /// builder. It writes the canonical wire, not the frame the view was decoded
    /// from, so a frame `decode` accepted in a form that is not canonical is
    /// not passed on as it came.
    pub fn encode<S: SceSink>(&self, w: &mut S) -> Result<(), S::Error> {
        CodecVariantPeekBasicWire::encode_form(self, w)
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
}

// ── Records (ADR 0130) ───────────────────────────────────────────────
// The frames of `CodecVariantPeekBasic` laid one after the other, read one record
// at a time: `next` peeks the tag of a record and hands out a handle of the arm
// it names, and the arm's view is read only when the handle is, so the stack
// under the call that reads it holds that arm's view and no other. A record
// handed out and not read is skipped as the arm it was handed out as, never as
// the view of every arm.

/// How a record of the arm `CodecPeekArmA` is read: as
/// [`CodecPeekArmAView`], from where the record starts.
#[allow(dead_code)]
pub struct CodecVariantPeekBasicCodecPeekArmARecord;

impl ::sce_forge_runtime::codec::RecordRead for CodecVariantPeekBasicCodecPeekArmARecord {
    type View<'f> = CodecPeekArmAView;

    #[inline]
    fn read<'f>(reader: &mut SceReader<'f>) -> Self::View<'f> {
        CodecPeekArmAView::read_with(reader, &mut ())
    }
}

impl<'f, H: super::codec_peek_arm_a::CodecPeekArmAHook<'f>> ::sce_forge_runtime::codec::RecordReadWith<'f, H> for CodecVariantPeekBasicCodecPeekArmARecord {
    #[inline]
    fn read_with(reader: &mut SceReader<'f>, hook: &mut H) -> Self::View<'f> {
        CodecPeekArmAView::read_with(reader, hook)
    }
}

/// How a record of the arm `CodecPeekArmB` is read: as
/// [`CodecPeekArmBView`], from where the record starts.
#[allow(dead_code)]
pub struct CodecVariantPeekBasicCodecPeekArmBRecord;

impl ::sce_forge_runtime::codec::RecordRead for CodecVariantPeekBasicCodecPeekArmBRecord {
    type View<'f> = CodecPeekArmBView;

    #[inline]
    fn read<'f>(reader: &mut SceReader<'f>) -> Self::View<'f> {
        CodecPeekArmBView::read_with(reader, &mut ())
    }
}

impl<'f, H: super::codec_peek_arm_b::CodecPeekArmBHook<'f>> ::sce_forge_runtime::codec::RecordReadWith<'f, H> for CodecVariantPeekBasicCodecPeekArmBRecord {
    #[inline]
    fn read_with(reader: &mut SceReader<'f>, hook: &mut H) -> Self::View<'f> {
        CodecPeekArmBView::read_with(reader, hook)
    }
}

/// One record of a [`CodecVariantPeekBasicRecords`], of the arm its tag names, not
/// yet read: a borrow of the reader and nothing else. `read()` reads the arm's
/// view and `read_with(hook)` shows `hook` each chain entry as it is read; a
/// record not read is skipped by the next `next`, as its own arm.
// Each arm is named by the codec the document names for it, the name the
// view's variant gives the same arm, so a consumer matches both by one name.
// With no default arm here, those names can share a prefix the generator did
// not choose and may not strip.
#[allow(dead_code, clippy::enum_variant_names)]
pub enum CodecVariantPeekBasicRecord<'r, 'f> {
    CodecPeekArmA(::sce_forge_runtime::codec::Record<'r, 'f, CodecVariantPeekBasicCodecPeekArmARecord>),
    CodecPeekArmB(::sce_forge_runtime::codec::Record<'r, 'f, CodecVariantPeekBasicCodecPeekArmBRecord>),
}

// A record is a handle and its arm, whatever the arms' views hold, so handing
// one out costs the consumer two words of stack on every target.
const _: () = assert!(core::mem::size_of::<CodecVariantPeekBasicRecord<'static, 'static>>() <= 64);

/// The frames of `CodecVariantPeekBasic` laid one after the other in `&'f [u8]`,
/// read one record at a time through one reader (docs/adr/0130). The sequence
/// ends at the end of the bytes, at a tag no arm names (the start of something
/// else, which a single frame's default arm would take), and at the first
/// refusal, which is its verdict.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct CodecVariantPeekBasicRecords<'f>(::sce_forge_runtime::codec::Records<'f>);

#[allow(dead_code)]
impl<'f> CodecVariantPeekBasicRecords<'f> {
    /// The records of `bytes`, none read.
    pub const fn new(bytes: &'f [u8]) -> Self {
        Self(::sce_forge_runtime::codec::Records::new(bytes))
    }

    /// The bytes of the records read whole: where a refused record, or the
    /// first byte no arm's tag names, begins.
    pub const fn consumed(&self) -> usize {
        self.0.consumed()
    }

    /// The sequence's verdict: the first refusal of any record read, or `Ok`.
    pub fn verdict(&self) -> Result<(), CodecError> {
        self.0.verdict()
    }

    /// The ordinal of the `<sce:refuse>` that refused a tag of a record read,
    /// or of the body of an entry of its chains (docs/adr/0100 §2.2); `None`
    /// where no rule refused one.
    pub const fn refused_rule(&self) -> Option<u8> {
        self.0.refused_rule()
    }

    /// The next record, of the arm its tag names; `None` at the end of the
    /// bytes, at a tag no arm names and once a record was refused.
    // A record borrows the sequence it was read from, which `Iterator::next`
    // cannot say: the consumer reads one record and then asks for the next.
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Option<CodecVariantPeekBasicRecord<'_, 'f>> {
        let _peek = self.0.head()?;
        match _peek & 0x01 {
            0u8 => Some(CodecVariantPeekBasicRecord::CodecPeekArmA(self.0.record())),
            1u8 => Some(CodecVariantPeekBasicRecord::CodecPeekArmB(self.0.record())),
            _ => None,
        }
    }
}

// ── Dispatch (ADR 0202) ──────────────────────────────────────────────
// A frame of `CodecVariantPeekBasic` read as the arm its tag names: that arm's view
// is read from where the frame starts and handed to the arm's method, so the
// stack under the read holds that arm's view and no other.

/// What a read of a frame of `CodecVariantPeekBasic` hands the arm its tag names to
/// (docs/adr/0202): one method per arm, handed the arm's view, read whole, and
/// the hook each chain entry of it was shown to, which
/// [`CodecVariantPeekBasicView::dispatch_by`] shows as a `JudgedBy` of the admission
/// it reads by. What the method answers is what
/// [`CodecVariantPeekBasicView::dispatch_with`] answers.
#[allow(dead_code)]
pub trait CodecVariantPeekBasicVisitor<'f, H = ()> {
    /// What each method answers.
    type Out;

    /// The frame is the arm `CodecPeekArmA`: its view, read whole.
    fn visit_codec_peek_arm_a(&mut self, view: CodecPeekArmAView, hook: &mut H) -> Self::Out;

    /// The frame is the arm `CodecPeekArmB`: its view, read whole.
    fn visit_codec_peek_arm_b(&mut self, view: CodecPeekArmBView, hook: &mut H) -> Self::Out;
}

#[allow(dead_code)]
impl CodecVariantPeekBasicView {
    /// Read the frame at `cursor` as the arm its tag names and hand that arm's
    /// view to the arm's method of `visitor` (docs/adr/0202), every chain entry
    /// admitted: [`Self::dispatch_with`] with `()` as the hook.
    pub fn dispatch<'f, V: CodecVariantPeekBasicVisitor<'f>>(cursor: &mut SceCursor<'f>, visitor: &mut V) -> Result<V::Out, CodecError> {
        Self::dispatch_with(cursor, &mut (), visitor)
    }

    /// Read the frame at `cursor` as the arm its tag names, each chain entry
    /// shown to `hook` as it is read, and hand that arm's view and `hook` to
    /// the arm's method of `visitor` (docs/adr/0202): its answer is the answer.
    /// The cursor moves past the frame where the arm's view was read whole,
    /// as a decode moves it; a frame the arm's read refuses is answered with
    /// its refusal, no method is handed it, and the cursor stays where the
    /// frame starts.
    pub fn dispatch_with<'f, H: CodecVariantPeekBasicHook<'f>, V: CodecVariantPeekBasicVisitor<'f, H>>(cursor: &mut SceCursor<'f>, hook: &mut H, visitor: &mut V) -> Result<V::Out, CodecError> {
        let _peek = cursor.peek_u8()?;
        match _peek & 0x01 {
            0u8 => {
                let view = cursor.read_frame(|reader| CodecPeekArmAView::read_with(reader, hook))?;
                Ok(visitor.visit_codec_peek_arm_a(view, hook))
            }
            1u8 => {
                let view = cursor.read_frame(|reader| CodecPeekArmBView::read_with(reader, hook))?;
                Ok(visitor.visit_codec_peek_arm_b(view, hook))
            }
            // Build-time `codec/variant-arm-unreachable` proves the arm set
            // covers the tag domain without a default, so no tag read from its
            // bits reaches here; a tag outside the arms is a value the tag's
            // set does not hold, refused as the decode refuses it.
            _ => Err(CodecError::UndeclaredEnumValue),
        }
    }

    /// [`Self::dispatch_with`] by `admission`, a type the caller names
    /// (docs/adr/0202, amendment of 2026-12-25): the chains of the arm are
    /// judged by the set the admission states, whatever set `cursor` carries,
    /// and it carries its own again after the read. The arm is read with `hook`
    /// shown as a `JudgedBy` of the admission, as `SceCursor::read_frame_by`
    /// shows it, and the arm's method is handed the hook so shown, so what the
    /// method reads further with it is walked by the same admission.
    pub fn dispatch_by<'f, 'h, S: ::sce_forge_runtime::codec::Admission, H: ?Sized + CodecVariantPeekBasicHook<'f>, V: CodecVariantPeekBasicVisitor<'f, ::sce_forge_runtime::codec::JudgedBy<'h, S, H>>>(admission: S, cursor: &mut SceCursor<'f>, hook: &'h mut H, visitor: &mut V) -> Result<V::Out, CodecError> {
        cursor.judged_by(admission, hook, |cursor, hook| Self::dispatch_with(cursor, hook, visitor))
    }
}
