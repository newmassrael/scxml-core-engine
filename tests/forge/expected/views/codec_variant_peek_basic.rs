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

// ── Form (docs/adr/0180, D5) ─────────────────────────────────────────
/// What a form of `CodecVariantPeekBasic` says beside the arm of its variant: its presented
/// fields, which the entry of an arm (`CodecVariantPeekBasicWire::encode_{arm}`) reads
/// apart from the arm's body (docs/adr/0171).
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecVariantPeekBasicSource`], by filling the
/// parts ([`CodecVariantPeekBasicParts::of`]).
#[doc(hidden)]
pub trait CodecVariantPeekBasicEnvelopeForm: ::sce_forge_runtime::__private::Form {
}

/// The forms of `CodecVariantPeekBasic` its printed body writes: their fields
/// ([`CodecVariantPeekBasicEnvelopeForm`]) and the arm of the variant each holds, written by the
/// form the build gives the codec.
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecVariantPeekBasicSource`], by filling the
/// parts ([`CodecVariantPeekBasicParts::of`]).
#[doc(hidden)]
pub trait CodecVariantPeekBasicForm: CodecVariantPeekBasicEnvelopeForm {
    /// The arm of the variant this value holds.
    fn body(&self) -> CodecVariantPeekBasicVariantForm<'_, impl super::codec_peek_arm_a::CodecPeekArmAForm, impl super::codec_peek_arm_b::CodecPeekArmBForm>;

    /// Write the value into `w` by the form the build gives the codec: its
    /// printed body, or its table. A parent writes a value it holds
    /// through this, whatever form the value is in.
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error>;
}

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

// ── Source (ADR 0058) ────────────────────────────────────────────────
/// What a value of `CodecVariantPeekBasic` says beside the arm of its variant: its presented
/// fields, each in the type its parts hold it in.
/// A consumer's type implements it, and its value reaches the encode through
/// the parts it fills ([`CodecVariantPeekBasicParts::of`]), the one way in. A length, a count or
/// the flag a gated field is announced by is not among them; the encode
/// computes those from what is.
pub trait CodecVariantPeekBasicEnvelopeSource {
}

/// What a value of `CodecVariantPeekBasic` says: its presented fields ([`CodecVariantPeekBasicEnvelopeSource`]) and
/// the arm of its variant it holds, as its parts hold it.
pub trait CodecVariantPeekBasicSource: CodecVariantPeekBasicEnvelopeSource {
    /// The arm of the variant this value holds.
    fn body(&self) -> CodecVariantPeekBasicPartsBody;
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
/// each byte string a run of slices. A consumer's value is read into it
/// by [`Self::of`], the one way it reaches the encode.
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

impl ::sce_forge_runtime::__private::Form for CodecVariantPeekBasicParts {}

impl ::sce_forge_runtime::__private::Form for CodecVariantPeekBasicEnvelopeParts {}

impl CodecVariantPeekBasicEnvelopeForm for CodecVariantPeekBasicParts {
}

impl CodecVariantPeekBasicForm for CodecVariantPeekBasicParts {
    fn body(&self) -> CodecVariantPeekBasicVariantForm<'_, impl super::codec_peek_arm_a::CodecPeekArmAForm, impl super::codec_peek_arm_b::CodecPeekArmBForm> {
        match &self.body {
            CodecVariantPeekBasicPartsBody::CodecPeekArmA(_b) => CodecVariantPeekBasicVariantForm::CodecPeekArmA(_b),
            CodecVariantPeekBasicPartsBody::CodecPeekArmB(_b) => CodecVariantPeekBasicVariantForm::CodecPeekArmB(_b),
        }
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecVariantPeekBasicWire::write_printed(self, w)
    }
}

impl CodecVariantPeekBasicEnvelopeForm for CodecVariantPeekBasicEnvelopeParts {
}

#[allow(dead_code)]
impl CodecVariantPeekBasicParts {
    /// The parts of what `src` says, each accessor of [`CodecVariantPeekBasicSource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecVariantPeekBasicSource + ?Sized>(src: &S) -> Self {
        Self {
            body: src.body(),
        }
    }

    /// Encode the parts into the caller-owned sink: the bytes the codec's
    /// `encode` writes for the value they hold, by the form the build gives
    /// the codec.
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecVariantPeekBasicWire::encode_form(self, w)
    }
}

#[allow(dead_code)]
impl CodecVariantPeekBasicEnvelopeParts {
    /// The parts of what `src` says, each accessor of [`CodecVariantPeekBasicEnvelopeSource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecVariantPeekBasicEnvelopeSource + ?Sized>(_src: &S) -> Self {
        Self {
        }
    }
}

impl ::sce_forge_runtime::__private::Form for CodecVariantPeekBasic {}

impl CodecVariantPeekBasicEnvelopeForm for CodecVariantPeekBasic {
}

impl CodecVariantPeekBasicForm for CodecVariantPeekBasic {
    fn body(&self) -> CodecVariantPeekBasicVariantForm<'_, impl super::codec_peek_arm_a::CodecPeekArmAForm, impl super::codec_peek_arm_b::CodecPeekArmBForm> {
        match &self.body {
            CodecVariantPeekBasicVariant::CodecPeekArmA(_b) => CodecVariantPeekBasicVariantForm::CodecPeekArmA(_b),
            CodecVariantPeekBasicVariant::CodecPeekArmB(_b) => CodecVariantPeekBasicVariantForm::CodecPeekArmB(_b),
        }
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecVariantPeekBasicWire::write_printed(self, w)
    }
}

impl ::sce_forge_runtime::__private::Form for CodecVariantPeekBasicView {}

impl CodecVariantPeekBasicEnvelopeForm for CodecVariantPeekBasicView {
}

impl CodecVariantPeekBasicForm for CodecVariantPeekBasicView {
    fn body(&self) -> CodecVariantPeekBasicVariantForm<'_, impl super::codec_peek_arm_a::CodecPeekArmAForm, impl super::codec_peek_arm_b::CodecPeekArmBForm> {
        match &self.body {
            CodecVariantPeekBasicViewVariant::CodecPeekArmA(_b) => CodecVariantPeekBasicVariantForm::CodecPeekArmA(_b),
            CodecVariantPeekBasicViewVariant::CodecPeekArmB(_b) => CodecVariantPeekBasicVariantForm::CodecPeekArmB(_b),
        }
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecVariantPeekBasicWire::write_printed(self, w)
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
    pub fn encode_codec_peek_arm_a<K: SceSink>(src: &CodecVariantPeekBasicEnvelopeParts, body: &super::codec_peek_arm_a::CodecPeekArmAParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_peek_arm_a(src, body, w)
    }

    /// [`Self::encode_codec_peek_arm_a`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_peek_arm_a<K: SceSink>(src: &CodecVariantPeekBasicEnvelopeParts, body: &super::codec_peek_arm_a::CodecPeekArmAParts, w: &mut K) -> Result<(), K::Error> {
        let _ = src;
        super::codec_peek_arm_a::CodecPeekArmAForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_peek_arm_a`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_peek_arm_a(src: &CodecVariantPeekBasicEnvelopeParts, body: &super::codec_peek_arm_a::CodecPeekArmAParts) -> usize {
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
    pub fn encode_codec_peek_arm_b<K: SceSink>(src: &CodecVariantPeekBasicEnvelopeParts, body: &super::codec_peek_arm_b::CodecPeekArmBParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_peek_arm_b(src, body, w)
    }

    /// [`Self::encode_codec_peek_arm_b`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_peek_arm_b<K: SceSink>(src: &CodecVariantPeekBasicEnvelopeParts, body: &super::codec_peek_arm_b::CodecPeekArmBParts, w: &mut K) -> Result<(), K::Error> {
        let _ = src;
        super::codec_peek_arm_b::CodecPeekArmBForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_peek_arm_b`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_peek_arm_b(src: &CodecVariantPeekBasicEnvelopeParts, body: &super::codec_peek_arm_b::CodecPeekArmBParts) -> usize {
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
    /// Whether the `ChainHook` of the type of `entry`, an entry the view's table
    /// reads, judges the entries of a chain by what it admits; `None` for an entry
    /// of a type no chain the read reaches holds.
    #[doc(hidden)]
    fn table_admits(&self, entry: &'static ::sce_forge_runtime::table::TableKey) -> Option<bool> {
        if let Some(admits) = <Self as super::codec_peek_arm_a::CodecPeekArmAHook<'f>>::table_admits(self, entry) {
            return Some(admits);
        }
        if let Some(admits) = <Self as super::codec_peek_arm_b::CodecPeekArmBHook<'f>>::table_admits(self, entry) {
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
        if let Some(shown) = <Self as super::codec_peek_arm_a::CodecPeekArmAHook<'f>>::show_table_entry(self, site, bytes, entry) {
            return Some(shown);
        }
        if let Some(shown) = <Self as super::codec_peek_arm_b::CodecPeekArmBHook<'f>>::show_table_entry(self, site, bytes, entry) {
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
        if let Some(set) = <Self as super::codec_peek_arm_a::CodecPeekArmAHook<'f>>::table_admission(self, entry, site) {
            return Some(set);
        }
        if let Some(set) = <Self as super::codec_peek_arm_b::CodecPeekArmBHook<'f>>::table_admission(self, entry, site) {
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
        <Self as super::codec_peek_arm_a::CodecPeekArmAHook<'f>>::table_refused(self, entry, site, refused)
            || <Self as super::codec_peek_arm_b::CodecPeekArmBHook<'f>>::table_refused(self, entry, site, refused)
    }
}

impl<'f, H: ?Sized> CodecVariantPeekBasicHook<'f> for H where H: super::codec_peek_arm_a::CodecPeekArmAHook<'f> + super::codec_peek_arm_b::CodecPeekArmBHook<'f> {}

/// A `CodecVariantPeekBasicHook` as the hook the table of `CodecVariantPeekBasicView` shows each chain entry to
/// (docs/adr/0180, D4): each entry is shown to the `ChainHook` of its type, as the
/// printed read shows it, and judged by what its chain admits where that hook reads
/// as a participant.
#[allow(dead_code)]
pub struct CodecVariantPeekBasicTableHook<'h, H: ?Sized>(pub &'h mut H);

impl<'f, H: ?Sized + CodecVariantPeekBasicHook<'f>> ::sce_forge_runtime::table::TableHook<'f> for CodecVariantPeekBasicTableHook<'_, H> {
    fn admits(&self, entry: &'static ::sce_forge_runtime::table::TableKey) -> bool {
        <H as CodecVariantPeekBasicHook<'f>>::table_admits(self.0, entry).unwrap_or(true)
    }

    fn entry(
        &mut self,
        site: ::sce_forge_runtime::codec::ChainSite,
        bytes: &'f [u8],
        entry: ::sce_forge_runtime::table::ShownEntry<'_, 'f>,
    ) -> Result<(), ::sce_forge_runtime::codec::EntryRefused> {
        <H as CodecVariantPeekBasicHook<'f>>::show_table_entry(self.0, site, bytes, entry).unwrap_or(Ok(()))
    }

    fn admission(
        &self,
        entry: &'static ::sce_forge_runtime::table::TableKey,
        site: ::sce_forge_runtime::codec::ChainSite,
    ) -> &'static ::sce_forge_runtime::codec::AdmissionSet {
        <H as CodecVariantPeekBasicHook<'f>>::table_admission(self.0, entry, site)
            .unwrap_or(&::sce_forge_runtime::codec::AdmissionSet::DOCUMENT)
    }

    fn refused(
        &mut self,
        entry: &'static ::sce_forge_runtime::table::TableKey,
        site: ::sce_forge_runtime::codec::ChainSite,
        refused: ::sce_forge_runtime::codec::RefusedEntry,
    ) {
        <H as CodecVariantPeekBasicHook<'f>>::table_refused(self.0, entry, site, refused);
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
    fn read_with(_r: &mut SceReader<'f>, _a: &[u8; 0], _h: &mut H) -> Self::Entry<'f> {
        CodecVariantPeekBasicView::read_with(_r, _h)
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
    pub fn read(cursor: &mut SceReader<'_>) -> Self {
        let _hook = &mut ();
        // RFC §synth-5-B peek-byte / streaming-prefix:
        // streaming prefix decode (variable-length fields supported via
        // per-field present_if/tlv-chain/embed/repeat helpers). Peek-byte
        // mode additionally peeks the cursor's next byte for the variant
        // tag without advancing — the arm body decoder reads the peeked
        // byte as its own header byte (Zenoh response/request body MID
        // dispatch shape per network.c:347-364 + 220-235).
        let _peek = cursor.peek_u8();
        // Dispatch on the tag field; each arm reads its body's view as a value
        // from the reader and is made of it once, so no arm is installed
        // holding a default body before its body is read (docs/adr/0128). The
        // default arm (when declared) carries the runtime tag value so encode
        // can round-trip it back onto the wire.
        let body = match _peek & 0x01 {
            0u8 => CodecVariantPeekBasicViewVariant::CodecPeekArmA(CodecPeekArmAView::read_with(cursor, _hook)),
            1u8 => CodecVariantPeekBasicViewVariant::CodecPeekArmB(CodecPeekArmBView::read_with(cursor, _hook)),
            // Build-time `codec/variant-arm-unreachable` proves the
            // arm set covers the tag domain without a default, so no tag
            // read from its bits reaches here; a tag outside the arms is a
            // value the tag's set does not hold, recorded as that refusal,
            // and the view is the arm the reader's verdict discards.
            _ => {
                cursor.fail(CodecError::UndeclaredEnumValue);
                CodecVariantPeekBasicViewVariant::default()
            }
        };
        Self {
            body,
        }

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
    /// stands in `_out`, in place where `_out` holds that arm or a present
    /// body already, as a destination read into frame after frame does, and
    /// otherwise read as a value and moved in once. No default is written
    /// first (docs/adr/0128). On a refusal `_out` holds what the reads made of
    /// the frame and is not to be read.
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
        // Dispatch on the tag field; each arm reads its body's view where
        // `_out.body` holds it (docs/adr/0227): in place where it holds that
        // arm, as a destination read into frame after frame does, and as a
        // value moved in once where it holds another, so no arm is installed
        // holding a default body (docs/adr/0128). The default arm (when
        // declared) carries the runtime tag value so encode can round-trip it
        // back onto the wire.
        match _peek & 0x01 {
            0u8 => {
                if let CodecVariantPeekBasicViewVariant::CodecPeekArmA(_b) = &mut _out.body {
                    CodecPeekArmAView::read_into_with(cursor, _b, _hook);
                } else {
                    _out.body = CodecVariantPeekBasicViewVariant::CodecPeekArmA(CodecPeekArmAView::read_with(cursor, _hook));
                }
            }
            1u8 => {
                if let CodecVariantPeekBasicViewVariant::CodecPeekArmB(_b) = &mut _out.body {
                    CodecPeekArmBView::read_into_with(cursor, _b, _hook);
                } else {
                    _out.body = CodecVariantPeekBasicViewVariant::CodecPeekArmB(CodecPeekArmBView::read_with(cursor, _hook));
                }
            }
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
/// the hook each chain entry of it was shown to. What the method answers is
/// what [`CodecVariantPeekBasicView::dispatch_with`] answers.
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
}
