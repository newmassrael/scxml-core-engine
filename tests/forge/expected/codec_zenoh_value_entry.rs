#![doc = "SCE-MAP: codec_zenoh_value_entry:14 :: _forge_body"]
// SCE-MAP: codec_zenoh_value_entry:14 :: _forge_body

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
use super::codec_zenoh_value_zbuf::CodecZenohValueZbufView;

/// A tag `CodecZenohValueEntry` names no arm for, which its default arm holds: a
/// value inside the 2 bits the tag is read from and outside
/// every arm's tag (docs/adr/0065 §6 R3). A default arm is written with the tag
/// it holds and read back as the default arm, so no tag it holds is refused.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct CodecZenohValueEntryUnknownTag(u8);

#[allow(dead_code)]
impl CodecZenohValueEntryUnknownTag {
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

impl ::sce_forge_runtime::codec::UnknownTag for CodecZenohValueEntryUnknownTag {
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
use super::codec_zenoh_value_zbuf::CodecZenohValueZbufOwned;
/// What `CodecZenohValueEntryIn` and the codecs it holds ask of a storage profile.
#[allow(dead_code)]
pub trait CodecZenohValueEntryStorage: ::core::fmt::Debug + Clone + PartialEq + super::codec_zenoh_value_zbuf::CodecZenohValueZbufStorage {}

impl<S: ::core::fmt::Debug + Clone + PartialEq + super::codec_zenoh_value_zbuf::CodecZenohValueZbufStorage> CodecZenohValueEntryStorage for S {}

/// What `CodecZenohValueEntryIn<Lent<'a, D>>` asks of the profile `D`: how it holds
/// the lists of `CodecZenohValueEntry` and of the codecs it holds, since the lent
/// form borrows every byte string and text from the frame (docs/adr/0077 §7).
#[allow(dead_code)]
pub trait CodecZenohValueEntryLentStorage: ::core::fmt::Debug + Clone + PartialEq + super::codec_zenoh_value_zbuf::CodecZenohValueZbufLentStorage {}

impl<D: ::core::fmt::Debug + Clone + PartialEq + super::codec_zenoh_value_zbuf::CodecZenohValueZbufLentStorage> CodecZenohValueEntryLentStorage for D {}

/// What a decode of a frame of the lifetime `'f` asks of a storage profile
/// beside CodecZenohValueEntryStorage: how it stores each field of that frame.
/// Where the build reads the value by its table, the profile also states
/// itself (CodecZenohValueEntryStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecZenohValueEntryFrom<'f>: CodecZenohValueEntryStorage + super::codec_zenoh_value_zbuf::CodecZenohValueZbufFrom<'f> {
    /// Read a `CodecZenohValueEntryIn` through `cursor` in the form the build
    /// gives it: by its table, or by its printed body.
    #[doc(hidden)]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, after_shm: u8) -> CodecZenohValueEntryIn<Self>
    where
        Self: Sized;

    /// [`Self::read_by_form`] into `out`, which the read writes over.
    #[doc(hidden)]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecZenohValueEntryIn<Self>, after_shm: u8)
    where
        Self: Sized;
}

impl<'f, S: CodecZenohValueEntryStorage + super::codec_zenoh_value_zbuf::CodecZenohValueZbufFrom<'f>> CodecZenohValueEntryFrom<'f> for S {
    #[inline]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, after_shm: u8) -> CodecZenohValueEntryIn<S> {
        CodecZenohValueEntryIn::<S>::read(cursor, after_shm)
    }

    #[inline]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecZenohValueEntryIn<S>, after_shm: u8) {
        CodecZenohValueEntryIn::<S>::read_into(cursor, out, after_shm);
    }
}

/// What a table of `CodecZenohValueEntryIn`, or of a codec it holds, asks of a
/// storage profile beside CodecZenohValueEntryStorage: that the profile and the
/// container of each field state their layouts (docs/adr/0180, D2). The impls
/// that read and write a value by its table ask it, and no public signature
/// does; the profile holds every codec its build keeps printed without it.
#[allow(dead_code)]
pub trait CodecZenohValueEntryStated: CodecZenohValueEntryStorage + ::sce_forge_runtime::table::StatedProfile + super::codec_zenoh_value_zbuf::CodecZenohValueZbufStated {}

impl<S: CodecZenohValueEntryStorage + ::sce_forge_runtime::table::StatedProfile + super::codec_zenoh_value_zbuf::CodecZenohValueZbufStated> CodecZenohValueEntryStated for S {}

/// What an encode of `CodecZenohValueEntryIn` asks of a storage profile beside
/// CodecZenohValueEntryStorage: that each codec it holds is written at the profile
/// too, and where the build writes the value by its table, that the profile
/// states itself (CodecZenohValueEntryStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecZenohValueEntryWrite: CodecZenohValueEntryStorage + super::codec_zenoh_value_zbuf::CodecZenohValueZbufWrite {
    /// Write `value` into `w` in the form the build gives it: by its table,
    /// or by its printed body, with the flags a parent sets where the codec
    /// has any (docs/adr/0180, D5).
    #[doc(hidden)]
    fn write_by_form<K: SceSink>(value: &CodecZenohValueEntryIn<Self>, w: &mut K, over: &CodecZenohValueEntryOverrides) -> Result<(), K::Error>
    where
        Self: Sized;
}

impl<S: CodecZenohValueEntryStorage + super::codec_zenoh_value_zbuf::CodecZenohValueZbufWrite> CodecZenohValueEntryWrite for S {
    #[inline]
    fn write_by_form<K: SceSink>(value: &CodecZenohValueEntryIn<S>, w: &mut K, over: &CodecZenohValueEntryOverrides) -> Result<(), K::Error> {
        CodecZenohValueEntryWire::write_printed_in(value, w, over)
    }
}
// `CodecZenohValueEntryIn<S>` is the one value this codec has, at the storage
// profile `S` (docs/adr/0077 §7). `CodecZenohValueEntry<'a>` is it on `Lent`, which
// borrows bytes and text from the frame, and `CodecZenohValueEntryOwned<S>` names it
// at a profile that holds them.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
pub struct CodecZenohValueEntryIn<S: CodecZenohValueEntryStorage> {
    pub header: u8,
    pub body: CodecZenohValueEntryVariantIn<S>,
}

// No eager form at the default profile: `Lent<'a>` holds each list as `Inline`
// does, and `Inline` holds no list whose protocol states no bound
// (docs/adr/0077 §7). Name the eager form at a profile that holds its lists,
// `CodecZenohValueEntryIn<Lent<'a, D>>`.

/// The value at a profile that holds its bytes and text, named
/// with the profile: the build's default on the heap-free tier is `Inline`, which
/// holds no field whose protocol states no bound (docs/adr/0077 §7).
#[allow(dead_code)]
pub type CodecZenohValueEntryOwned<S> = CodecZenohValueEntryIn<S>;

impl<S: CodecZenohValueEntryStorage> Default for CodecZenohValueEntryIn<S> {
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
pub enum CodecZenohValueEntryVariantIn<S: CodecZenohValueEntryStorage> {
    CodecZenohExtUnit(CodecZenohExtUnit),
    CodecZenohExtZint(CodecZenohExtZint),
    CodecZenohValueZbuf(CodecZenohValueZbufOwned<S>),
    Default {
        tag: CodecZenohValueEntryUnknownTag,
        body: CodecZenohExtUnit,
    },
}


#[allow(dead_code)]
pub type CodecZenohValueEntryOwnedVariant<S> = CodecZenohValueEntryVariantIn<S>;

impl<S: CodecZenohValueEntryStorage> Default for CodecZenohValueEntryVariantIn<S> {
    fn default() -> Self {
        // RFC variant-default-uniformity: pick the declared default
        // arm (`<sce:arm default="true"/>`) so a freshly-constructed
        // envelope round-trips byte-exactly through `encode() ->
        // decode()` — pairs with the inner codec's `<sce:flag value=>`
        // -baked `Default::default()` to close the dispatch loop.
        Self::CodecZenohExtUnit(CodecZenohExtUnit::default())
    }
}

// `CodecZenohValueEntry` is not a table of its value's layout (docs/adr/0180, D1):
// its caller hands it flag inputs, which no table reads, so every build reads and writes it by its printed body.

#[allow(dead_code)]
impl<S: CodecZenohValueEntryStorage> CodecZenohValueEntryIn<S> {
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
    pub fn decode<'f>(cursor: &mut SceCursor<'f>, after_shm: u8) -> Result<Self, CodecError> where S: CodecZenohValueEntryFrom<'f> {
        let mut _out = Self::default();
        Self::decode_into(cursor, &mut _out, after_shm)?;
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
    pub fn decode_into<'f>(cursor: &mut SceCursor<'f>, _out: &mut Self, after_shm: u8) -> Result<(), CodecError> where S: CodecZenohValueEntryFrom<'f> {
        cursor.read_frame(|cursor| Self::read_into(cursor, _out, after_shm))
    }

    /// Read the frame through `cursor`, the frame's reader, into `_out`: every
    /// read total, each refusal recorded in the reader and the first of them
    /// the frame's verdict, which the reader says once the frame is read
    /// (docs/adr/0128). A codec that embeds or dispatches to this one reads it
    /// through its own reader, so one frame has one verdict, and through this
    /// one function, out of line where the set reads it from two sites or more
    /// so that no site holds a copy (docs/adr/0136, docs/adr/0137).
    pub fn read_into<'f>(cursor: &mut SceReader<'f>, _out: &mut Self, after_shm: u8) where S: CodecZenohValueEntryFrom<'f> {
        // Declared-but-unconsumed flag inputs: defensive suppress per declared
        // `<sce:flag-input>` so codecs that haven't (yet) consumed an
        // input via `present-if` compile cleanly. The validator enforces
        // declaration; consumption is a per-codec design choice.
        let _ = after_shm;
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
                if !matches!(_out.body, CodecZenohValueEntryVariantIn::CodecZenohExtUnit(_)) {
                    _out.body = CodecZenohValueEntryVariantIn::CodecZenohExtUnit(CodecZenohExtUnit::default());
                }
                if let CodecZenohValueEntryVariantIn::CodecZenohExtUnit(_b) = &mut _out.body {
                    CodecZenohExtUnit::read_into(cursor, _b);
                }
            }
            1u8 => {
                if !matches!(_out.body, CodecZenohValueEntryVariantIn::CodecZenohExtZint(_)) {
                    _out.body = CodecZenohValueEntryVariantIn::CodecZenohExtZint(CodecZenohExtZint::default());
                }
                if let CodecZenohValueEntryVariantIn::CodecZenohExtZint(_b) = &mut _out.body {
                    CodecZenohExtZint::read_into(cursor, _b);
                }
            }
            2u8 => {
                if !matches!(_out.body, CodecZenohValueEntryVariantIn::CodecZenohValueZbuf(_)) {
                    _out.body = CodecZenohValueEntryVariantIn::CodecZenohValueZbuf(CodecZenohValueZbufOwned::<S>::default());
                }
                if let CodecZenohValueEntryVariantIn::CodecZenohValueZbuf(_b) = &mut _out.body {
                    CodecZenohValueZbufOwned::<S>::read_into(cursor, _b, after_shm);
                }
            }
            other => {
                if let CodecZenohValueEntryVariantIn::Default { tag, .. } = &mut _out.body {
                    *tag = CodecZenohValueEntryUnknownTag(other);
                } else {
                    _out.body = CodecZenohValueEntryVariantIn::Default {
                        tag: CodecZenohValueEntryUnknownTag(other),
                        body: CodecZenohExtUnit::default(),
                    };
                }
                if let CodecZenohValueEntryVariantIn::Default { body: _b, .. } = &mut _out.body {
                    CodecZenohExtUnit::read_into(cursor, _b);
                }
            }
        }
        _out.header = header;

    }

    /// [`Self::read_into`] of a value of its own: a list's entry, which the
    /// list then holds.
    pub fn read<'f>(cursor: &mut SceReader<'f>, after_shm: u8) -> Self where S: CodecZenohValueEntryFrom<'f> {
        let mut _out = Self::default();
        Self::read_into(cursor, &mut _out, after_shm);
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
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> where S: CodecZenohValueEntryWrite {
        CodecZenohValueEntryWire::encode_form(self, w)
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
        pub fn encode_to_vec(&self) -> Vec<u8> where S: CodecZenohValueEntryWrite {
            let mut _sce_v: Vec<u8> = Vec::new();
            let Ok(()) = self.encode(&mut VecSink::new(&mut _sce_v));
            _sce_v
        }
    }
}

/// The arm of `CodecZenohValueEntry`'s variant a value holds, each arm's body as the
/// source it says. The tag is not among them: `CodecZenohValueEntry` derives it from
/// the arm, as it derives a length, and a default arm presents the tag
/// it could not name.
// A default arm's tag is read by the codec that embeds this one and
// derives its own carrier bits from the arm, which not every build uses.
#[allow(dead_code)]
pub enum CodecZenohValueEntryVariantForm<'s, A0: ?Sized, A1: ?Sized, A2: ?Sized, D: ?Sized> {
    CodecZenohExtUnit(&'s A0),
    CodecZenohExtZint(&'s A1),
    CodecZenohValueZbuf(&'s A2),
    Default { tag: CodecZenohValueEntryUnknownTag, body: &'s D },
}

impl<'s, A0: ?Sized, A1: ?Sized, A2: ?Sized, D: ?Sized> CodecZenohValueEntryVariantForm<'s, A0, A1, A2, D> {
    /// The tag of the arm this is: the value the document gives a known
    /// arm, and the tag a default arm holds. It is the tag the encode
    /// writes, or the one a caller hands the decode for a variant whose
    /// wire form carries none.
    pub fn tag(&self) -> u8 {
        match self {
            Self::CodecZenohExtUnit(_) => 0,
            Self::CodecZenohExtZint(_) => 1,
            Self::CodecZenohValueZbuf(_) => 2,
            Self::Default { tag, .. } => tag.get(),
        }
    }
}

/// Flags of `CodecZenohValueEntry` a parent sets in place of the ones a value presents:
/// the end flag of a chain whose entries are `CodecZenohValueEntry`, which the chain
/// derives from where an entry stands.
#[doc(hidden)]
#[derive(Debug, Default, Clone, Copy)]
pub struct CodecZenohValueEntryOverrides {
    /// The `M` flag of `header`, when a parent sets it.
    pub header_m: Option<bool>,
    /// The `Z` flag of `header`, when a parent sets it.
    pub header_z: Option<bool>,
}

#[allow(dead_code)]
impl CodecZenohValueEntryOverrides {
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
/// What a form of `CodecZenohValueEntry` says beside the arm of its variant: its presented
/// fields, which the entry of an arm (`CodecZenohValueEntryWire::encode_{arm}`) reads
/// apart from the arm's body (docs/adr/0171).
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecZenohValueEntrySource`], by filling the
/// parts ([`CodecZenohValueEntryParts::of`]).
#[doc(hidden)]
pub trait CodecZenohValueEntryEnvelopeForm: ::sce_forge_runtime::__private::Form {
    /// The `header` field.
    fn header(&self) -> u8;
}

/// The forms of `CodecZenohValueEntry` its printed body writes: their fields
/// ([`CodecZenohValueEntryEnvelopeForm`]) and the arm of the variant each holds, written by the
/// form the build gives the codec.
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecZenohValueEntrySource`], by filling the
/// parts ([`CodecZenohValueEntryParts::of`]).
#[doc(hidden)]
pub trait CodecZenohValueEntryForm: CodecZenohValueEntryEnvelopeForm {
    /// The arm of the variant this value holds.
    fn body(&self) -> CodecZenohValueEntryVariantForm<'_, impl super::codec_zenoh_ext_unit::CodecZenohExtUnitForm, impl super::codec_zenoh_ext_zint::CodecZenohExtZintForm, impl super::codec_zenoh_value_zbuf::CodecZenohValueZbufForm, impl super::codec_zenoh_ext_unit::CodecZenohExtUnitForm>;

    /// [`Self::write_form`] with the flags a parent sets in place of the
    /// ones the value holds.
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecZenohValueEntryOverrides) -> Result<(), K::Error>;

    /// Write the value into `w` by the form the build gives the codec: its
    /// printed body, or its table. A parent writes a value it holds
    /// through this, whatever form the value is in.
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        self.write_form_in(w, &CodecZenohValueEntryOverrides::default())
    }
}

impl<T: CodecZenohValueEntryEnvelopeForm + ?Sized> CodecZenohValueEntryEnvelopeForm for &T {
    fn header(&self) -> u8 {
        (**self).header()
    }
}

impl<T: CodecZenohValueEntryForm + ?Sized> CodecZenohValueEntryForm for &T {
    fn body(&self) -> CodecZenohValueEntryVariantForm<'_, impl super::codec_zenoh_ext_unit::CodecZenohExtUnitForm, impl super::codec_zenoh_ext_zint::CodecZenohExtZintForm, impl super::codec_zenoh_value_zbuf::CodecZenohValueZbufForm, impl super::codec_zenoh_ext_unit::CodecZenohExtUnitForm> {
        (**self).body()
    }
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecZenohValueEntryOverrides) -> Result<(), K::Error> {
        (**self).write_form_in(w, over)
    }
}

// ── Source (ADR 0058) ────────────────────────────────────────────────
/// What a value of `CodecZenohValueEntry` says beside the arm of its variant: its presented
/// fields, each in the type its parts hold it in.
/// A consumer's type implements it, and its value reaches the encode through
/// the parts it fills ([`CodecZenohValueEntryParts::of`]), the one way in. A length, a count or
/// the flag a gated field is announced by is not among them; the encode
/// computes those from what is.
pub trait CodecZenohValueEntryEnvelopeSource {
    /// The `header` field.
    fn header(&self) -> u8;
}

/// What a value of `CodecZenohValueEntry` says: its presented fields ([`CodecZenohValueEntryEnvelopeSource`]) and
/// the arm of its variant it holds, as its parts hold it.
pub trait CodecZenohValueEntrySource: CodecZenohValueEntryEnvelopeSource {
    /// The arm of the variant this value holds.
    fn body(&self) -> CodecZenohValueEntryPartsBody<'_>;
}

/// The arm of `CodecZenohValueEntry`'s variant that [`CodecZenohValueEntryParts`] holds, its body in place.
// The arms hold bodies of different sizes in place, as the value's enum
// does, which a table reads by its layout.
#[allow(dead_code, clippy::large_enum_variant)]
#[repr(C, u8)]
#[derive(Debug, Clone)]
pub enum CodecZenohValueEntryPartsBody<'a> {
    CodecZenohExtUnit(super::codec_zenoh_ext_unit::CodecZenohExtUnitParts) = 0,
    CodecZenohExtZint(super::codec_zenoh_ext_zint::CodecZenohExtZintParts) = 1,
    CodecZenohValueZbuf(super::codec_zenoh_value_zbuf::CodecZenohValueZbufParts<'a>) = 2,
    /// The tag the grammar could not name, and the body it holds.
    Default { tag: CodecZenohValueEntryUnknownTag, body: super::codec_zenoh_ext_unit::CodecZenohExtUnitParts } = 3,
}

/// A value of `CodecZenohValueEntry` held in the types a caller already has, which the
/// encode alone reads (docs/adr/0180, D5): each list a slice of its
/// entries' parts within its bound, each body its own parts in place and
/// each byte string a run of slices. A consumer's value is read into it
/// by [`Self::of`], the one way it reaches the encode.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecZenohValueEntryParts<'a> {
    /// The `header` field.
    pub header: u8,
    /// The arm of the variant this value holds.
    pub body: CodecZenohValueEntryPartsBody<'a>,
}

/// The fields of [`CodecZenohValueEntryParts`] beside the arm of the variant, in the same
/// types: what the entry of an arm is handed with that arm's body
/// (docs/adr/0171).
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecZenohValueEntryEnvelopeParts {
    /// The `header` field.
    pub header: u8,
}

impl<'a> ::sce_forge_runtime::__private::Form for CodecZenohValueEntryParts<'a> {}

impl ::sce_forge_runtime::__private::Form for CodecZenohValueEntryEnvelopeParts {}

impl<'a> CodecZenohValueEntryEnvelopeForm for CodecZenohValueEntryParts<'a> {
    fn header(&self) -> u8 {
        self.header
    }
}

impl<'a> CodecZenohValueEntryForm for CodecZenohValueEntryParts<'a> {
    fn body(&self) -> CodecZenohValueEntryVariantForm<'_, impl super::codec_zenoh_ext_unit::CodecZenohExtUnitForm, impl super::codec_zenoh_ext_zint::CodecZenohExtZintForm, impl super::codec_zenoh_value_zbuf::CodecZenohValueZbufForm, impl super::codec_zenoh_ext_unit::CodecZenohExtUnitForm> {
        match &self.body {
            CodecZenohValueEntryPartsBody::CodecZenohExtUnit(_b) => CodecZenohValueEntryVariantForm::CodecZenohExtUnit(_b),
            CodecZenohValueEntryPartsBody::CodecZenohExtZint(_b) => CodecZenohValueEntryVariantForm::CodecZenohExtZint(_b),
            CodecZenohValueEntryPartsBody::CodecZenohValueZbuf(_b) => CodecZenohValueEntryVariantForm::CodecZenohValueZbuf(_b),
            CodecZenohValueEntryPartsBody::Default { tag, body } => CodecZenohValueEntryVariantForm::Default { tag: *tag, body },
        }
    }
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecZenohValueEntryOverrides) -> Result<(), K::Error> {
        CodecZenohValueEntryWire::write_printed_in(self, w, over)
    }
}

impl CodecZenohValueEntryEnvelopeForm for CodecZenohValueEntryEnvelopeParts {
    fn header(&self) -> u8 {
        self.header
    }
}

#[allow(dead_code)]
impl<'a> CodecZenohValueEntryParts<'a> {
    /// The parts of what `src` says, each accessor of [`CodecZenohValueEntrySource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecZenohValueEntrySource + ?Sized>(src: &'a S) -> Self {
        Self {
            header: src.header(),
            body: src.body(),
        }
    }

    /// Encode the parts into the caller-owned sink: the bytes the codec's
    /// `encode` writes for the value they hold, by the form the build gives
    /// the codec.
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecZenohValueEntryWire::encode_form(self, w)
    }
}

#[allow(dead_code)]
impl CodecZenohValueEntryEnvelopeParts {
    /// The parts of what `src` says, each accessor of [`CodecZenohValueEntryEnvelopeSource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecZenohValueEntryEnvelopeSource + ?Sized>(src: &S) -> Self {
        Self {
            header: src.header(),
        }
    }
}

impl<S: CodecZenohValueEntryWrite> ::sce_forge_runtime::__private::Form for CodecZenohValueEntryOwned<S> {}

impl<S: CodecZenohValueEntryWrite> CodecZenohValueEntryEnvelopeForm for CodecZenohValueEntryOwned<S> {
    fn header(&self) -> u8 {
        self.header
    }
}

impl<S: CodecZenohValueEntryWrite> CodecZenohValueEntryForm for CodecZenohValueEntryOwned<S> {
    fn body(&self) -> CodecZenohValueEntryVariantForm<'_, impl super::codec_zenoh_ext_unit::CodecZenohExtUnitForm, impl super::codec_zenoh_ext_zint::CodecZenohExtZintForm, impl super::codec_zenoh_value_zbuf::CodecZenohValueZbufForm, impl super::codec_zenoh_ext_unit::CodecZenohExtUnitForm> {
        match &self.body {
            CodecZenohValueEntryOwnedVariant::CodecZenohExtUnit(_b) => CodecZenohValueEntryVariantForm::CodecZenohExtUnit(_b),
            CodecZenohValueEntryOwnedVariant::CodecZenohExtZint(_b) => CodecZenohValueEntryVariantForm::CodecZenohExtZint(_b),
            CodecZenohValueEntryOwnedVariant::CodecZenohValueZbuf(_b) => CodecZenohValueEntryVariantForm::CodecZenohValueZbuf(_b),
            CodecZenohValueEntryOwnedVariant::Default { tag, body } => CodecZenohValueEntryVariantForm::Default { tag: *tag, body },
        }
    }
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecZenohValueEntryOverrides) -> Result<(), K::Error> {
        CodecZenohValueEntryWire::write_printed_in(self, w, over)
    }
}

impl<'a> ::sce_forge_runtime::__private::Form for CodecZenohValueEntryView<'a> {}

impl<'a> CodecZenohValueEntryEnvelopeForm for CodecZenohValueEntryView<'a> {
    fn header(&self) -> u8 {
        self.header
    }
}

impl<'a> CodecZenohValueEntryForm for CodecZenohValueEntryView<'a> {
    fn body(&self) -> CodecZenohValueEntryVariantForm<'_, impl super::codec_zenoh_ext_unit::CodecZenohExtUnitForm, impl super::codec_zenoh_ext_zint::CodecZenohExtZintForm, impl super::codec_zenoh_value_zbuf::CodecZenohValueZbufForm, impl super::codec_zenoh_ext_unit::CodecZenohExtUnitForm> {
        match &self.body {
            CodecZenohValueEntryViewVariant::CodecZenohExtUnit(_b) => CodecZenohValueEntryVariantForm::CodecZenohExtUnit(_b),
            CodecZenohValueEntryViewVariant::CodecZenohExtZint(_b) => CodecZenohValueEntryVariantForm::CodecZenohExtZint(_b),
            CodecZenohValueEntryViewVariant::CodecZenohValueZbuf(_b) => CodecZenohValueEntryVariantForm::CodecZenohValueZbuf(_b),
            CodecZenohValueEntryViewVariant::Default { tag, body } => CodecZenohValueEntryVariantForm::Default { tag: *tag, body },
        }
    }
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecZenohValueEntryOverrides) -> Result<(), K::Error> {
        CodecZenohValueEntryWire::write_printed_in(self, w, over)
    }
}

/// The codec `CodecZenohValueEntry` itself: what writes a form of its value (its value,
/// its view or its parts, [`CodecZenohValueEntryParts`]), holding no value and naming no
/// storage profile. A parent and every form write through it, so a
/// profile that cannot hold some field is never asked for here
/// (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecZenohValueEntryWire;

#[allow(dead_code)]
impl CodecZenohValueEntryWire {
    /// Encode the value `src` holds into the caller-owned sink: the bytes
    /// `CodecZenohValueEntry::encode` writes for it. A length, a count or a gate flag is
    /// computed from what
    /// `src` holds. Every value `src` can hold has a frame, so the
    /// only error is the sink's (docs/adr/0065).
    pub fn encode_form<S: CodecZenohValueEntryForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed(src, w)
    }

    /// The flag-input `after_shm` that `src` says: the input the arm it holds says, and `None` from an arm that does not read it.
    /// A parent hands the decode this bit and derives it from here for the
    /// encode.
    pub fn input_after_shm<S: CodecZenohValueEntryForm + ?Sized>(src: &S) -> Option<bool> {
        match CodecZenohValueEntryForm::body(src) { CodecZenohValueEntryVariantForm::CodecZenohValueZbuf(_b) => Some(super::codec_zenoh_value_zbuf::CodecZenohValueZbufWire::input_after_shm(_b)), _ => None, }
    }

    /// The tag of the arm `src` holds ([`CodecZenohValueEntryVariantForm::tag`]).
    pub fn tag_of<S: CodecZenohValueEntryForm + ?Sized>(src: &S) -> u8 {
        src.body().tag()
    }

    /// [`Self::encode_form`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_printed<S: CodecZenohValueEntryForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed_in(src, w, &CodecZenohValueEntryOverrides::default())
    }

    /// [`Self::write_printed`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_printed_in<S: CodecZenohValueEntryForm + ?Sized, K: SceSink>(src: &S, w: &mut K, over: &CodecZenohValueEntryOverrides) -> Result<(), K::Error> {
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
            CodecZenohValueEntryVariantForm::CodecZenohExtUnit(_b) => super::codec_zenoh_ext_unit::CodecZenohExtUnitForm::write_form(_b, w)?,
            CodecZenohValueEntryVariantForm::CodecZenohExtZint(_b) => super::codec_zenoh_ext_zint::CodecZenohExtZintForm::write_form(_b, w)?,
            CodecZenohValueEntryVariantForm::CodecZenohValueZbuf(_b) => super::codec_zenoh_value_zbuf::CodecZenohValueZbufForm::write_form(_b, w)?,
            CodecZenohValueEntryVariantForm::Default { body: _b, .. } => super::codec_zenoh_ext_unit::CodecZenohExtUnitForm::write_form(_b, w)?,
        }
        Ok(())
    }

    /// The bytes [`Self::encode_form`] writes for `src`, found without
    /// writing them: the sum of the widths of its fields, each codec it
    /// holds by its own `size_of` (docs/adr/0200).
    #[inline]
    pub fn size_of<S: CodecZenohValueEntryForm + ?Sized>(src: &S) -> usize {
        Self::size_of_in(src, &CodecZenohValueEntryOverrides::default())
    }

    /// [`Self::size_of`] with the flags a parent sets in place of the
    /// ones `src` holds, the size of `write_printed_in`.
    #[allow(unused_variables, unused_assignments)]
    pub fn size_of_in<S: CodecZenohValueEntryForm + ?Sized>(src: &S, over: &CodecZenohValueEntryOverrides) -> usize {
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
            CodecZenohValueEntryVariantForm::CodecZenohExtUnit(_b) => super::codec_zenoh_ext_unit::CodecZenohExtUnitWire::size_of(_b),
            CodecZenohValueEntryVariantForm::CodecZenohExtZint(_b) => super::codec_zenoh_ext_zint::CodecZenohExtZintWire::size_of(_b),
            CodecZenohValueEntryVariantForm::CodecZenohValueZbuf(_b) => super::codec_zenoh_value_zbuf::CodecZenohValueZbufWire::size_of(_b),
            CodecZenohValueEntryVariantForm::Default { body: _b, .. } => super::codec_zenoh_ext_unit::CodecZenohExtUnitWire::size_of(_b),
        };
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecZenohValueEntryPartsBody::CodecZenohExtUnit`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_ext_unit<K: SceSink>(src: &CodecZenohValueEntryEnvelopeParts, body: &super::codec_zenoh_ext_unit::CodecZenohExtUnitParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_ext_unit(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_ext_unit`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_ext_unit<K: SceSink>(src: &CodecZenohValueEntryEnvelopeParts, body: &super::codec_zenoh_ext_unit::CodecZenohExtUnitParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_ext_unit_in(src, body, w, &CodecZenohValueEntryOverrides::default())
    }

    /// [`Self::write_codec_zenoh_ext_unit`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_zenoh_ext_unit_in<K: SceSink>(src: &CodecZenohValueEntryEnvelopeParts, body: &super::codec_zenoh_ext_unit::CodecZenohExtUnitParts, w: &mut K, over: &CodecZenohValueEntryOverrides) -> Result<(), K::Error> {
        let _d_header_enc: u8 = 0;
        let mut _c_header: u8 = (src.header() & !0x60) | (_d_header_enc << 5);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x10) | (u8::from(_o) << 4);
        }
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        w.write_u8(_c_header)?;
        super::codec_zenoh_ext_unit::CodecZenohExtUnitForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_ext_unit`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_ext_unit(src: &CodecZenohValueEntryEnvelopeParts, body: &super::codec_zenoh_ext_unit::CodecZenohExtUnitParts) -> usize {
        let over = &CodecZenohValueEntryOverrides::default();
        let mut _n: usize = 0;
        let _d_header_enc: u8 = 0;
        let mut _c_header: u8 = (src.header() & !0x60) | (_d_header_enc << 5);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x10) | (u8::from(_o) << 4);
        }
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        _n += 1;
        _n += super::codec_zenoh_ext_unit::CodecZenohExtUnitWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecZenohValueEntryPartsBody::CodecZenohExtZint`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_ext_zint<K: SceSink>(src: &CodecZenohValueEntryEnvelopeParts, body: &super::codec_zenoh_ext_zint::CodecZenohExtZintParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_ext_zint(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_ext_zint`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_ext_zint<K: SceSink>(src: &CodecZenohValueEntryEnvelopeParts, body: &super::codec_zenoh_ext_zint::CodecZenohExtZintParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_ext_zint_in(src, body, w, &CodecZenohValueEntryOverrides::default())
    }

    /// [`Self::write_codec_zenoh_ext_zint`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_zenoh_ext_zint_in<K: SceSink>(src: &CodecZenohValueEntryEnvelopeParts, body: &super::codec_zenoh_ext_zint::CodecZenohExtZintParts, w: &mut K, over: &CodecZenohValueEntryOverrides) -> Result<(), K::Error> {
        let _d_header_enc: u8 = 1;
        let mut _c_header: u8 = (src.header() & !0x60) | (_d_header_enc << 5);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x10) | (u8::from(_o) << 4);
        }
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        w.write_u8(_c_header)?;
        super::codec_zenoh_ext_zint::CodecZenohExtZintForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_ext_zint`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_ext_zint(src: &CodecZenohValueEntryEnvelopeParts, body: &super::codec_zenoh_ext_zint::CodecZenohExtZintParts) -> usize {
        let over = &CodecZenohValueEntryOverrides::default();
        let mut _n: usize = 0;
        let _d_header_enc: u8 = 1;
        let mut _c_header: u8 = (src.header() & !0x60) | (_d_header_enc << 5);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x10) | (u8::from(_o) << 4);
        }
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        _n += 1;
        _n += super::codec_zenoh_ext_zint::CodecZenohExtZintWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecZenohValueEntryPartsBody::CodecZenohValueZbuf`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_value_zbuf<K: SceSink>(src: &CodecZenohValueEntryEnvelopeParts, body: &super::codec_zenoh_value_zbuf::CodecZenohValueZbufParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_value_zbuf(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_value_zbuf`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_value_zbuf<K: SceSink>(src: &CodecZenohValueEntryEnvelopeParts, body: &super::codec_zenoh_value_zbuf::CodecZenohValueZbufParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_value_zbuf_in(src, body, w, &CodecZenohValueEntryOverrides::default())
    }

    /// [`Self::write_codec_zenoh_value_zbuf`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_zenoh_value_zbuf_in<K: SceSink>(src: &CodecZenohValueEntryEnvelopeParts, body: &super::codec_zenoh_value_zbuf::CodecZenohValueZbufParts<'_>, w: &mut K, over: &CodecZenohValueEntryOverrides) -> Result<(), K::Error> {
        let _d_header_enc: u8 = 2;
        let mut _c_header: u8 = (src.header() & !0x60) | (_d_header_enc << 5);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x10) | (u8::from(_o) << 4);
        }
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        w.write_u8(_c_header)?;
        super::codec_zenoh_value_zbuf::CodecZenohValueZbufForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_value_zbuf`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_value_zbuf(src: &CodecZenohValueEntryEnvelopeParts, body: &super::codec_zenoh_value_zbuf::CodecZenohValueZbufParts<'_>) -> usize {
        let over = &CodecZenohValueEntryOverrides::default();
        let mut _n: usize = 0;
        let _d_header_enc: u8 = 2;
        let mut _c_header: u8 = (src.header() & !0x60) | (_d_header_enc << 5);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x10) | (u8::from(_o) << 4);
        }
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        _n += 1;
        _n += super::codec_zenoh_value_zbuf::CodecZenohValueZbufWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the default arm, whose tag is `tag`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_default<K: SceSink>(src: &CodecZenohValueEntryEnvelopeParts, tag: CodecZenohValueEntryUnknownTag, body: &super::codec_zenoh_ext_unit::CodecZenohExtUnitParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_default(src, tag, body, w)
    }

    /// [`Self::encode_default`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_default<K: SceSink>(src: &CodecZenohValueEntryEnvelopeParts, tag: CodecZenohValueEntryUnknownTag, body: &super::codec_zenoh_ext_unit::CodecZenohExtUnitParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_default_in(src, tag, body, w, &CodecZenohValueEntryOverrides::default())
    }

    /// [`Self::write_default`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_default_in<K: SceSink>(src: &CodecZenohValueEntryEnvelopeParts, tag: CodecZenohValueEntryUnknownTag, body: &super::codec_zenoh_ext_unit::CodecZenohExtUnitParts, w: &mut K, over: &CodecZenohValueEntryOverrides) -> Result<(), K::Error> {
        let _d_header_enc: u8 = tag.get();
        let mut _c_header: u8 = (src.header() & !0x60) | (_d_header_enc << 5);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x10) | (u8::from(_o) << 4);
        }
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        w.write_u8(_c_header)?;
        super::codec_zenoh_ext_unit::CodecZenohExtUnitForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_default`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_default(src: &CodecZenohValueEntryEnvelopeParts, tag: CodecZenohValueEntryUnknownTag, body: &super::codec_zenoh_ext_unit::CodecZenohExtUnitParts) -> usize {
        let over = &CodecZenohValueEntryOverrides::default();
        let mut _n: usize = 0;
        let _d_header_enc: u8 = tag.get();
        let mut _c_header: u8 = (src.header() & !0x60) | (_d_header_enc << 5);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x10) | (u8::from(_o) << 4);
        }
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        _n += 1;
        _n += super::codec_zenoh_ext_unit::CodecZenohExtUnitWire::size_of(body);
        _n
    }
}

impl<S: CodecZenohValueEntryForm + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S> for CodecZenohValueEntryWire {
    type Error<E> = E;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> where CodecError: From<K::Error> {
        <S as CodecZenohValueEntryForm>::write_form(src, w)
    }

    #[inline]
    fn size(src: &S) -> Result<usize, Self::Error<::core::convert::Infallible>> {
        Ok(Self::size_of(src))
    }
}

#[allow(dead_code)]
impl CodecZenohValueEntryWire {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: CodecZenohValueEntryForm + ?Sized>(src: &S) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: CodecZenohValueEntryForm + ?Sized>(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        <S as CodecZenohValueEntryForm>::write_form(src, &mut sink)?;
        Ok(sink.position())
    }
}


// ── View (ADR 0049) ──────────────────────────────────────────────────
/// What a read of `CodecZenohValueEntryView` asks of the hook it shows each chain entry to
/// (docs/adr/0171): a `ChainHook` of the entry of every chain the read reaches, this
/// codec's and those of every codec it reads. Every type that is all of them is one,
/// `()` among them. The view's table shows each entry it reads to the `ChainHook` of
/// the entry's type, which the trait answers (docs/adr/0180, D4).
#[allow(dead_code)]
pub trait CodecZenohValueEntryHook<'f>: super::codec_zenoh_ext_unit::CodecZenohExtUnitHook<'f> + super::codec_zenoh_ext_zint::CodecZenohExtZintHook<'f> + super::codec_zenoh_value_zbuf::CodecZenohValueZbufHook<'f> {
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
        if let Some(admits) = <Self as super::codec_zenoh_value_zbuf::CodecZenohValueZbufHook<'f>>::table_admits(self, entry) {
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
        if let Some(shown) = <Self as super::codec_zenoh_value_zbuf::CodecZenohValueZbufHook<'f>>::show_table_entry(self, site, bytes, entry) {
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
        if let Some(set) = <Self as super::codec_zenoh_value_zbuf::CodecZenohValueZbufHook<'f>>::table_admission(self, entry, site) {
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
            || <Self as super::codec_zenoh_value_zbuf::CodecZenohValueZbufHook<'f>>::table_refused(self, entry, site, refused)
    }
}

impl<'f, H: ?Sized> CodecZenohValueEntryHook<'f> for H where H: super::codec_zenoh_ext_unit::CodecZenohExtUnitHook<'f> + super::codec_zenoh_ext_zint::CodecZenohExtZintHook<'f> + super::codec_zenoh_value_zbuf::CodecZenohValueZbufHook<'f> {}

/// A `CodecZenohValueEntryHook` as the hook the table of `CodecZenohValueEntryView` shows each chain entry to
/// (docs/adr/0180, D4): each entry is shown to the `ChainHook` of its type, as the
/// printed read shows it, and judged by what its chain admits where that hook reads
/// as a participant.
#[allow(dead_code)]
pub struct CodecZenohValueEntryTableHook<'h, H: ?Sized>(pub &'h mut H);

impl<'f, H: ?Sized + CodecZenohValueEntryHook<'f>> ::sce_forge_runtime::table::TableHook<'f> for CodecZenohValueEntryTableHook<'_, H> {
    fn admits(&self, entry: &'static ::sce_forge_runtime::table::TableKey) -> bool {
        <H as CodecZenohValueEntryHook<'f>>::table_admits(self.0, entry).unwrap_or(true)
    }

    fn entry(
        &mut self,
        site: ::sce_forge_runtime::codec::ChainSite,
        bytes: &'f [u8],
        entry: ::sce_forge_runtime::table::ShownEntry<'_, 'f>,
    ) -> Result<(), ::sce_forge_runtime::codec::EntryRefused> {
        <H as CodecZenohValueEntryHook<'f>>::show_table_entry(self.0, site, bytes, entry).unwrap_or(Ok(()))
    }

    fn admission(
        &self,
        entry: &'static ::sce_forge_runtime::table::TableKey,
        site: ::sce_forge_runtime::codec::ChainSite,
    ) -> &'static ::sce_forge_runtime::codec::AdmissionSet {
        <H as CodecZenohValueEntryHook<'f>>::table_admission(self.0, entry, site)
            .unwrap_or(&::sce_forge_runtime::codec::AdmissionSet::DOCUMENT)
    }

    fn refused(
        &mut self,
        entry: &'static ::sce_forge_runtime::table::TableKey,
        site: ::sce_forge_runtime::codec::ChainSite,
        refused: ::sce_forge_runtime::codec::RefusedEntry,
    ) {
        <H as CodecZenohValueEntryHook<'f>>::table_refused(self.0, entry, site, refused);
    }
}

/// How a list of `CodecZenohValueEntry` reads its entries when it carries nothing from one
/// entry to the next: one walk for every such list of every codec.
#[allow(dead_code)]
pub struct CodecZenohValueEntryWalk;

impl ::sce_forge_runtime::codec::ListWalk<1> for CodecZenohValueEntryWalk {
    type Entry<'b> = CodecZenohValueEntryView<'b>;

    #[inline(always)]
    fn read<'b>(_r: &mut SceReader<'b>, _a: &[u8; 1]) -> Self::Entry<'b> {
        CodecZenohValueEntryView::read_with(_r, _a[0], &mut ())
    }

    fn advance(_e: &Self::Entry<'_>, _s: &mut [u8; 1]) {  }
}

impl<'f, H: CodecZenohValueEntryHook<'f>> ::sce_forge_runtime::codec::ListWalkWith<'f, H, 1> for CodecZenohValueEntryWalk {
    #[inline(always)]
    fn read_with(_r: &mut SceReader<'f>, _a: &[u8; 1], _h: &mut H) -> Self::Entry<'f> {
        CodecZenohValueEntryView::read_with(_r, _a[0], _h)
    }
}

/// The number each carrier of `CodecZenohValueEntry` holds, by its place among its
/// fields: what the scan of a chain of it reads its rule's ranges off
/// (docs/adr/0173).
impl<'a> ::sce_forge_runtime::codec::EntryCarriers for CodecZenohValueEntryView<'a> {
    #[inline]
    fn carrier(&self, field: u8) -> u64 {
        match field {
            0 => u64::from(self.header),
            _ => 0,
        }
    }
}
// `CodecZenohValueEntryView` is what a decode of `CodecZenohValueEntry` learned, not a
// copy of what the wire repeated: a scalar, a string or a bytes field is held
// as `CodecZenohValueEntry` holds it, an embedded body or a variant arm as its
// own view, and a bounded list as the frame it was read from, how many entries
// it holds and what a walk needs to read them again (`ListView`). Its size
// depends on the number of fields and not on any `sce:max-count`, so moving
// one copies a few words however long its lists may be. `decode` refuses the
// frames `CodecZenohValueEntry::decode` refuses, with the same error: the entries
// are decoded once to check them, and a walk afterwards cannot fail.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq)]
pub enum CodecZenohValueEntryViewVariant<'a> {
    CodecZenohExtUnit(CodecZenohExtUnitView),
    CodecZenohExtZint(CodecZenohExtZintView),
    CodecZenohValueZbuf(CodecZenohValueZbufView<'a>),
    Default {
        tag: CodecZenohValueEntryUnknownTag,
        body: CodecZenohExtUnitView,
    },
}

impl<'a> Default for CodecZenohValueEntryViewVariant<'a> {
    fn default() -> Self {
        Self::CodecZenohExtUnit(CodecZenohExtUnitView::default())
    }
}

#[allow(dead_code)]
#[repr(C)]
#[derive(Default, Debug, Clone, PartialEq)]
pub struct CodecZenohValueEntryView<'a> {
    pub header: u8,
    pub body: CodecZenohValueEntryViewVariant<'a>,
}

#[allow(dead_code)]
impl<'a> CodecZenohValueEntryView<'a> {
    /// A view with every field at its own type's [`Default`]: the destination
    /// [`Self::decode_into`] fills.
    pub fn new() -> Self {
        Self::default()
    }

    /// Decode the next frame from `cursor`: the bytes, the bounds and the
    /// errors of [`CodecZenohValueEntryIn::decode`], held as a view. On success the
    /// cursor advances past the consumed bytes; on a refusal it does not move.
    /// The view is the value its read builds, answered as it is: no default of
    /// it is made first and copied over (docs/adr/0137).
    pub fn decode(cursor: &mut SceCursor<'a>, after_shm: u8) -> Result<Self, CodecError> {
        cursor.read_frame(|cursor| Self::read(cursor, after_shm))
    }

    /// [`Self::decode`] into a destination the caller owns, read where it
    /// stands ([`Self::read_into`]): no view is built elsewhere and copied in
    /// (docs/adr/0227). On `Err`, `_out` holds what the reads made of the
    /// frame and is not to be read.
    pub fn decode_into(cursor: &mut SceCursor<'a>, _out: &mut Self, after_shm: u8) -> Result<(), CodecError> {
        cursor.read_frame(|cursor| Self::read_into(cursor, _out, after_shm))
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
    pub fn read(cursor: &mut SceReader<'a>, after_shm: u8) -> Self {
        let _hook = &mut ();
        // Declared-but-unconsumed flag inputs: defensive suppress per declared
        // `<sce:flag-input>` so codecs that haven't (yet) consumed an
        // input via `present-if` compile cleanly. The validator enforces
        // declaration; consumption is a per-codec design choice.
        let _ = after_shm;
        // Decode fixed prefix (RFC §synth-5-B variant primitive: fields
        // sit before the variant suffix on the wire).
        let raw = cursor.take_array::<1>();
        let header = raw[0];
        // Dispatch on the tag field; each arm reads its body's view as a value
        // from the reader and is made of it once, so no arm is installed
        // holding a default body before its body is read (docs/adr/0128). The
        // default arm (when declared) carries the runtime tag value so encode
        // can round-trip it back onto the wire.
        let body = match (header >> 5) & 0x03 {
            0u8 => CodecZenohValueEntryViewVariant::CodecZenohExtUnit(CodecZenohExtUnitView::read_with(cursor, _hook)),
            1u8 => CodecZenohValueEntryViewVariant::CodecZenohExtZint(CodecZenohExtZintView::read_with(cursor, _hook)),
            2u8 => CodecZenohValueEntryViewVariant::CodecZenohValueZbuf(CodecZenohValueZbufView::read_with(cursor, after_shm, _hook)),
            other => CodecZenohValueEntryViewVariant::Default {
                tag: CodecZenohValueEntryUnknownTag(other),
                body: CodecZenohExtUnitView::read_with(cursor, _hook),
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
    pub fn read_with<H: CodecZenohValueEntryHook<'a>>(cursor: &mut SceReader<'a>, after_shm: u8, _hook: &mut H) -> Self {
        Self::read(cursor, after_shm)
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
    pub fn read_into(cursor: &mut SceReader<'a>, _out: &mut Self, after_shm: u8) {
        let _hook = &mut ();
        // Declared-but-unconsumed flag inputs: defensive suppress per declared
        // `<sce:flag-input>` so codecs that haven't (yet) consumed an
        // input via `present-if` compile cleanly. The validator enforces
        // declaration; consumption is a per-codec design choice.
        let _ = after_shm;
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
        match (header >> 5) & 0x03 {
            0u8 => {
                if let CodecZenohValueEntryViewVariant::CodecZenohExtUnit(_b) = &mut _out.body {
                    CodecZenohExtUnitView::read_into_with(cursor, _b, _hook);
                } else {
                    _out.body = CodecZenohValueEntryViewVariant::CodecZenohExtUnit(CodecZenohExtUnitView::read_with(cursor, _hook));
                }
            }
            1u8 => {
                if let CodecZenohValueEntryViewVariant::CodecZenohExtZint(_b) = &mut _out.body {
                    CodecZenohExtZintView::read_into_with(cursor, _b, _hook);
                } else {
                    _out.body = CodecZenohValueEntryViewVariant::CodecZenohExtZint(CodecZenohExtZintView::read_with(cursor, _hook));
                }
            }
            2u8 => {
                if let CodecZenohValueEntryViewVariant::CodecZenohValueZbuf(_b) = &mut _out.body {
                    CodecZenohValueZbufView::read_into_with(cursor, _b, after_shm, _hook);
                } else {
                    _out.body = CodecZenohValueEntryViewVariant::CodecZenohValueZbuf(CodecZenohValueZbufView::read_with(cursor, after_shm, _hook));
                }
            }
            other => {
                if let CodecZenohValueEntryViewVariant::Default { tag: _t, body: _b } = &mut _out.body {
                    *_t = CodecZenohValueEntryUnknownTag(other);
                    CodecZenohExtUnitView::read_into_with(cursor, _b, _hook);
                } else {
                    _out.body = CodecZenohValueEntryViewVariant::Default {
                        tag: CodecZenohValueEntryUnknownTag(other),
                        body: CodecZenohExtUnitView::read_with(cursor, _hook),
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
    pub fn read_into_with<H: CodecZenohValueEntryHook<'a>>(cursor: &mut SceReader<'a>, _out: &mut Self, after_shm: u8, _hook: &mut H) {
        Self::read_into(cursor, _out, after_shm);
    }

    /// [`Self::decode_into`] with each chain entry shown to `hook`
    /// ([`Self::read_into_with`]), read where `_out` stands
    /// (docs/adr/0227); the frame's verdict is the first refusal, the hook's
    /// among them.
    pub fn decode_with<H: CodecZenohValueEntryHook<'a>>(cursor: &mut SceCursor<'a>, _out: &mut Self, after_shm: u8, hook: &mut H) -> Result<(), CodecError> {
        cursor.read_frame(|cursor| Self::read_into_with(cursor, _out, after_shm, hook))
    }

    /// Fill `_out`, the builder form [`CodecZenohValueEntryIn`] a sender fills and
    /// encodes, with what this view says: every field, each embedded body, the
    /// variant arm, and each list entry as the walk yields it, built in the
    /// destination where it will live. Fails only where the destination cannot
    /// hold it, which a destination of the same declared bounds does.
    // The name every view's method has (ADR 0049), which borrows because a
    // view is read, not consumed. Clippy leaves an exported method's name
    // alone; a crate that includes this module privately is asked to rename
    // it, and the one name is what lets a codec reach every view it holds.
    #[allow(clippy::wrong_self_convention)]
    pub fn into_builder<D>(&self, _out: &mut CodecZenohValueEntryIn<::sce_forge_runtime::codec::Lent<'a, D>>) -> Result<(), CodecError> where D: CodecZenohValueEntryLentStorage {
        _out.header = self.header;
        match &self.body {
            CodecZenohValueEntryViewVariant::CodecZenohExtUnit(_b) => {
                _out.body = CodecZenohValueEntryVariantIn::CodecZenohExtUnit(Default::default());
                if let CodecZenohValueEntryVariantIn::CodecZenohExtUnit(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecZenohValueEntryViewVariant::CodecZenohExtZint(_b) => {
                _out.body = CodecZenohValueEntryVariantIn::CodecZenohExtZint(Default::default());
                if let CodecZenohValueEntryVariantIn::CodecZenohExtZint(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecZenohValueEntryViewVariant::CodecZenohValueZbuf(_b) => {
                _out.body = CodecZenohValueEntryVariantIn::CodecZenohValueZbuf(Default::default());
                if let CodecZenohValueEntryVariantIn::CodecZenohValueZbuf(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecZenohValueEntryViewVariant::Default { tag, body } => {
                _out.body = CodecZenohValueEntryVariantIn::Default {
                    tag: *tag,
                    body: Default::default(),
                };
                if let CodecZenohValueEntryVariantIn::Default { body: _o, .. } = &mut _out.body {
                    body.into_builder(_o)?;
                }
            }
        }
        Ok(())
    }


    /// Encode what this view says into the caller-owned sink: the bytes
    /// [`CodecZenohValueEntryIn::encode`] writes for the value [`Self::into_builder`]
    /// fills, written straight from the view, walking each list, without the
    /// builder. It writes the canonical wire, not the frame the view was decoded
    /// from, so a frame `decode` accepted in a form that is not canonical is
    /// not passed on as it came.
    pub fn encode<S: SceSink>(&self, w: &mut S) -> Result<(), S::Error> {
        CodecZenohValueEntryWire::encode_form(self, w)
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
// `CodecZenohValueEntry<'a>` above is a zero-copy view borrowing the decode
// buffer. Consumers that persist a decoded value beyond the buffer's
// lifetime — including the self-contained bounded-collection that stores
// elements by value — call `.try_into_owned()` for this lifetime-free
// `CodecZenohValueEntryOwned`. The rkyv-style Archived(borrowed) ↔ native
// (owned) split, both generated from the one SCXML source (SSOT).
//
// The owned form is parameterised by a storage profile rather than fixed at
// build-configuration time: `CodecZenohValueEntryOwned<Heap>` holds growable
// containers with the declared capacities advisory, `CodecZenohValueEntryOwned<Inline>`
// holds every field inline at its declared capacity and never allocates, and
// both exist in the same binary. `CodecZenohValueEntryOwned` alone is the build's
// default profile. Because the non-allocating profile is a *type*, this mirror
// carries no `alloc` gate at all — a list- or embed-bearing codec has an owned
// form on the heap-free tier too, and a heap-capable consumer can still pin a
// value to storage that is guaranteed not to allocate.
//
// `try_into_owned` is the fallible direction (one `?` per profile: on the
// growable profile the copy cannot fail, on the inline profile it enforces
// each declared bound); `try_as_borrowed` re-borrows any profile back
// into the single borrowed view that owns `encode`; `transcode_in` moves a
// value between profiles as a checked projection rather than a re-decode.
//
// Decoding picks the profile from the call (`try_into_owned_in::<Inline>()`).
// Hand-assembling one instead names it on the value or its binding —
// `let v: CodecZenohValueEntryOwned = CodecZenohValueEntryOwned { .. };`
// — because the fields reach the profile through its associated container
// types, which cannot be run backwards to recover the profile from a value.
// Naming it once is also what lets each field's container infer, so no call
// site repeats a capacity. A capacity is not in this file at all except as
// what `Inline` holds: a deployment answers for the same tags from its own.

#[allow(dead_code)]
impl<'a, D> CodecZenohValueEntryVariantIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecZenohValueEntryLentStorage {
    /// Deep-copy this borrowed variant body into its owned mirror at the
    /// given storage profile. Fallible because a borrowed arm body's own
    /// projection re-checks its declared capacities (the same bounds decode
    /// enforces) — on the growable profile no check can fire.
    pub fn try_into_owned_in<S: CodecZenohValueEntryFrom<'a>>(self) -> Result<CodecZenohValueEntryOwnedVariant<S>, CodecError> {
        Ok(match self {
            Self::CodecZenohExtUnit(_b) => CodecZenohValueEntryOwnedVariant::CodecZenohExtUnit(_b),
            Self::CodecZenohExtZint(_b) => CodecZenohValueEntryOwnedVariant::CodecZenohExtZint(_b),
            Self::CodecZenohValueZbuf(_b) => CodecZenohValueEntryOwnedVariant::CodecZenohValueZbuf(_b.try_into_owned_in::<S>()?),
            Self::Default { tag, body } => CodecZenohValueEntryOwnedVariant::Default { tag, body },
        })
    }
}

#[allow(dead_code)]
impl<S: CodecZenohValueEntryStorage> CodecZenohValueEntryOwnedVariant<S> {
    /// Re-borrow this owned variant body back into its borrowed mirror —
    /// the inverse of the projection above. Reuses the borrowed view's
    /// single `encode`; the owned form deliberately carries no encode of
    /// its own.
    pub fn try_as_borrowed(&self) -> Result<CodecZenohValueEntryVariantIn<::sce_forge_runtime::codec::Lent<'_, S>>, CodecError> {
        let mut _out = Default::default();
        self.try_as_borrowed_into(&mut _out)?;
        Ok(_out)
    }

    /// [`Self::try_as_borrowed`] into a destination the caller
    /// owns: the active arm is installed in `_out` holding its body's default
    /// and that body is projected where it sits, so the arm body is never
    /// returned up through the variant wrapper.
    ///
    /// A bounded list moves by copying its whole declared capacity, so a
    /// projection that returns one copies the declared maximum at every layer
    /// it passes through. A caller on a path where that shows projects into a
    /// destination it owns. On `Err`, `_out` holds what was projected so far.
    pub fn try_as_borrowed_into<'o>(&'o self, _out: &mut CodecZenohValueEntryVariantIn<::sce_forge_runtime::codec::Lent<'o, S>>) -> Result<(), CodecError> {
        match self {
            CodecZenohValueEntryOwnedVariant::CodecZenohExtUnit(_b) => {
                *_out = CodecZenohValueEntryVariantIn::CodecZenohExtUnit(Default::default());
                if let CodecZenohValueEntryVariantIn::CodecZenohExtUnit(_o) = _out {
                    *_o = _b.clone();
                }
            }
            CodecZenohValueEntryOwnedVariant::CodecZenohExtZint(_b) => {
                *_out = CodecZenohValueEntryVariantIn::CodecZenohExtZint(Default::default());
                if let CodecZenohValueEntryVariantIn::CodecZenohExtZint(_o) = _out {
                    *_o = _b.clone();
                }
            }
            CodecZenohValueEntryOwnedVariant::CodecZenohValueZbuf(_b) => {
                *_out = CodecZenohValueEntryVariantIn::CodecZenohValueZbuf(Default::default());
                if let CodecZenohValueEntryVariantIn::CodecZenohValueZbuf(_o) = _out {
                    _b.try_as_borrowed_into(_o)?;
                }
            }
            CodecZenohValueEntryOwnedVariant::Default { tag, body } => {
                *_out = CodecZenohValueEntryVariantIn::Default { tag: *tag, body: Default::default() };
                if let CodecZenohValueEntryVariantIn::Default { body: _o, .. } = _out {
                    *_o = body.clone();
                }
            }
        }
        Ok(())
    }
}

// The lent value at any profile `D` that holds its lists: what a decode of a
// frame gives where bytes and text borrow it, `CodecZenohValueEntry<'a>` being it
// at `Inline` (docs/adr/0077 §7).
#[allow(dead_code)]
impl<'a, D> CodecZenohValueEntryIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecZenohValueEntryLentStorage {
    /// Deep-copy this borrowed zero-copy view into an owned, lifetime-free
    /// [`CodecZenohValueEntryOwned`] held in the given storage profile. Call at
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
    pub fn try_into_owned_in<S: CodecZenohValueEntryFrom<'a>>(self) -> Result<CodecZenohValueEntryOwned<S>, CodecError> {
        Ok(CodecZenohValueEntryOwned {
            header: self.header,
            body: self.body.try_into_owned_in::<S>()?,
        })
    }

    // No projection at the build's default profile: on the heap-free tier
    // that is `Inline`, which holds no field whose protocol states no bound
    // (docs/adr/0077 §7). Name the profile, `try_into_owned_in::<S>()`.
}

#[allow(dead_code)]
impl<S: CodecZenohValueEntryStorage> CodecZenohValueEntryOwned<S> {
    /// Re-borrow this owned value back into the zero-copy borrowed view —
    /// the inverse of `try_into_owned_in`. `encode` lives only on the
    /// borrowed view (the owned form is read-only), so an owned consumer
    /// reaches it via `try_as_borrowed` then `encode` / `encode_to_vec`.
    /// Each field is projected by reference — a cheap re-borrow, not a copy.
    /// Fallible: a bounded `<sce:repeat>` / `<sce:tlv-chain>` list holding
    /// more than its declared `N` raises `CodecError::TooManyElements` — the
    /// same bound decode enforces. Only a growable profile can hold such a
    /// list; on the inline profile the source is already within bounds.
    pub fn try_as_borrowed(&self) -> Result<CodecZenohValueEntryIn<::sce_forge_runtime::codec::Lent<'_, S>>, CodecError> {
        let mut _out = Default::default();
        self.try_as_borrowed_into(&mut _out)?;
        Ok(_out)
    }

    /// [`Self::try_as_borrowed`] into a destination the caller owns, each
    /// bounded list and embedded body projected in the field where it sits.
    ///
    /// A bounded list moves by copying its whole declared capacity, so a
    /// projection that returns one copies the declared maximum at every layer
    /// it passes through (the optional wrapper, the borrowed struct, the
    /// variant, the caller's binding), however few entries the list holds. A
    /// caller on a path where that shows projects into a destination it owns,
    /// then encodes from it. On `Err`, `_out` holds what was projected so far
    /// and is not to be read.
    pub fn try_as_borrowed_into<'o>(&'o self, _out: &mut CodecZenohValueEntryIn<::sce_forge_runtime::codec::Lent<'o, S>>) -> Result<(), CodecError> {
        _out.header = self.header;
        self.body.try_as_borrowed_into(&mut _out.body)?;
        Ok(())
    }

    /// Move this value to a different storage profile — growable to inline
    /// when handing it to a path that must not allocate, or inline to
    /// growable when it is leaving that path.
    ///
    /// A checked projection through the borrowed view, not a re-decode: the
    /// bytes are copied once and every destination capacity is enforced, so
    /// a value that cannot fit the target profile is rejected here rather
    /// than truncated.
    pub fn transcode_in<D: for<'x> CodecZenohValueEntryFrom<'x>>(&self) -> Result<CodecZenohValueEntryOwned<D>, CodecError> {
        self.try_as_borrowed()?.try_into_owned_in::<D>()
    }
}
