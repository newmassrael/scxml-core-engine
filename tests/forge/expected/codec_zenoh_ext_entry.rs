#![doc = "SCE-MAP: codec_zenoh_ext_entry:52 :: _forge_body"]
// SCE-MAP: codec_zenoh_ext_entry:52 :: _forge_body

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

use super::codec_zenoh_ext_unit::CodecZenohExtUnit;
use super::codec_zenoh_ext_zint::CodecZenohExtZint;

use super::codec_zenoh_ext_unit::CodecZenohExtUnitView;
use super::codec_zenoh_ext_zint::CodecZenohExtZintView;
use super::codec_zenoh_ext_zbuf::CodecZenohExtZbufView;

/// How the chains of the set over this codec that state it alike are scanned
/// (docs/adr/0173, docs/adr/0225 D3): where they end, their depth and the bits
/// of the entry's carrier that end them, as data the runtime's one scan reads,
/// handed beside the site of each chain.
#[allow(dead_code)]
pub(super) static CHAIN_SCAN_0C22E35667DEEFA5: ::sce_forge_runtime::codec::ChainScanTable = ::sce_forge_runtime::codec::ChainScanTable::new(
    ::sce_forge_runtime::codec::ChainTable::new(
        ::sce_forge_runtime::codec::ChainEnd::Flag,
        None,
        ::sce_forge_runtime::codec::Span::range(7, 1),
        &[],
        0,
    ),
    0,
);

/// A tag `CodecZenohExtEntry` names no arm for, which its default arm holds: a
/// value inside the 2 bits the tag is read from and outside
/// every arm's tag (docs/adr/0065 §6 R3). A default arm is written with the tag
/// it holds and read back as the default arm, so no tag it holds is refused.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct CodecZenohExtEntryUnknownTag(u8);

#[allow(dead_code)]
impl CodecZenohExtEntryUnknownTag {
    /// `tag` as a tag no arm names, or `None` when it is past the tag's bits or
    /// is an arm's.
    pub const fn new(tag: u8) -> Option<Self> {
        match tag {
            0..=2 => None,
            _ if tag > 3 => None,
            _ => Some(Self(tag)),
        }
    }

    /// The tag.
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl ::sce_forge_runtime::codec::UnknownTag for CodecZenohExtEntryUnknownTag {
    const SPACE: ::sce_forge_runtime::codec::TagSpace =
        ::sce_forge_runtime::codec::TagSpace::new(3, &[(0, 2)]);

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
use super::codec_zenoh_ext_zbuf::CodecZenohExtZbufOwned;
/// What `CodecZenohExtEntryIn` and the codecs it holds ask of a storage profile.
#[allow(dead_code)]
pub trait CodecZenohExtEntryStorage: ::core::fmt::Debug + Clone + PartialEq + super::codec_zenoh_ext_zbuf::CodecZenohExtZbufStorage {}

impl<S: ::core::fmt::Debug + Clone + PartialEq + super::codec_zenoh_ext_zbuf::CodecZenohExtZbufStorage> CodecZenohExtEntryStorage for S {}

/// What `CodecZenohExtEntryIn<Lent<'a, D>>` asks of the profile `D`: how it holds
/// the lists of `CodecZenohExtEntry` and of the codecs it holds, since the lent
/// form borrows every byte string and text from the frame (docs/adr/0077 §7).
#[allow(dead_code)]
pub trait CodecZenohExtEntryLentStorage: ::core::fmt::Debug + Clone + PartialEq + super::codec_zenoh_ext_zbuf::CodecZenohExtZbufLentStorage {}

impl<D: ::core::fmt::Debug + Clone + PartialEq + super::codec_zenoh_ext_zbuf::CodecZenohExtZbufLentStorage> CodecZenohExtEntryLentStorage for D {}

/// What a decode of a frame of the lifetime `'f` asks of a storage profile
/// beside CodecZenohExtEntryStorage: how it stores each field of that frame.
/// Where the build reads the value by its table, the profile also states
/// itself (CodecZenohExtEntryStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecZenohExtEntryFrom<'f>: CodecZenohExtEntryStorage + super::codec_zenoh_ext_zbuf::CodecZenohExtZbufFrom<'f> {
    /// Read a `CodecZenohExtEntryIn` through `cursor` in the form the build
    /// gives it: by its table, or by its printed body.
    #[doc(hidden)]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecZenohExtEntryIn<Self>
    where
        Self: Sized;

    /// [`Self::read_by_form`] into `out`, which the read writes over.
    #[doc(hidden)]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecZenohExtEntryIn<Self>)
    where
        Self: Sized;
}

impl<'f, S: CodecZenohExtEntryStorage + super::codec_zenoh_ext_zbuf::CodecZenohExtZbufFrom<'f>> CodecZenohExtEntryFrom<'f> for S {
    #[inline]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecZenohExtEntryIn<S> {
        CodecZenohExtEntryIn::<S>::read(cursor)
    }

    #[inline]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecZenohExtEntryIn<S>) {
        CodecZenohExtEntryIn::<S>::read_into(cursor, out);
    }
}

/// What a table of `CodecZenohExtEntryIn`, or of a codec it holds, asks of a
/// storage profile beside CodecZenohExtEntryStorage: that the profile and the
/// container of each field state their layouts (docs/adr/0180, D2). The impls
/// that read and write a value by its table ask it, and no public signature
/// does; the profile holds every codec its build keeps printed without it.
#[allow(dead_code)]
pub trait CodecZenohExtEntryStated: CodecZenohExtEntryStorage + ::sce_forge_runtime::table::StatedProfile + super::codec_zenoh_ext_zbuf::CodecZenohExtZbufStated {}

impl<S: CodecZenohExtEntryStorage + ::sce_forge_runtime::table::StatedProfile + super::codec_zenoh_ext_zbuf::CodecZenohExtZbufStated> CodecZenohExtEntryStated for S {}

/// What an encode of `CodecZenohExtEntryIn` asks of a storage profile beside
/// CodecZenohExtEntryStorage: that each codec it holds is written at the profile
/// too, and where the build writes the value by its table, that the profile
/// states itself (CodecZenohExtEntryStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecZenohExtEntryWrite: CodecZenohExtEntryStorage + super::codec_zenoh_ext_zbuf::CodecZenohExtZbufWrite {
    /// Write `value` into `w` in the form the build gives it: by its table,
    /// or by its printed body, with the flags a parent sets where the codec
    /// has any (docs/adr/0180, D5).
    #[doc(hidden)]
    fn write_by_form<K: SceSink>(value: &CodecZenohExtEntryIn<Self>, w: &mut K, over: &CodecZenohExtEntryOverrides) -> Result<(), K::Error>
    where
        Self: Sized;
}

impl<S: CodecZenohExtEntryStorage + super::codec_zenoh_ext_zbuf::CodecZenohExtZbufWrite> CodecZenohExtEntryWrite for S {
    #[inline]
    fn write_by_form<K: SceSink>(value: &CodecZenohExtEntryIn<S>, w: &mut K, over: &CodecZenohExtEntryOverrides) -> Result<(), K::Error> {
        CodecZenohExtEntryWire::write_printed_in(value, w, over)
    }
}
// `CodecZenohExtEntryIn<S>` is the one value this codec has, at the storage
// profile `S` (docs/adr/0077 §7). `CodecZenohExtEntry<'a>` is it on `Lent`, which
// borrows bytes and text from the frame, and `CodecZenohExtEntryOwned<S>` names it
// at a profile that holds them.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
pub struct CodecZenohExtEntryIn<S: CodecZenohExtEntryStorage> {
    pub header: u8,
    pub body: CodecZenohExtEntryVariantIn<S>,
}

/// The eager form: bytes and text borrowed from the frame, lists held inline.
#[allow(dead_code)]
pub type CodecZenohExtEntry<'a> = CodecZenohExtEntryIn<::sce_forge_runtime::codec::Lent<'a>>;

/// The value at a profile that holds its bytes and text.
#[allow(dead_code)]
pub type CodecZenohExtEntryOwned<S = ::sce_forge_runtime::codec::DefaultStorage> = CodecZenohExtEntryIn<S>;

impl<S: CodecZenohExtEntryStorage> Default for CodecZenohExtEntryIn<S> {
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
pub enum CodecZenohExtEntryVariantIn<S: CodecZenohExtEntryStorage> {
    CodecZenohExtUnit(CodecZenohExtUnit) = 0,
    CodecZenohExtZint(CodecZenohExtZint) = 1,
    CodecZenohExtZbuf(CodecZenohExtZbufOwned<S>) = 2,
    Default {
        tag: CodecZenohExtEntryUnknownTag,
        body: CodecZenohExtUnit,
    } = 3,
}

#[allow(dead_code)]
pub type CodecZenohExtEntryVariant<'a> = CodecZenohExtEntryVariantIn<::sce_forge_runtime::codec::Lent<'a>>;

#[allow(dead_code)]
pub type CodecZenohExtEntryOwnedVariant<S = ::sce_forge_runtime::codec::DefaultStorage> = CodecZenohExtEntryVariantIn<S>;

impl<S: CodecZenohExtEntryStorage> Default for CodecZenohExtEntryVariantIn<S> {
    fn default() -> Self {
        // RFC variant-default-uniformity: pick the declared default
        // arm (`<sce:arm default="true"/>`) so a freshly-constructed
        // envelope round-trips byte-exactly through `encode() ->
        // decode()` — pairs with the inner codec's `<sce:flag value=>`
        // -baked `Default::default()` to close the dispatch loop.
        Self::CodecZenohExtUnit(CodecZenohExtUnit::default())
    }
}

#[allow(dead_code)]
impl<S: CodecZenohExtEntryStorage> CodecZenohExtEntryIn<S> {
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
    pub fn decode<'f>(cursor: &mut SceCursor<'f>) -> Result<Self, CodecError> where S: CodecZenohExtEntryFrom<'f> {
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
    pub fn decode_into<'f>(cursor: &mut SceCursor<'f>, _out: &mut Self) -> Result<(), CodecError> where S: CodecZenohExtEntryFrom<'f> {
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
    pub fn read_into<'f>(cursor: &mut SceReader<'f>, _out: &mut Self) where S: CodecZenohExtEntryFrom<'f> {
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
        match (header >> 5) & 0x03 {
            0u8 => {
                if !matches!(_out.body, CodecZenohExtEntryVariantIn::CodecZenohExtUnit(_)) {
                    _out.body = CodecZenohExtEntryVariantIn::CodecZenohExtUnit(CodecZenohExtUnit::default());
                }
                if let CodecZenohExtEntryVariantIn::CodecZenohExtUnit(_b) = &mut _out.body {
                    CodecZenohExtUnit::read_into(cursor, _b);
                }
            }
            1u8 => {
                if !matches!(_out.body, CodecZenohExtEntryVariantIn::CodecZenohExtZint(_)) {
                    _out.body = CodecZenohExtEntryVariantIn::CodecZenohExtZint(CodecZenohExtZint::default());
                }
                if let CodecZenohExtEntryVariantIn::CodecZenohExtZint(_b) = &mut _out.body {
                    CodecZenohExtZint::read_into(cursor, _b);
                }
            }
            2u8 => {
                if !matches!(_out.body, CodecZenohExtEntryVariantIn::CodecZenohExtZbuf(_)) {
                    _out.body = CodecZenohExtEntryVariantIn::CodecZenohExtZbuf(CodecZenohExtZbufOwned::<S>::default());
                }
                if let CodecZenohExtEntryVariantIn::CodecZenohExtZbuf(_b) = &mut _out.body {
                    CodecZenohExtZbufOwned::<S>::read_into(cursor, _b);
                }
            }
            other => {
                if let CodecZenohExtEntryVariantIn::Default { tag, .. } = &mut _out.body {
                    *tag = CodecZenohExtEntryUnknownTag(other);
                } else {
                    _out.body = CodecZenohExtEntryVariantIn::Default {
                        tag: CodecZenohExtEntryUnknownTag(other),
                        body: CodecZenohExtUnit::default(),
                    };
                }
                if let CodecZenohExtEntryVariantIn::Default { body: _b, .. } = &mut _out.body {
                    CodecZenohExtUnit::read_into(cursor, _b);
                }
            }
        }
        _out.header = header;

    }

    /// [`Self::read_into`] of a value of its own: a list's entry, which the
    /// list then holds.
    pub fn read<'f>(cursor: &mut SceReader<'f>) -> Self where S: CodecZenohExtEntryFrom<'f> {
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


    /// Encode `self` into the caller-owned sink. Every value has a frame
    /// (docs/adr/0065), so the only error is the sink's own:
    /// `CodecError::BufferOverflow` from a bounded sink when the destination
    /// has insufficient remaining capacity, and none from a sink that cannot
    /// refuse (`VecSink`, `CountSink`).
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> where S: CodecZenohExtEntryWrite {
        CodecZenohExtEntryWire::encode_form(self, w)
    }

    sce_forge_runtime::with_alloc! {
        /// Heap-backed convenience facade. It reserves nothing, since the
        /// codec has no largest frame or one past `u32` (docs/adr/0077 §7), and
        /// delegates to `encode` over a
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
        pub fn encode_to_vec(&self) -> Vec<u8> where S: CodecZenohExtEntryWrite {
            let mut _sce_v: Vec<u8> = Vec::new();
            let Ok(()) = self.encode(&mut VecSink::new(&mut _sce_v));
            _sce_v
        }
    }
}

/// The arm of `CodecZenohExtEntry`'s variant a value holds, each arm's body as the
/// source it says. The tag is not among them: `CodecZenohExtEntry` derives it from
/// the arm, as it derives a length, and a default arm presents the tag
/// it could not name.
// A default arm's tag is read by the codec that embeds this one and
// derives its own carrier bits from the arm, which not every build uses.
#[allow(dead_code)]
pub enum CodecZenohExtEntryVariantForm<'s, A0: ?Sized, A1: ?Sized, A2: ?Sized, D: ?Sized> {
    CodecZenohExtUnit(&'s A0),
    CodecZenohExtZint(&'s A1),
    CodecZenohExtZbuf(&'s A2),
    Default { tag: CodecZenohExtEntryUnknownTag, body: &'s D },
}

impl<'s, A0: ?Sized, A1: ?Sized, A2: ?Sized, D: ?Sized> CodecZenohExtEntryVariantForm<'s, A0, A1, A2, D> {
    /// The tag of the arm this is: the value the document gives a known
    /// arm, and the tag a default arm holds. It is the tag the encode
    /// writes, or the one a caller hands the decode for a variant whose
    /// wire form carries none.
    pub fn tag(&self) -> u8 {
        match self {
            Self::CodecZenohExtUnit(_) => 0,
            Self::CodecZenohExtZint(_) => 1,
            Self::CodecZenohExtZbuf(_) => 2,
            Self::Default { tag, .. } => tag.get(),
        }
    }
}

/// Flags of `CodecZenohExtEntry` a parent sets in place of the ones a value presents:
/// the end flag of a chain whose entries are `CodecZenohExtEntry`, which the chain
/// derives from where an entry stands.
#[doc(hidden)]
#[derive(Debug, Default, Clone, Copy)]
pub struct CodecZenohExtEntryOverrides {
    /// The `M` flag of `header`, when a parent sets it.
    pub header_m: Option<bool>,
    /// The `Z` flag of `header`, when a parent sets it.
    pub header_z: Option<bool>,
}

#[allow(dead_code)]
impl CodecZenohExtEntryOverrides {
    /// Sets `M` of `header` and nothing else.
    #[allow(clippy::needless_update)]
    pub fn header_m(value: bool) -> Self {
        Self { header_m: Some(value), ..Self::default() }
    }

    /// Sets `Z` of `header` and nothing else.
    #[allow(clippy::needless_update)]
    pub fn header_z(value: bool) -> Self {
        Self { header_z: Some(value), ..Self::default() }
    }
}

// ── Form (docs/adr/0180, D5) ─────────────────────────────────────────
/// What a form of `CodecZenohExtEntry` says beside the arm of its variant: its presented
/// fields, which the entry of an arm (`CodecZenohExtEntryWire::encode_{arm}`) reads
/// apart from the arm's body (docs/adr/0171).
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecZenohExtEntrySource`], by filling the
/// parts ([`CodecZenohExtEntryParts::of`]).
#[doc(hidden)]
pub trait CodecZenohExtEntryEnvelopeForm: ::sce_forge_runtime::__private::Form {
    /// The `header` field.
    fn header(&self) -> u8;
}

/// The forms of `CodecZenohExtEntry` its printed body writes: their fields
/// ([`CodecZenohExtEntryEnvelopeForm`]) and the arm of the variant each holds, written by the
/// form the build gives the codec.
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecZenohExtEntrySource`], by filling the
/// parts ([`CodecZenohExtEntryParts::of`]).
#[doc(hidden)]
pub trait CodecZenohExtEntryForm: CodecZenohExtEntryEnvelopeForm {
    /// The arm of the variant this value holds.
    fn body(&self) -> CodecZenohExtEntryVariantForm<'_, impl super::codec_zenoh_ext_unit::CodecZenohExtUnitForm, impl super::codec_zenoh_ext_zint::CodecZenohExtZintForm, impl super::codec_zenoh_ext_zbuf::CodecZenohExtZbufForm, impl super::codec_zenoh_ext_unit::CodecZenohExtUnitForm>;

    /// [`Self::write_form`] with the flags a parent sets in place of the
    /// ones the value holds.
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecZenohExtEntryOverrides) -> Result<(), K::Error>;

    /// Write the value into `w` by the form the build gives the codec: its
    /// printed body, or its table. A parent writes a value it holds
    /// through this, whatever form the value is in.
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        self.write_form_in(w, &CodecZenohExtEntryOverrides::default())
    }

    /// The value read into the parts ([`CodecZenohExtEntryParts`]), handed to `then`: the
    /// one form the printed body of a codec that lowers its values writes
    /// (docs/adr/0058).
    fn lowered<R>(&self, then: impl FnOnce(&CodecZenohExtEntryParts<'_>) -> R) -> R;
}

impl<T: CodecZenohExtEntryEnvelopeForm + ?Sized> CodecZenohExtEntryEnvelopeForm for &T {
    fn header(&self) -> u8 {
        (**self).header()
    }
}

impl<T: CodecZenohExtEntryForm + ?Sized> CodecZenohExtEntryForm for &T {
    fn body(&self) -> CodecZenohExtEntryVariantForm<'_, impl super::codec_zenoh_ext_unit::CodecZenohExtUnitForm, impl super::codec_zenoh_ext_zint::CodecZenohExtZintForm, impl super::codec_zenoh_ext_zbuf::CodecZenohExtZbufForm, impl super::codec_zenoh_ext_unit::CodecZenohExtUnitForm> {
        (**self).body()
    }
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecZenohExtEntryOverrides) -> Result<(), K::Error> {
        (**self).write_form_in(w, over)
    }
    fn lowered<R>(&self, then: impl FnOnce(&CodecZenohExtEntryParts<'_>) -> R) -> R {
        (**self).lowered(then)
    }
}

// ── Source (ADR 0058) ────────────────────────────────────────────────
/// What a value of `CodecZenohExtEntry` says beside the arm of its variant: its presented
/// fields, each in the type its parts hold it in.
/// A consumer's type implements it, and its value reaches the encode through
/// the parts it fills ([`CodecZenohExtEntryParts::of`]), the one way in. A length, a count or
/// the flag a gated field is announced by is not among them; the encode
/// computes those from what is.
pub trait CodecZenohExtEntryEnvelopeSource {
    /// The `header` field.
    fn header(&self) -> u8;
}

/// What a value of `CodecZenohExtEntry` says: its presented fields ([`CodecZenohExtEntryEnvelopeSource`]) and
/// the arm of its variant it holds, as its parts hold it.
pub trait CodecZenohExtEntrySource: CodecZenohExtEntryEnvelopeSource {
    /// The arm of the variant this value holds.
    fn body(&self) -> CodecZenohExtEntryPartsBody<'_>;
}

/// The arm of `CodecZenohExtEntry`'s variant that [`CodecZenohExtEntryParts`] holds, its body in place.
// The arms hold bodies of different sizes in place, as the value's enum
// does, which a table reads by its layout.
#[allow(dead_code, clippy::large_enum_variant)]
#[repr(C, u8)]
#[derive(Debug, Clone)]
pub enum CodecZenohExtEntryPartsBody<'a> {
    CodecZenohExtUnit(super::codec_zenoh_ext_unit::CodecZenohExtUnitParts) = 0,
    CodecZenohExtZint(super::codec_zenoh_ext_zint::CodecZenohExtZintParts) = 1,
    CodecZenohExtZbuf(super::codec_zenoh_ext_zbuf::CodecZenohExtZbufParts<'a>) = 2,
    /// The tag the grammar could not name, and the body it holds.
    Default { tag: CodecZenohExtEntryUnknownTag, body: super::codec_zenoh_ext_unit::CodecZenohExtUnitParts } = 3,
}

/// A value of `CodecZenohExtEntry` held in the types a caller already has, which the
/// encode alone reads (docs/adr/0180, D5): each list a slice of its
/// entries' parts within its bound, each body its own parts in place and
/// each byte string a run of slices. A consumer's value is read into it
/// by [`Self::of`], the one way it reaches the encode.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecZenohExtEntryParts<'a> {
    /// The `header` field.
    pub header: u8,
    /// The arm of the variant this value holds.
    pub body: CodecZenohExtEntryPartsBody<'a>,
}

/// The fields of [`CodecZenohExtEntryParts`] beside the arm of the variant, in the same
/// types: what the entry of an arm is handed with that arm's body
/// (docs/adr/0171).
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecZenohExtEntryEnvelopeParts {
    /// The `header` field.
    pub header: u8,
}

impl<'a> ::sce_forge_runtime::__private::Form for CodecZenohExtEntryParts<'a> {}

impl ::sce_forge_runtime::__private::Form for CodecZenohExtEntryEnvelopeParts {}

impl<'a> CodecZenohExtEntryEnvelopeForm for CodecZenohExtEntryParts<'a> {
    fn header(&self) -> u8 {
        self.header
    }
}

impl<'a> CodecZenohExtEntryForm for CodecZenohExtEntryParts<'a> {
    fn body(&self) -> CodecZenohExtEntryVariantForm<'_, impl super::codec_zenoh_ext_unit::CodecZenohExtUnitForm, impl super::codec_zenoh_ext_zint::CodecZenohExtZintForm, impl super::codec_zenoh_ext_zbuf::CodecZenohExtZbufForm, impl super::codec_zenoh_ext_unit::CodecZenohExtUnitForm> {
        match &self.body {
            CodecZenohExtEntryPartsBody::CodecZenohExtUnit(_b) => CodecZenohExtEntryVariantForm::CodecZenohExtUnit(_b),
            CodecZenohExtEntryPartsBody::CodecZenohExtZint(_b) => CodecZenohExtEntryVariantForm::CodecZenohExtZint(_b),
            CodecZenohExtEntryPartsBody::CodecZenohExtZbuf(_b) => CodecZenohExtEntryVariantForm::CodecZenohExtZbuf(_b),
            CodecZenohExtEntryPartsBody::Default { tag, body } => CodecZenohExtEntryVariantForm::Default { tag: *tag, body },
        }
    }
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecZenohExtEntryOverrides) -> Result<(), K::Error> {
        CodecZenohExtEntryWire::write_printed_in(self, w, over)
    }
    fn lowered<R>(&self, then: impl FnOnce(&CodecZenohExtEntryParts<'_>) -> R) -> R {
        then(self)
    }
}

impl CodecZenohExtEntryEnvelopeForm for CodecZenohExtEntryEnvelopeParts {
    fn header(&self) -> u8 {
        self.header
    }
}

#[allow(dead_code)]
impl<'a> CodecZenohExtEntryParts<'a> {
    /// The parts of what `src` says, each accessor of [`CodecZenohExtEntrySource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecZenohExtEntrySource + ?Sized>(src: &'a S) -> Self {
        Self {
            header: src.header(),
            body: src.body(),
        }
    }

    /// Encode the parts into the caller-owned sink: the bytes the codec's
    /// `encode` writes for the value they hold, by the form the build gives
    /// the codec.
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecZenohExtEntryWire::encode_form(self, w)
    }
}

#[allow(dead_code)]
impl CodecZenohExtEntryEnvelopeParts {
    /// The parts of what `src` says, each accessor of [`CodecZenohExtEntryEnvelopeSource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecZenohExtEntryEnvelopeSource + ?Sized>(src: &S) -> Self {
        Self {
            header: src.header(),
        }
    }
}

#[allow(dead_code)]
impl<'a> CodecZenohExtEntryParts<'a> {
    /// The least value of `CodecZenohExtEntry`'s parts: every number zero, every
    /// element a gate decides absent, every list, byte string and text
    /// empty, each body its own least value and the arm of the variant
    /// whose body has one (docs/adr/0180, amendment of 2026-12-13). A
    /// constant, which a writer fills a place no read reads with, as a
    /// slot of a list it stages: the build decided each fact a
    /// constructor of it would check.
    pub const VACANT: Self = Self {
        header: 0,
        body: CodecZenohExtEntryPartsBody::CodecZenohExtUnit(<super::codec_zenoh_ext_unit::CodecZenohExtUnitParts>::VACANT),
    };
}

impl<S: CodecZenohExtEntryWrite> ::sce_forge_runtime::__private::Form for CodecZenohExtEntryOwned<S> {}

impl<S: CodecZenohExtEntryWrite> CodecZenohExtEntryEnvelopeForm for CodecZenohExtEntryOwned<S> {
    fn header(&self) -> u8 {
        self.header
    }
}

impl<S: CodecZenohExtEntryWrite> CodecZenohExtEntryForm for CodecZenohExtEntryOwned<S> {
    fn body(&self) -> CodecZenohExtEntryVariantForm<'_, impl super::codec_zenoh_ext_unit::CodecZenohExtUnitForm, impl super::codec_zenoh_ext_zint::CodecZenohExtZintForm, impl super::codec_zenoh_ext_zbuf::CodecZenohExtZbufForm, impl super::codec_zenoh_ext_unit::CodecZenohExtUnitForm> {
        match &self.body {
            CodecZenohExtEntryOwnedVariant::CodecZenohExtUnit(_b) => CodecZenohExtEntryVariantForm::CodecZenohExtUnit(_b),
            CodecZenohExtEntryOwnedVariant::CodecZenohExtZint(_b) => CodecZenohExtEntryVariantForm::CodecZenohExtZint(_b),
            CodecZenohExtEntryOwnedVariant::CodecZenohExtZbuf(_b) => CodecZenohExtEntryVariantForm::CodecZenohExtZbuf(_b),
            CodecZenohExtEntryOwnedVariant::Default { tag, body } => CodecZenohExtEntryVariantForm::Default { tag: *tag, body },
        }
    }
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecZenohExtEntryOverrides) -> Result<(), K::Error> {
        CodecZenohExtEntryWire::write_printed_in(self, w, over)
    }
    fn lowered<R>(&self, then: impl FnOnce(&CodecZenohExtEntryParts<'_>) -> R) -> R {
        match &self.body {
            CodecZenohExtEntryOwnedVariant::CodecZenohExtUnit(_b) => super::codec_zenoh_ext_unit::CodecZenohExtUnitForm::lowered(_b, |_p| then(&CodecZenohExtEntryParts { header: self.header, body: CodecZenohExtEntryPartsBody::CodecZenohExtUnit(_p.clone()) })),
            CodecZenohExtEntryOwnedVariant::CodecZenohExtZint(_b) => super::codec_zenoh_ext_zint::CodecZenohExtZintForm::lowered(_b, |_p| then(&CodecZenohExtEntryParts { header: self.header, body: CodecZenohExtEntryPartsBody::CodecZenohExtZint(_p.clone()) })),
            CodecZenohExtEntryOwnedVariant::CodecZenohExtZbuf(_b) => super::codec_zenoh_ext_zbuf::CodecZenohExtZbufForm::lowered(_b, |_p| then(&CodecZenohExtEntryParts { header: self.header, body: CodecZenohExtEntryPartsBody::CodecZenohExtZbuf(_p.clone()) })),
            CodecZenohExtEntryOwnedVariant::Default { tag, body: _b } => super::codec_zenoh_ext_unit::CodecZenohExtUnitForm::lowered(_b, |_p| then(&CodecZenohExtEntryParts { header: self.header, body: CodecZenohExtEntryPartsBody::Default { tag: *tag, body: _p.clone() } })),
        }
    }
}

impl<'a> ::sce_forge_runtime::__private::Form for CodecZenohExtEntryView<'a> {}

impl<'a> CodecZenohExtEntryEnvelopeForm for CodecZenohExtEntryView<'a> {
    fn header(&self) -> u8 {
        self.header
    }
}

impl<'a> CodecZenohExtEntryForm for CodecZenohExtEntryView<'a> {
    fn body(&self) -> CodecZenohExtEntryVariantForm<'_, impl super::codec_zenoh_ext_unit::CodecZenohExtUnitForm, impl super::codec_zenoh_ext_zint::CodecZenohExtZintForm, impl super::codec_zenoh_ext_zbuf::CodecZenohExtZbufForm, impl super::codec_zenoh_ext_unit::CodecZenohExtUnitForm> {
        match &self.body {
            CodecZenohExtEntryViewVariant::CodecZenohExtUnit(_b) => CodecZenohExtEntryVariantForm::CodecZenohExtUnit(_b),
            CodecZenohExtEntryViewVariant::CodecZenohExtZint(_b) => CodecZenohExtEntryVariantForm::CodecZenohExtZint(_b),
            CodecZenohExtEntryViewVariant::CodecZenohExtZbuf(_b) => CodecZenohExtEntryVariantForm::CodecZenohExtZbuf(_b),
            CodecZenohExtEntryViewVariant::Default { tag, body } => CodecZenohExtEntryVariantForm::Default { tag: *tag, body },
        }
    }
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecZenohExtEntryOverrides) -> Result<(), K::Error> {
        CodecZenohExtEntryWire::write_printed_in(self, w, over)
    }
    fn lowered<R>(&self, then: impl FnOnce(&CodecZenohExtEntryParts<'_>) -> R) -> R {
        match &self.body {
            CodecZenohExtEntryViewVariant::CodecZenohExtUnit(_b) => super::codec_zenoh_ext_unit::CodecZenohExtUnitForm::lowered(_b, |_p| then(&CodecZenohExtEntryParts { header: self.header, body: CodecZenohExtEntryPartsBody::CodecZenohExtUnit(_p.clone()) })),
            CodecZenohExtEntryViewVariant::CodecZenohExtZint(_b) => super::codec_zenoh_ext_zint::CodecZenohExtZintForm::lowered(_b, |_p| then(&CodecZenohExtEntryParts { header: self.header, body: CodecZenohExtEntryPartsBody::CodecZenohExtZint(_p.clone()) })),
            CodecZenohExtEntryViewVariant::CodecZenohExtZbuf(_b) => super::codec_zenoh_ext_zbuf::CodecZenohExtZbufForm::lowered(_b, |_p| then(&CodecZenohExtEntryParts { header: self.header, body: CodecZenohExtEntryPartsBody::CodecZenohExtZbuf(_p.clone()) })),
            CodecZenohExtEntryViewVariant::Default { tag, body: _b } => super::codec_zenoh_ext_unit::CodecZenohExtUnitForm::lowered(_b, |_p| then(&CodecZenohExtEntryParts { header: self.header, body: CodecZenohExtEntryPartsBody::Default { tag: *tag, body: _p.clone() } })),
        }
    }
}

/// The codec `CodecZenohExtEntry` itself: what writes a form of its value (its value,
/// its view or its parts, [`CodecZenohExtEntryParts`]), holding no value and naming no
/// storage profile. A parent and every form write through it, so a
/// profile that cannot hold some field is never asked for here
/// (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecZenohExtEntryWire;

#[allow(dead_code)]
impl CodecZenohExtEntryWire {
    /// Encode the value `src` holds into the caller-owned sink: the bytes
    /// `CodecZenohExtEntry::encode` writes for it. A length, a count or a gate flag is
    /// computed from what
    /// `src` holds. Every value `src` can hold has a frame, so the
    /// only error is the sink's (docs/adr/0065).
    pub fn encode_form<S: CodecZenohExtEntryForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed(src, w)
    }

    /// The tag of the arm `src` holds ([`CodecZenohExtEntryVariantForm::tag`]).
    pub fn tag_of<S: CodecZenohExtEntryForm + ?Sized>(src: &S) -> u8 {
        src.body().tag()
    }

    /// [`Self::encode_form`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_printed<S: CodecZenohExtEntryForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed_in(src, w, &CodecZenohExtEntryOverrides::default())
    }

    /// [`Self::write_printed`] with the flags a parent sets in place of the
    /// ones `src` holds. `src` is read once into its parts, whatever form
    /// it is in, and the wire is written from that one form
    /// (`write_parts_in`).
    #[doc(hidden)]
    pub fn write_printed_in<S: CodecZenohExtEntryForm + ?Sized, K: SceSink>(src: &S, w: &mut K, over: &CodecZenohExtEntryOverrides) -> Result<(), K::Error> {
        src.lowered(|_p| Self::write_parts_in(_p, w, over))
    }

    /// The wire of `src`, the one form every form of this codec is read
    /// into: one writer for each sink, however many forms are written. It is
    /// out of line unless every write is asked inlined (`--inline-encode`):
    /// inlined into `write_printed_in`, it is copied into each form.
    #[inline(never)]
    fn write_parts_in<K: SceSink>(src: &CodecZenohExtEntryParts<'_>, w: &mut K, over: &CodecZenohExtEntryOverrides) -> Result<(), K::Error> {
        let _d_header_enc: u8 = src.body().tag();
        let mut _c_header: u8 = (src.header() & !0x60) | (_d_header_enc << 5);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x10) | (u8::from(_o) << 4);
        }
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        w.write_u8(_c_header)?;
        match src.body() {
            CodecZenohExtEntryVariantForm::CodecZenohExtUnit(_b) => super::codec_zenoh_ext_unit::CodecZenohExtUnitForm::write_form(_b, w)?,
            CodecZenohExtEntryVariantForm::CodecZenohExtZint(_b) => super::codec_zenoh_ext_zint::CodecZenohExtZintForm::write_form(_b, w)?,
            CodecZenohExtEntryVariantForm::CodecZenohExtZbuf(_b) => super::codec_zenoh_ext_zbuf::CodecZenohExtZbufForm::write_form(_b, w)?,
            CodecZenohExtEntryVariantForm::Default { body: _b, .. } => super::codec_zenoh_ext_unit::CodecZenohExtUnitForm::write_form(_b, w)?,
        }
        Ok(())
    }

    /// The bytes [`Self::encode_form`] writes for `src`, found without
    /// writing them: the sum of the widths of its fields, each codec it
    /// holds by its own `size_of` (docs/adr/0200).
    #[inline]
    pub fn size_of<S: CodecZenohExtEntryForm + ?Sized>(src: &S) -> usize {
        Self::size_of_in(src, &CodecZenohExtEntryOverrides::default())
    }

    /// [`Self::size_of`] with the flags a parent sets in place of the
    /// ones `src` holds, the size of `write_printed_in`.
    pub fn size_of_in<S: CodecZenohExtEntryForm + ?Sized>(src: &S, over: &CodecZenohExtEntryOverrides) -> usize {
        src.lowered(|_p| Self::size_parts(_p, over))
    }

    /// The bytes the parts writer writes for the parts `src`.
    #[allow(unused_variables, unused_assignments)]
    fn size_parts(src: &CodecZenohExtEntryParts<'_>, over: &CodecZenohExtEntryOverrides) -> usize {
        let mut _n: usize = 0;
        let _d_header_enc: u8 = src.body().tag();
        let mut _c_header: u8 = (src.header() & !0x60) | (_d_header_enc << 5);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x10) | (u8::from(_o) << 4);
        }
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        _n += 1;
        _n += match src.body() {
            CodecZenohExtEntryVariantForm::CodecZenohExtUnit(_b) => super::codec_zenoh_ext_unit::CodecZenohExtUnitWire::size_of(_b),
            CodecZenohExtEntryVariantForm::CodecZenohExtZint(_b) => super::codec_zenoh_ext_zint::CodecZenohExtZintWire::size_of(_b),
            CodecZenohExtEntryVariantForm::CodecZenohExtZbuf(_b) => super::codec_zenoh_ext_zbuf::CodecZenohExtZbufWire::size_of(_b),
            CodecZenohExtEntryVariantForm::Default { body: _b, .. } => super::codec_zenoh_ext_unit::CodecZenohExtUnitWire::size_of(_b),
        };
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecZenohExtEntryPartsBody::CodecZenohExtUnit`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_ext_unit<K: SceSink>(src: &CodecZenohExtEntryEnvelopeParts, body: &super::codec_zenoh_ext_unit::CodecZenohExtUnitParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_ext_unit(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_ext_unit`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_ext_unit<K: SceSink>(src: &CodecZenohExtEntryEnvelopeParts, body: &super::codec_zenoh_ext_unit::CodecZenohExtUnitParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_ext_unit_in(src, body, w, &CodecZenohExtEntryOverrides::default())
    }

    /// [`Self::write_codec_zenoh_ext_unit`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_zenoh_ext_unit_in<K: SceSink>(src: &CodecZenohExtEntryEnvelopeParts, body: &super::codec_zenoh_ext_unit::CodecZenohExtUnitParts, w: &mut K, over: &CodecZenohExtEntryOverrides) -> Result<(), K::Error> {
        Self::write_parts_in(&CodecZenohExtEntryParts { header: src.header, body: CodecZenohExtEntryPartsBody::CodecZenohExtUnit(body.clone()) }, w, over)
    }

    /// The bytes [`Self::write_codec_zenoh_ext_unit`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_ext_unit(src: &CodecZenohExtEntryEnvelopeParts, body: &super::codec_zenoh_ext_unit::CodecZenohExtUnitParts) -> usize {
        Self::size_parts(&CodecZenohExtEntryParts { header: src.header, body: CodecZenohExtEntryPartsBody::CodecZenohExtUnit(body.clone()) }, &CodecZenohExtEntryOverrides::default())
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecZenohExtEntryPartsBody::CodecZenohExtZint`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_ext_zint<K: SceSink>(src: &CodecZenohExtEntryEnvelopeParts, body: &super::codec_zenoh_ext_zint::CodecZenohExtZintParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_ext_zint(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_ext_zint`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_ext_zint<K: SceSink>(src: &CodecZenohExtEntryEnvelopeParts, body: &super::codec_zenoh_ext_zint::CodecZenohExtZintParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_ext_zint_in(src, body, w, &CodecZenohExtEntryOverrides::default())
    }

    /// [`Self::write_codec_zenoh_ext_zint`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_zenoh_ext_zint_in<K: SceSink>(src: &CodecZenohExtEntryEnvelopeParts, body: &super::codec_zenoh_ext_zint::CodecZenohExtZintParts, w: &mut K, over: &CodecZenohExtEntryOverrides) -> Result<(), K::Error> {
        Self::write_parts_in(&CodecZenohExtEntryParts { header: src.header, body: CodecZenohExtEntryPartsBody::CodecZenohExtZint(body.clone()) }, w, over)
    }

    /// The bytes [`Self::write_codec_zenoh_ext_zint`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_ext_zint(src: &CodecZenohExtEntryEnvelopeParts, body: &super::codec_zenoh_ext_zint::CodecZenohExtZintParts) -> usize {
        Self::size_parts(&CodecZenohExtEntryParts { header: src.header, body: CodecZenohExtEntryPartsBody::CodecZenohExtZint(body.clone()) }, &CodecZenohExtEntryOverrides::default())
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecZenohExtEntryPartsBody::CodecZenohExtZbuf`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_ext_zbuf<K: SceSink>(src: &CodecZenohExtEntryEnvelopeParts, body: &super::codec_zenoh_ext_zbuf::CodecZenohExtZbufParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_ext_zbuf(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_ext_zbuf`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_ext_zbuf<K: SceSink>(src: &CodecZenohExtEntryEnvelopeParts, body: &super::codec_zenoh_ext_zbuf::CodecZenohExtZbufParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_ext_zbuf_in(src, body, w, &CodecZenohExtEntryOverrides::default())
    }

    /// [`Self::write_codec_zenoh_ext_zbuf`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_zenoh_ext_zbuf_in<K: SceSink>(src: &CodecZenohExtEntryEnvelopeParts, body: &super::codec_zenoh_ext_zbuf::CodecZenohExtZbufParts<'_>, w: &mut K, over: &CodecZenohExtEntryOverrides) -> Result<(), K::Error> {
        Self::write_parts_in(&CodecZenohExtEntryParts { header: src.header, body: CodecZenohExtEntryPartsBody::CodecZenohExtZbuf(body.clone()) }, w, over)
    }

    /// The bytes [`Self::write_codec_zenoh_ext_zbuf`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_ext_zbuf(src: &CodecZenohExtEntryEnvelopeParts, body: &super::codec_zenoh_ext_zbuf::CodecZenohExtZbufParts<'_>) -> usize {
        Self::size_parts(&CodecZenohExtEntryParts { header: src.header, body: CodecZenohExtEntryPartsBody::CodecZenohExtZbuf(body.clone()) }, &CodecZenohExtEntryOverrides::default())
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the default arm, whose tag is `tag`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_default<K: SceSink>(src: &CodecZenohExtEntryEnvelopeParts, tag: CodecZenohExtEntryUnknownTag, body: &super::codec_zenoh_ext_unit::CodecZenohExtUnitParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_default(src, tag, body, w)
    }

    /// [`Self::encode_default`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_default<K: SceSink>(src: &CodecZenohExtEntryEnvelopeParts, tag: CodecZenohExtEntryUnknownTag, body: &super::codec_zenoh_ext_unit::CodecZenohExtUnitParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_default_in(src, tag, body, w, &CodecZenohExtEntryOverrides::default())
    }

    /// [`Self::write_default`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_default_in<K: SceSink>(src: &CodecZenohExtEntryEnvelopeParts, tag: CodecZenohExtEntryUnknownTag, body: &super::codec_zenoh_ext_unit::CodecZenohExtUnitParts, w: &mut K, over: &CodecZenohExtEntryOverrides) -> Result<(), K::Error> {
        Self::write_parts_in(&CodecZenohExtEntryParts { header: src.header, body: CodecZenohExtEntryPartsBody::Default { tag, body: body.clone() } }, w, over)
    }

    /// The bytes [`Self::write_default`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_default(src: &CodecZenohExtEntryEnvelopeParts, tag: CodecZenohExtEntryUnknownTag, body: &super::codec_zenoh_ext_unit::CodecZenohExtUnitParts) -> usize {
        Self::size_parts(&CodecZenohExtEntryParts { header: src.header, body: CodecZenohExtEntryPartsBody::Default { tag, body: body.clone() } }, &CodecZenohExtEntryOverrides::default())
    }
}

impl<S: CodecZenohExtEntryForm + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S> for CodecZenohExtEntryWire {
    type Error<E> = E;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> where CodecError: From<K::Error> {
        <S as CodecZenohExtEntryForm>::write_form(src, w)
    }

    #[inline]
    fn size(src: &S) -> Result<usize, Self::Error<::core::convert::Infallible>> {
        Ok(Self::size_of(src))
    }
}

#[allow(dead_code)]
impl CodecZenohExtEntryWire {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: CodecZenohExtEntryForm + ?Sized>(src: &S) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: CodecZenohExtEntryForm + ?Sized>(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        <S as CodecZenohExtEntryForm>::write_form(src, &mut sink)?;
        Ok(sink.position())
    }
}


// ── View (ADR 0049) ──────────────────────────────────────────────────
/// What a read of `CodecZenohExtEntryView` asks of the hook it shows each chain entry to
/// (docs/adr/0171): a `ChainHook` of the entry of every chain the read reaches, this
/// codec's and those of every codec it reads. Every type that is all of them is one,
/// `()` among them. The view's table shows each entry it reads to the `ChainHook` of
/// the entry's type, which the trait answers (docs/adr/0180, D4).
#[allow(dead_code)]
pub trait CodecZenohExtEntryHook<'f>: super::codec_zenoh_ext_unit::CodecZenohExtUnitHook<'f> + super::codec_zenoh_ext_zint::CodecZenohExtZintHook<'f> + super::codec_zenoh_ext_zbuf::CodecZenohExtZbufHook<'f> {
    /// Whether the `ChainHook` of the type of `entry`, an entry the view's table
    /// reads, judges the entries of a chain by what it admits; `None` for an entry
    /// of a type no chain the read reaches holds.
    #[doc(hidden)]
    fn table_admits(&self, entry: &'static ::sce_forge_runtime::table::TableKey) -> Option<bool> {
        if let Some(admits) = <Self as super::codec_zenoh_ext_unit::CodecZenohExtUnitHook<'f>>::table_admits(self, entry) {
            return Some(admits);
        }
        if let Some(admits) = <Self as super::codec_zenoh_ext_zint::CodecZenohExtZintHook<'f>>::table_admits(self, entry) {
            return Some(admits);
        }
        if let Some(admits) = <Self as super::codec_zenoh_ext_zbuf::CodecZenohExtZbufHook<'f>>::table_admits(self, entry) {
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
        if let Some(shown) = <Self as super::codec_zenoh_ext_unit::CodecZenohExtUnitHook<'f>>::show_table_entry(self, site, bytes, entry) {
            return Some(shown);
        }
        if let Some(shown) = <Self as super::codec_zenoh_ext_zint::CodecZenohExtZintHook<'f>>::show_table_entry(self, site, bytes, entry) {
            return Some(shown);
        }
        if let Some(shown) = <Self as super::codec_zenoh_ext_zbuf::CodecZenohExtZbufHook<'f>>::show_table_entry(self, site, bytes, entry) {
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
        if let Some(set) = <Self as super::codec_zenoh_ext_unit::CodecZenohExtUnitHook<'f>>::table_admission(self, entry, site) {
            return Some(set);
        }
        if let Some(set) = <Self as super::codec_zenoh_ext_zint::CodecZenohExtZintHook<'f>>::table_admission(self, entry, site) {
            return Some(set);
        }
        if let Some(set) = <Self as super::codec_zenoh_ext_zbuf::CodecZenohExtZbufHook<'f>>::table_admission(self, entry, site) {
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
        <Self as super::codec_zenoh_ext_unit::CodecZenohExtUnitHook<'f>>::table_refused(self, entry, site, refused)
            || <Self as super::codec_zenoh_ext_zint::CodecZenohExtZintHook<'f>>::table_refused(self, entry, site, refused)
            || <Self as super::codec_zenoh_ext_zbuf::CodecZenohExtZbufHook<'f>>::table_refused(self, entry, site, refused)
    }
}

impl<'f, H: ?Sized> CodecZenohExtEntryHook<'f> for H where H: super::codec_zenoh_ext_unit::CodecZenohExtUnitHook<'f> + super::codec_zenoh_ext_zint::CodecZenohExtZintHook<'f> + super::codec_zenoh_ext_zbuf::CodecZenohExtZbufHook<'f> {}

/// A `CodecZenohExtEntryHook` as the hook the table of `CodecZenohExtEntryView` shows each chain entry to
/// (docs/adr/0180, D4): each entry is shown to the `ChainHook` of its type, as the
/// printed read shows it, and judged by what its chain admits where that hook reads
/// as a participant.
#[allow(dead_code)]
pub struct CodecZenohExtEntryTableHook<'h, H: ?Sized>(pub &'h mut H);

impl<'f, H: ?Sized + CodecZenohExtEntryHook<'f>> ::sce_forge_runtime::table::TableHook<'f> for CodecZenohExtEntryTableHook<'_, H> {
    fn admits(&self, entry: &'static ::sce_forge_runtime::table::TableKey) -> bool {
        <H as CodecZenohExtEntryHook<'f>>::table_admits(self.0, entry).unwrap_or(true)
    }

    fn entry(
        &mut self,
        site: ::sce_forge_runtime::codec::ChainSite,
        bytes: &'f [u8],
        entry: ::sce_forge_runtime::table::ShownEntry<'_, 'f>,
    ) -> Result<(), ::sce_forge_runtime::codec::EntryRefused> {
        <H as CodecZenohExtEntryHook<'f>>::show_table_entry(self.0, site, bytes, entry).unwrap_or(Ok(()))
    }

    fn admission(
        &self,
        entry: &'static ::sce_forge_runtime::table::TableKey,
        site: ::sce_forge_runtime::codec::ChainSite,
    ) -> &'static ::sce_forge_runtime::codec::AdmissionSet {
        <H as CodecZenohExtEntryHook<'f>>::table_admission(self.0, entry, site)
            .unwrap_or(&::sce_forge_runtime::codec::AdmissionSet::DOCUMENT)
    }

    fn refused(
        &mut self,
        entry: &'static ::sce_forge_runtime::table::TableKey,
        site: ::sce_forge_runtime::codec::ChainSite,
        refused: ::sce_forge_runtime::codec::RefusedEntry,
    ) {
        <H as CodecZenohExtEntryHook<'f>>::table_refused(self.0, entry, site, refused);
    }
}

/// How a list of `CodecZenohExtEntry` reads its entries when it carries nothing from one
/// entry to the next: one walk for every such list of every codec.
#[allow(dead_code)]
pub struct CodecZenohExtEntryWalk;

impl ::sce_forge_runtime::codec::ListWalk<0> for CodecZenohExtEntryWalk {
    type Entry<'b> = CodecZenohExtEntryView<'b>;

    #[inline(always)]
    fn read<'b>(_r: &mut SceReader<'b>, _a: &[u8; 0]) -> Self::Entry<'b> {
        CodecZenohExtEntryView::read_with(_r, &mut ())
    }

    fn advance(_e: &Self::Entry<'_>, _s: &mut [u8; 0]) {  }
}

impl<'f, H: CodecZenohExtEntryHook<'f>> ::sce_forge_runtime::codec::ListWalkWith<'f, H, 0> for CodecZenohExtEntryWalk {
    #[inline(always)]
    fn read_with(_r: &mut SceReader<'f>, _a: &[u8; 0], _h: &mut H) -> Self::Entry<'f> {
        CodecZenohExtEntryView::read_with(_r, _h)
    }
}

/// The number each carrier of `CodecZenohExtEntry` holds, by its place among its
/// fields: what the scan of a chain of it reads its rule's ranges off
/// (docs/adr/0173).
impl<'a> ::sce_forge_runtime::codec::EntryCarriers for CodecZenohExtEntryView<'a> {
    #[inline]
    fn carrier(&self, field: u8) -> u64 {
        match field {
            0 => u64::from(self.header),
            _ => 0,
        }
    }
}
// `CodecZenohExtEntryView` is what a decode of `CodecZenohExtEntry` learned, not a
// copy of what the wire repeated: a scalar, a string or a bytes field is held
// as `CodecZenohExtEntry` holds it, an embedded body or a variant arm as its
// own view, and a bounded list as the frame it was read from, how many entries
// it holds and what a walk needs to read them again (`ListView`). Its size
// depends on the number of fields and not on any `sce:max-count`, so moving
// one copies a few words however long its lists may be. `decode` refuses the
// frames `CodecZenohExtEntry::decode` refuses, with the same error: the entries
// are decoded once to check them, and a walk afterwards cannot fail.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq)]
#[repr(C, u8)]
pub enum CodecZenohExtEntryViewVariant<'a> {
    CodecZenohExtUnit(CodecZenohExtUnitView) = 0,
    CodecZenohExtZint(CodecZenohExtZintView) = 1,
    CodecZenohExtZbuf(CodecZenohExtZbufView<'a>) = 2,
    Default {
        tag: CodecZenohExtEntryUnknownTag,
        body: CodecZenohExtUnitView,
    } = 3,
}

impl<'a> Default for CodecZenohExtEntryViewVariant<'a> {
    fn default() -> Self {
        Self::CodecZenohExtUnit(CodecZenohExtUnitView::default())
    }
}

#[allow(dead_code)]
#[repr(C)]
#[derive(Default, Debug, Clone, PartialEq)]
pub struct CodecZenohExtEntryView<'a> {
    pub header: u8,
    pub body: CodecZenohExtEntryViewVariant<'a>,
}
#[allow(dead_code)]
impl<'a> CodecZenohExtEntryView<'a> {
    /// A view with every field at its own type's [`Default`]: the destination
    /// [`Self::decode_into`] fills.
    pub fn new() -> Self {
        Self::default()
    }

    /// Decode the next frame from `cursor`: the bytes, the bounds and the
    /// errors of [`CodecZenohExtEntryIn::decode`], held as a view. On success the
    /// cursor advances past the consumed bytes; on a refusal it does not move.
    /// The view is the value its read builds, answered as it is: no default of
    /// it is made first and copied over (docs/adr/0137).
    pub fn decode(cursor: &mut SceCursor<'a>) -> Result<Self, CodecError> {
        cursor.read_frame(Self::read)
    }

    /// [`Self::decode`] into a destination the caller owns, read where it
    /// stands ([`Self::read_into`]): no view is built elsewhere and copied in
    /// (docs/adr/0227). On `Err`, `_out` holds what the reads made of the
    /// frame and is not to be read.
    pub fn decode_into(cursor: &mut SceCursor<'a>, _out: &mut Self) -> Result<(), CodecError> {
        cursor.read_frame(|cursor| Self::read_into(cursor, _out))
    }

    /// Read the frame through `cursor`, the frame's reader, as a view: the
    /// view's default read into by [`Self::read_into`], the one body of a view
    /// that holds a body, an arm of its variant or an embedded body, read where
    /// it stands (docs/adr/0227, amendment of 2026-12-13). Every read is total,
    /// each refusal is recorded in the reader and the first of them is the
    /// frame's verdict.
    pub fn read(cursor: &mut SceReader<'a>) -> Self {
        let mut _out = Self::default();
        Self::read_into(cursor, &mut _out);
        _out
    }

    /// [`Self::read`], under the name every view reads with a chain hook
    /// (docs/adr/0130): no read of this view reaches a chain, so `_hook` is
    /// shown nothing and the read is one body whatever the hook
    /// (docs/adr/0195).
    #[inline(always)]
    pub fn read_with<H: CodecZenohExtEntryHook<'a>>(cursor: &mut SceReader<'a>, _hook: &mut H) -> Self {
        Self::read(cursor)
    }

    /// [`Self::read`] into `_out`, the place the caller names
    /// (docs/adr/0227): each field is written there once and each body the
    /// view holds, an arm of its variant or an embedded body, is read where it
    /// stands in `_out`, in place where `_out` holds that arm or a present
    /// body already, as a destination read into frame after frame does. An arm
    /// `_out` does not hold, or a gated body it holds none of, is first made
    /// holding its body's default, so each body is read by one call, and this
    /// is the one body of the view (docs/adr/0227, amendment of 2026-12-13).
    /// On a refusal `_out` holds what the reads made of the frame and is not
    /// to be read.
    ///
    /// No read of this view reaches a chain, so no hook is shown an entry: the
    /// body is read here, one function whatever hook
    /// [`Self::read_into_with`] is handed (docs/adr/0195).
    #[inline(never)]
    pub fn read_into(cursor: &mut SceReader<'a>, _out: &mut Self) {
        let _hook = &mut ();
        // Decode fixed prefix (RFC §synth-5-B variant primitive: fields
        // sit before the variant suffix on the wire).
        let raw = cursor.take_array::<1>();
        let header = raw[0];
        // Dispatch on the tag field; each arm reads its body's view where
        // `_out.body` holds it (docs/adr/0227), by one call: where it holds
        // another arm, the arm is first made holding its body's default, as
        // the eager form installs it, so the body is read in place by its read
        // into place alone and no value read of it is reached from here
        // (docs/adr/0227, amendment of 2026-12-13). A destination read into
        // frame after frame holds the arm already and is read as it is. The
        // default arm (when declared) carries the runtime tag value so encode
        // can round-trip it back onto the wire.
        match (header >> 5) & 0x03 {
            0u8 => {
                if !matches!(_out.body, CodecZenohExtEntryViewVariant::CodecZenohExtUnit(_)) {
                    _out.body = CodecZenohExtEntryViewVariant::CodecZenohExtUnit(CodecZenohExtUnitView::default());
                }
                if let CodecZenohExtEntryViewVariant::CodecZenohExtUnit(_b) = &mut _out.body {
                    CodecZenohExtUnitView::read_into_with(cursor, _b, _hook);
                }
            }
            1u8 => {
                if !matches!(_out.body, CodecZenohExtEntryViewVariant::CodecZenohExtZint(_)) {
                    _out.body = CodecZenohExtEntryViewVariant::CodecZenohExtZint(CodecZenohExtZintView::default());
                }
                if let CodecZenohExtEntryViewVariant::CodecZenohExtZint(_b) = &mut _out.body {
                    CodecZenohExtZintView::read_into_with(cursor, _b, _hook);
                }
            }
            2u8 => {
                if !matches!(_out.body, CodecZenohExtEntryViewVariant::CodecZenohExtZbuf(_)) {
                    _out.body = CodecZenohExtEntryViewVariant::CodecZenohExtZbuf(CodecZenohExtZbufView::default());
                }
                if let CodecZenohExtEntryViewVariant::CodecZenohExtZbuf(_b) = &mut _out.body {
                    CodecZenohExtZbufView::read_into_with(cursor, _b, _hook);
                }
            }
            other => {
                if let CodecZenohExtEntryViewVariant::Default { tag: _t, .. } = &mut _out.body {
                    *_t = CodecZenohExtEntryUnknownTag(other);
                } else {
                    _out.body = CodecZenohExtEntryViewVariant::Default {
                        tag: CodecZenohExtEntryUnknownTag(other),
                        body: CodecZenohExtUnitView::default(),
                    };
                }
                if let CodecZenohExtEntryViewVariant::Default { body: _b, .. } = &mut _out.body {
                    CodecZenohExtUnitView::read_into_with(cursor, _b, _hook);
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
    pub fn read_into_with<H: CodecZenohExtEntryHook<'a>>(cursor: &mut SceReader<'a>, _out: &mut Self, _hook: &mut H) {
        Self::read_into(cursor, _out);
    }

    /// [`Self::decode_into`] with each chain entry shown to `hook`
    /// ([`Self::read_into_with`]), read where `_out` stands
    /// (docs/adr/0227); the frame's verdict is the first refusal, the hook's
    /// among them.
    pub fn decode_with<H: CodecZenohExtEntryHook<'a>>(cursor: &mut SceCursor<'a>, _out: &mut Self, hook: &mut H) -> Result<(), CodecError> {
        cursor.read_frame(|cursor| Self::read_into_with(cursor, _out, hook))
    }

    /// Fill `_out`, the builder form [`CodecZenohExtEntryIn`] a sender fills and
    /// encodes, with what this view says: every field, each embedded body, the
    /// variant arm, and each list entry as the walk yields it, built in the
    /// destination where it will live. Fails only where the destination cannot
    /// hold it, which a destination of the same declared bounds does.
    // The name every view's method has (ADR 0049), which borrows because a
    // view is read, not consumed. Clippy leaves an exported method's name
    // alone; a crate that includes this module privately is asked to rename
    // it, and the one name is what lets a codec reach every view it holds.
    #[allow(clippy::wrong_self_convention)]
    pub fn into_builder<D>(&self, _out: &mut CodecZenohExtEntryIn<::sce_forge_runtime::codec::Lent<'a, D>>) -> Result<(), CodecError> where D: CodecZenohExtEntryLentStorage {
        _out.header = self.header;
        match &self.body {
            CodecZenohExtEntryViewVariant::CodecZenohExtUnit(_b) => {
                _out.body = CodecZenohExtEntryVariantIn::CodecZenohExtUnit(Default::default());
                if let CodecZenohExtEntryVariantIn::CodecZenohExtUnit(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecZenohExtEntryViewVariant::CodecZenohExtZint(_b) => {
                _out.body = CodecZenohExtEntryVariantIn::CodecZenohExtZint(Default::default());
                if let CodecZenohExtEntryVariantIn::CodecZenohExtZint(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecZenohExtEntryViewVariant::CodecZenohExtZbuf(_b) => {
                _out.body = CodecZenohExtEntryVariantIn::CodecZenohExtZbuf(Default::default());
                if let CodecZenohExtEntryVariantIn::CodecZenohExtZbuf(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecZenohExtEntryViewVariant::Default { tag, body } => {
                _out.body = CodecZenohExtEntryVariantIn::Default {
                    tag: *tag,
                    body: Default::default(),
                };
                if let CodecZenohExtEntryVariantIn::Default { body: _o, .. } = &mut _out.body {
                    body.into_builder(_o)?;
                }
            }
        }
        Ok(())
    }


    /// Encode what this view says into the caller-owned sink: the bytes
    /// [`CodecZenohExtEntryIn::encode`] writes for the value [`Self::into_builder`]
    /// fills, written straight from the view, walking each list, without the
    /// builder. It writes the canonical wire, not the frame the view was decoded
    /// from, so a frame `decode` accepted in a form that is not canonical is
    /// not passed on as it came.
    pub fn encode<S: SceSink>(&self, w: &mut S) -> Result<(), S::Error> {
        CodecZenohExtEntryWire::encode_form(self, w)
    }

    sce_forge_runtime::with_alloc! {
        /// Heap-backed convenience facade over [`Self::encode`], which refuses no
        /// value (docs/adr/0065).
        pub fn encode_to_vec(&self) -> Vec<u8> {
            let mut _sce_v: Vec<u8> = Vec::new();
            let Ok(()) = self.encode(&mut VecSink::new(&mut _sce_v));
            _sce_v
        }
    }

    pub fn ext_id(&self) -> u8 {
        self.header & 0x0F
    }

    pub fn m(&self) -> bool {
        (self.header & 0x10) != 0
    }

    pub fn enc(&self) -> u8 {
        (self.header >> 5) & 0x03
    }

    pub fn z(&self) -> bool {
        (self.header & 0x80) != 0
    }

}

// ── Owned projection (storage-parameterised native form) ─────────────
// `CodecZenohExtEntry<'a>` above is a zero-copy view borrowing the decode
// buffer. Consumers that persist a decoded value beyond the buffer's
// lifetime — including the self-contained bounded-collection that stores
// elements by value — call `.try_into_owned()` for this lifetime-free
// `CodecZenohExtEntryOwned`. The rkyv-style Archived(borrowed) ↔ native
// (owned) split, both generated from the one SCXML source (SSOT).
//
// The owned form is parameterised by a storage profile rather than fixed at
// build-configuration time: `CodecZenohExtEntryOwned<Heap>` holds growable
// containers with the declared capacities advisory, `CodecZenohExtEntryOwned<Inline>`
// holds every field inline at its declared capacity and never allocates, and
// both exist in the same binary. `CodecZenohExtEntryOwned` alone is the build's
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
// `let v: CodecZenohExtEntryOwned = CodecZenohExtEntryOwned { .. };`
// — because the fields reach the profile through its associated container
// types, which cannot be run backwards to recover the profile from a value.
// Naming it once is also what lets each field's container infer, so no call
// site repeats a capacity. A capacity is not in this file at all except as
// what `Inline` holds: a deployment answers for the same tags from its own.

#[allow(dead_code)]
impl<'a, D> CodecZenohExtEntryVariantIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecZenohExtEntryLentStorage {
    /// Deep-copy this borrowed variant body into its owned mirror at the
    /// given storage profile. Fallible because a borrowed arm body's own
    /// projection re-checks its declared capacities (the same bounds decode
    /// enforces) — on the growable profile no check can fire.
    pub fn try_into_owned_in<S: CodecZenohExtEntryFrom<'a>>(self) -> Result<CodecZenohExtEntryOwnedVariant<S>, CodecError> {
        Ok(match self {
            Self::CodecZenohExtUnit(_b) => CodecZenohExtEntryOwnedVariant::CodecZenohExtUnit(_b),
            Self::CodecZenohExtZint(_b) => CodecZenohExtEntryOwnedVariant::CodecZenohExtZint(_b),
            Self::CodecZenohExtZbuf(_b) => CodecZenohExtEntryOwnedVariant::CodecZenohExtZbuf(_b.try_into_owned_in::<S>()?),
            Self::Default { tag, body } => CodecZenohExtEntryOwnedVariant::Default { tag, body },
        })
    }

    /// The same projection at the build's default storage profile.
    pub fn try_into_owned(self) -> Result<CodecZenohExtEntryOwnedVariant, CodecError> {
        self.try_into_owned_in()
    }
}

#[allow(dead_code)]
impl<S: CodecZenohExtEntryStorage> CodecZenohExtEntryOwnedVariant<S> {
    /// Re-borrow this owned variant body back into its borrowed mirror —
    /// the inverse of the projection above. Reuses the borrowed view's
    /// single `encode`; the owned form deliberately carries no encode of
    /// its own.
    pub fn as_borrowed(&self) -> CodecZenohExtEntryVariantIn<::sce_forge_runtime::codec::Lent<'_, S>> {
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
    pub fn as_borrowed_into<'o>(&'o self, _out: &mut CodecZenohExtEntryVariantIn<::sce_forge_runtime::codec::Lent<'o, S>>) {
        match self {
            CodecZenohExtEntryOwnedVariant::CodecZenohExtUnit(_b) => {
                *_out = CodecZenohExtEntryVariantIn::CodecZenohExtUnit(Default::default());
                if let CodecZenohExtEntryVariantIn::CodecZenohExtUnit(_o) = _out {
                    *_o = _b.clone();
                }
            }
            CodecZenohExtEntryOwnedVariant::CodecZenohExtZint(_b) => {
                *_out = CodecZenohExtEntryVariantIn::CodecZenohExtZint(Default::default());
                if let CodecZenohExtEntryVariantIn::CodecZenohExtZint(_o) = _out {
                    *_o = _b.clone();
                }
            }
            CodecZenohExtEntryOwnedVariant::CodecZenohExtZbuf(_b) => {
                *_out = CodecZenohExtEntryVariantIn::CodecZenohExtZbuf(Default::default());
                if let CodecZenohExtEntryVariantIn::CodecZenohExtZbuf(_o) = _out {
                    _b.as_borrowed_into(_o);
                }
            }
            CodecZenohExtEntryOwnedVariant::Default { tag, body } => {
                *_out = CodecZenohExtEntryVariantIn::Default { tag: *tag, body: Default::default() };
                if let CodecZenohExtEntryVariantIn::Default { body: _o, .. } = _out {
                    *_o = body.clone();
                }
            }
        }
        
    }
}

// The lent value at any profile `D` that holds its lists: what a decode of a
// frame gives where bytes and text borrow it, `CodecZenohExtEntry<'a>` being it
// at `Inline` (docs/adr/0077 §7).
#[allow(dead_code)]
impl<'a, D> CodecZenohExtEntryIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecZenohExtEntryLentStorage {
    /// Deep-copy this borrowed zero-copy view into an owned, lifetime-free
    /// [`CodecZenohExtEntryOwned`] held in the given storage profile. Call at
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
    pub fn try_into_owned_in<S: CodecZenohExtEntryFrom<'a>>(self) -> Result<CodecZenohExtEntryOwned<S>, CodecError> {
        Ok(CodecZenohExtEntryOwned {
            header: self.header,
            body: self.body.try_into_owned_in::<S>()?,
        })
    }

    /// The same projection at the build's default storage profile — growable
    /// where an allocator exists, inline on the heap-free tier.
    pub fn try_into_owned(self) -> Result<CodecZenohExtEntryOwned, CodecError> {
        self.try_into_owned_in()
    }
}

#[allow(dead_code)]
impl<S: CodecZenohExtEntryStorage> CodecZenohExtEntryOwned<S> {
    /// Re-borrow this owned value back into the zero-copy borrowed view —
    /// the inverse of `try_into_owned_in`. `encode` lives only on the
    /// borrowed view (the owned form is read-only), so an owned consumer
    /// reaches it via `as_borrowed` then `encode` / `encode_to_vec`.
    /// Each field is projected by reference — a cheap re-borrow, not a copy.
    pub fn as_borrowed(&self) -> CodecZenohExtEntryIn<::sce_forge_runtime::codec::Lent<'_, S>> {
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
    pub fn as_borrowed_into<'o>(&'o self, _out: &mut CodecZenohExtEntryIn<::sce_forge_runtime::codec::Lent<'o, S>>) {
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
    pub fn transcode_in<D: for<'x> CodecZenohExtEntryFrom<'x>>(&self) -> Result<CodecZenohExtEntryOwned<D>, CodecError> {
        self.as_borrowed().try_into_owned_in::<D>()
    }
}
