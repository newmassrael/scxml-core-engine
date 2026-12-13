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
