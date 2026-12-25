#![doc = "SCE-MAP: codec_walks_entry:12 :: _forge_body"]
// SCE-MAP: codec_walks_entry:12 :: _forge_body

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

use super::codec_walks_unit::CodecWalksUnit;
use super::codec_walks_count::CodecWalksCount;

use super::codec_walks_unit::CodecWalksUnitView;
use super::codec_walks_count::CodecWalksCountView;
use super::codec_walks_run::CodecWalksRunView;

/// A tag `CodecWalksEntry` names no arm for, which its default arm holds: a
/// value inside the 2 bits the tag is read from and outside
/// every arm's tag (docs/adr/0065 §6 R3). A default arm is written with the tag
/// it holds and read back as the default arm, so no tag it holds is refused.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct CodecWalksEntryUnknownTag(u8);

#[allow(dead_code)]
impl CodecWalksEntryUnknownTag {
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

impl ::sce_forge_runtime::codec::UnknownTag for CodecWalksEntryUnknownTag {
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
use super::codec_walks_run::CodecWalksRunOwned;
/// What `CodecWalksEntryIn` and the codecs it holds ask of a storage profile.
#[allow(dead_code)]
pub trait CodecWalksEntryStorage: ::core::fmt::Debug + Clone + PartialEq + super::codec_walks_run::CodecWalksRunStorage {}

impl<S: ::core::fmt::Debug + Clone + PartialEq + super::codec_walks_run::CodecWalksRunStorage> CodecWalksEntryStorage for S {}

/// What `CodecWalksEntryIn<Lent<'a, D>>` asks of the profile `D`: how it holds
/// the lists of `CodecWalksEntry` and of the codecs it holds, since the lent
/// form borrows every byte string and text from the frame (docs/adr/0077 §7).
#[allow(dead_code)]
pub trait CodecWalksEntryLentStorage: ::core::fmt::Debug + Clone + PartialEq + super::codec_walks_run::CodecWalksRunLentStorage {}

impl<D: ::core::fmt::Debug + Clone + PartialEq + super::codec_walks_run::CodecWalksRunLentStorage> CodecWalksEntryLentStorage for D {}

/// What a decode of a frame of the lifetime `'f` asks of a storage profile
/// beside CodecWalksEntryStorage: how it stores each field of that frame.
/// Where the build reads the value by its table, the profile also states
/// itself (CodecWalksEntryStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecWalksEntryFrom<'f>: CodecWalksEntryStorage + super::codec_walks_run::CodecWalksRunFrom<'f> {
    /// Read a `CodecWalksEntryIn` through `cursor` in the form the build
    /// gives it: by its table, or by its printed body.
    #[doc(hidden)]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecWalksEntryIn<Self>
    where
        Self: Sized;

    /// [`Self::read_by_form`] into `out`, which the read writes over.
    #[doc(hidden)]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecWalksEntryIn<Self>)
    where
        Self: Sized;
}

impl<'f, S: CodecWalksEntryStorage + super::codec_walks_run::CodecWalksRunFrom<'f>> CodecWalksEntryFrom<'f> for S {
    #[inline]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecWalksEntryIn<S> {
        CodecWalksEntryIn::<S>::read(cursor)
    }

    #[inline]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecWalksEntryIn<S>) {
        CodecWalksEntryIn::<S>::read_into(cursor, out);
    }
}

/// What a table of `CodecWalksEntryIn`, or of a codec it holds, asks of a
/// storage profile beside CodecWalksEntryStorage: that the profile and the
/// container of each field state their layouts (docs/adr/0180, D2). The impls
/// that read and write a value by its table ask it, and no public signature
/// does; the profile holds every codec its build keeps printed without it.
#[allow(dead_code)]
pub trait CodecWalksEntryStated: CodecWalksEntryStorage + ::sce_forge_runtime::table::StatedProfile + super::codec_walks_run::CodecWalksRunStated {}

impl<S: CodecWalksEntryStorage + ::sce_forge_runtime::table::StatedProfile + super::codec_walks_run::CodecWalksRunStated> CodecWalksEntryStated for S {}

/// What an encode of `CodecWalksEntryIn` asks of a storage profile beside
/// CodecWalksEntryStorage: that each codec it holds is written at the profile
/// too, and where the build writes the value by its table, that the profile
/// states itself (CodecWalksEntryStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecWalksEntryWrite: CodecWalksEntryStorage + super::codec_walks_run::CodecWalksRunWrite {
    /// Write `value` into `w` in the form the build gives it: by its table,
    /// or by its printed body, with the flags a parent sets where the codec
    /// has any (docs/adr/0180, D5).
    #[doc(hidden)]
    fn write_by_form<K: SceSink>(value: &CodecWalksEntryIn<Self>, w: &mut K, over: &CodecWalksEntryOverrides) -> Result<(), K::Error>
    where
        Self: Sized;
}

impl<S: CodecWalksEntryStorage + super::codec_walks_run::CodecWalksRunWrite> CodecWalksEntryWrite for S {
    #[inline]
    fn write_by_form<K: SceSink>(value: &CodecWalksEntryIn<S>, w: &mut K, over: &CodecWalksEntryOverrides) -> Result<(), K::Error> {
        CodecWalksEntryWire::write_printed_in(value, w, over)
    }
}
// `CodecWalksEntryIn<S>` is the one value this codec has, at the storage
// profile `S` (docs/adr/0077 §7). `CodecWalksEntry<'a>` is it on `Lent`, which
// borrows bytes and text from the frame, and `CodecWalksEntryOwned<S>` names it
// at a profile that holds them.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
pub struct CodecWalksEntryIn<S: CodecWalksEntryStorage> {
    pub header: u8,
    pub body: CodecWalksEntryVariantIn<S>,
}

/// The eager form: bytes and text borrowed from the frame, lists held inline.
#[allow(dead_code)]
pub type CodecWalksEntry<'a> = CodecWalksEntryIn<::sce_forge_runtime::codec::Lent<'a>>;

/// The value at a profile that holds its bytes and text.
#[allow(dead_code)]
pub type CodecWalksEntryOwned<S = ::sce_forge_runtime::codec::DefaultStorage> = CodecWalksEntryIn<S>;

impl<S: CodecWalksEntryStorage> Default for CodecWalksEntryIn<S> {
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
pub enum CodecWalksEntryVariantIn<S: CodecWalksEntryStorage> {
    CodecWalksUnit(CodecWalksUnit) = 0,
    CodecWalksCount(CodecWalksCount) = 1,
    CodecWalksRun(CodecWalksRunOwned<S>) = 2,
    Default {
        tag: CodecWalksEntryUnknownTag,
        body: CodecWalksUnit,
    } = 3,
}

#[allow(dead_code)]
pub type CodecWalksEntryVariant<'a> = CodecWalksEntryVariantIn<::sce_forge_runtime::codec::Lent<'a>>;

#[allow(dead_code)]
pub type CodecWalksEntryOwnedVariant<S = ::sce_forge_runtime::codec::DefaultStorage> = CodecWalksEntryVariantIn<S>;

impl<S: CodecWalksEntryStorage> Default for CodecWalksEntryVariantIn<S> {
    fn default() -> Self {
        // RFC variant-default-uniformity: pick the declared default
        // arm (`<sce:arm default="true"/>`) so a freshly-constructed
        // envelope round-trips byte-exactly through `encode() ->
        // decode()` — pairs with the inner codec's `<sce:flag value=>`
        // -baked `Default::default()` to close the dispatch loop.
        Self::CodecWalksUnit(CodecWalksUnit::default())
    }
}

#[allow(dead_code)]
impl<S: CodecWalksEntryStorage> CodecWalksEntryIn<S> {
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
    pub fn decode<'f>(cursor: &mut SceCursor<'f>) -> Result<Self, CodecError> where S: CodecWalksEntryFrom<'f> {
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
    pub fn decode_into<'f>(cursor: &mut SceCursor<'f>, _out: &mut Self) -> Result<(), CodecError> where S: CodecWalksEntryFrom<'f> {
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
    pub fn read_into<'f>(cursor: &mut SceReader<'f>, _out: &mut Self) where S: CodecWalksEntryFrom<'f> {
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
                if !matches!(_out.body, CodecWalksEntryVariantIn::CodecWalksUnit(_)) {
                    _out.body = CodecWalksEntryVariantIn::CodecWalksUnit(CodecWalksUnit::default());
                }
                if let CodecWalksEntryVariantIn::CodecWalksUnit(_b) = &mut _out.body {
                    CodecWalksUnit::read_into(cursor, _b);
                }
            }
            1u8 => {
                if !matches!(_out.body, CodecWalksEntryVariantIn::CodecWalksCount(_)) {
                    _out.body = CodecWalksEntryVariantIn::CodecWalksCount(CodecWalksCount::default());
                }
                if let CodecWalksEntryVariantIn::CodecWalksCount(_b) = &mut _out.body {
                    CodecWalksCount::read_into(cursor, _b);
                }
            }
            2u8 => {
                if !matches!(_out.body, CodecWalksEntryVariantIn::CodecWalksRun(_)) {
                    _out.body = CodecWalksEntryVariantIn::CodecWalksRun(CodecWalksRunOwned::<S>::default());
                }
                if let CodecWalksEntryVariantIn::CodecWalksRun(_b) = &mut _out.body {
                    CodecWalksRunOwned::<S>::read_into(cursor, _b);
                }
            }
            other => {
                if let CodecWalksEntryVariantIn::Default { tag, .. } = &mut _out.body {
                    *tag = CodecWalksEntryUnknownTag(other);
                } else {
                    _out.body = CodecWalksEntryVariantIn::Default {
                        tag: CodecWalksEntryUnknownTag(other),
                        body: CodecWalksUnit::default(),
                    };
                }
                if let CodecWalksEntryVariantIn::Default { body: _b, .. } = &mut _out.body {
                    CodecWalksUnit::read_into(cursor, _b);
                }
            }
        }
        _out.header = header;

    }

    /// [`Self::read_into`] of a value of its own: a list's entry, which the
    /// list then holds.
    pub fn read<'f>(cursor: &mut SceReader<'f>) -> Self where S: CodecWalksEntryFrom<'f> {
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
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> where S: CodecWalksEntryWrite {
        CodecWalksEntryWire::encode_form(self, w)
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
        pub fn encode_to_vec(&self) -> Vec<u8> where S: CodecWalksEntryWrite {
            let mut _sce_v: Vec<u8> = Vec::new();
            let Ok(()) = self.encode(&mut VecSink::new(&mut _sce_v));
            _sce_v
        }
    }
}

/// The arm of `CodecWalksEntry`'s variant a value holds, each arm's body as the
/// source it says. The tag is not among them: `CodecWalksEntry` derives it from
/// the arm, as it derives a length, and a default arm presents the tag
/// it could not name.
// A default arm's tag is read by the codec that embeds this one and
// derives its own carrier bits from the arm, which not every build uses.
#[allow(dead_code)]
pub enum CodecWalksEntryVariantForm<'s, A0: ?Sized, A1: ?Sized, A2: ?Sized, D: ?Sized> {
    CodecWalksUnit(&'s A0),
    CodecWalksCount(&'s A1),
    CodecWalksRun(&'s A2),
    Default { tag: CodecWalksEntryUnknownTag, body: &'s D },
}

impl<'s, A0: ?Sized, A1: ?Sized, A2: ?Sized, D: ?Sized> CodecWalksEntryVariantForm<'s, A0, A1, A2, D> {
    /// The tag of the arm this is: the value the document gives a known
    /// arm, and the tag a default arm holds. It is the tag the encode
    /// writes, or the one a caller hands the decode for a variant whose
    /// wire form carries none.
    pub fn tag(&self) -> u8 {
        match self {
            Self::CodecWalksUnit(_) => 0,
            Self::CodecWalksCount(_) => 1,
            Self::CodecWalksRun(_) => 2,
            Self::Default { tag, .. } => tag.get(),
        }
    }
}

/// Flags of `CodecWalksEntry` a parent sets in place of the ones a value presents:
/// the end flag of a chain whose entries are `CodecWalksEntry`, which the chain
/// derives from where an entry stands.
#[doc(hidden)]
#[derive(Debug, Default, Clone, Copy)]
pub struct CodecWalksEntryOverrides {
    /// The `M` flag of `header`, when a parent sets it.
    pub header_m: Option<bool>,
    /// The `Z` flag of `header`, when a parent sets it.
    pub header_z: Option<bool>,
}

#[allow(dead_code)]
impl CodecWalksEntryOverrides {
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

// ── Source (docs/adr/0232) ───────────────────────────────────────────
/// What a value of `CodecWalksEntry` says beside the arm of its variant: its
/// presented fields, which the entry of an arm (`CodecWalksEntryWire::encode_{arm}`)
/// reads apart from the arm's body (docs/adr/0171).
/// The codec's writer reads each accessor once where the value lies and
/// builds no parts (docs/adr/0232). A consumer's type implements it, as
/// the codec's own value, view and parts do. A length, a count or the
/// flag a gated field is announced by is not among them; the encode
/// computes those from what is.
pub trait CodecWalksEntryEnvelopeSource {
    /// The `header` field.
    fn header(&self) -> u8;
}

/// What a value of `CodecWalksEntry` says: its presented fields
/// ([`CodecWalksEntryEnvelopeSource`]) and the arm of its variant it holds, each
/// arm's body a source of the arm's codec.
pub trait CodecWalksEntrySource: CodecWalksEntryEnvelopeSource {
    /// The arm of the variant this value holds.
    fn body(&self) -> CodecWalksEntryVariantForm<'_, impl super::codec_walks_unit::CodecWalksUnitForm, impl super::codec_walks_count::CodecWalksCountForm, impl super::codec_walks_run::CodecWalksRunForm, impl super::codec_walks_unit::CodecWalksUnitForm>;

    /// [`Self::write_form`] with the flags a parent sets in place of the
    /// ones the value holds.
    #[doc(hidden)]
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecWalksEntryOverrides) -> Result<(), K::Error> {
        CodecWalksEntryWire::write_printed_in(self, w, over)
    }

    /// Write the value into `w` by the codec's printed body, which reads
    /// each accessor where the value lies. A parent writes a value it
    /// holds through this, whatever type holds it.
    #[doc(hidden)]
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        self.write_form_in(w, &CodecWalksEntryOverrides::default())
    }
}

#[doc(hidden)]
pub use self::CodecWalksEntryEnvelopeSource as CodecWalksEntryEnvelopeForm;

#[doc(hidden)]
pub use self::CodecWalksEntrySource as CodecWalksEntryForm;

impl<T: CodecWalksEntryEnvelopeForm + ?Sized> CodecWalksEntryEnvelopeForm for &T {
    fn header(&self) -> u8 {
        (**self).header()
    }
}

impl<T: CodecWalksEntryForm + ?Sized> CodecWalksEntryForm for &T {
    fn body(&self) -> CodecWalksEntryVariantForm<'_, impl super::codec_walks_unit::CodecWalksUnitForm, impl super::codec_walks_count::CodecWalksCountForm, impl super::codec_walks_run::CodecWalksRunForm, impl super::codec_walks_unit::CodecWalksUnitForm> {
        (**self).body()
    }
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecWalksEntryOverrides) -> Result<(), K::Error> {
        (**self).write_form_in(w, over)
    }
}

/// The arm of `CodecWalksEntry`'s variant that [`CodecWalksEntryParts`] holds, its body in place.
// The arms hold bodies of different sizes in place, as the value's enum
// does, which a table reads by its layout.
#[allow(dead_code, clippy::large_enum_variant)]
#[repr(C, u8)]
#[derive(Debug, Clone)]
pub enum CodecWalksEntryPartsBody<'a> {
    CodecWalksUnit(super::codec_walks_unit::CodecWalksUnitParts) = 0,
    CodecWalksCount(super::codec_walks_count::CodecWalksCountParts) = 1,
    CodecWalksRun(super::codec_walks_run::CodecWalksRunParts<'a>) = 2,
    /// The tag the grammar could not name, and the body it holds.
    Default { tag: CodecWalksEntryUnknownTag, body: super::codec_walks_unit::CodecWalksUnitParts } = 3,
}

/// A value of `CodecWalksEntry` held in the types a caller already has, which the
/// encode alone reads (docs/adr/0180, D5): each list a slice of its
/// entries' parts within its bound, each body its own parts in place and
/// each byte string a run of slices. It is one form of the value, written
/// by the codec's source trait as a consumer's own value is
/// (docs/adr/0232).
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecWalksEntryParts<'a> {
    /// The `header` field.
    pub header: u8,
    /// The arm of the variant this value holds.
    pub body: CodecWalksEntryPartsBody<'a>,
}

/// The fields of [`CodecWalksEntryParts`] beside the arm of the variant, in the same
/// types: what the entry of an arm is handed with that arm's body
/// (docs/adr/0171).
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecWalksEntryEnvelopeParts {
    /// The `header` field.
    pub header: u8,
}

impl<'a> CodecWalksEntryEnvelopeForm for CodecWalksEntryParts<'a> {
    fn header(&self) -> u8 {
        self.header
    }
}

impl<'a> CodecWalksEntryForm for CodecWalksEntryParts<'a> {
    fn body(&self) -> CodecWalksEntryVariantForm<'_, impl super::codec_walks_unit::CodecWalksUnitForm, impl super::codec_walks_count::CodecWalksCountForm, impl super::codec_walks_run::CodecWalksRunForm, impl super::codec_walks_unit::CodecWalksUnitForm> {
        match &self.body {
            CodecWalksEntryPartsBody::CodecWalksUnit(_b) => CodecWalksEntryVariantForm::CodecWalksUnit(_b),
            CodecWalksEntryPartsBody::CodecWalksCount(_b) => CodecWalksEntryVariantForm::CodecWalksCount(_b),
            CodecWalksEntryPartsBody::CodecWalksRun(_b) => CodecWalksEntryVariantForm::CodecWalksRun(_b),
            CodecWalksEntryPartsBody::Default { tag, body } => CodecWalksEntryVariantForm::Default { tag: *tag, body },
        }
    }
}

impl CodecWalksEntryEnvelopeForm for CodecWalksEntryEnvelopeParts {
    fn header(&self) -> u8 {
        self.header
    }
}

#[allow(dead_code)]
impl<'a> CodecWalksEntryParts<'a> {
    /// Encode the parts into the caller-owned sink: the bytes the codec's
    /// `encode` writes for the value they hold, by the form the build gives
    /// the codec.
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecWalksEntryWire::encode_form(self, w)
    }
}

#[allow(dead_code)]
impl<'a> CodecWalksEntryParts<'a> {
    /// The least value of `CodecWalksEntry`'s parts: every number zero, every
    /// element a gate decides absent, every list, byte string and text
    /// empty, each body its own least value and the arm of the variant
    /// whose body has one (docs/adr/0180, amendment of 2026-12-13). A
    /// constant, which a writer fills a place no read reads with, as a
    /// slot of a list it stages: the build decided each fact a
    /// constructor of it would check.
    pub const VACANT: Self = Self {
        header: 0,
        body: CodecWalksEntryPartsBody::CodecWalksUnit(<super::codec_walks_unit::CodecWalksUnitParts>::VACANT),
    };
}

impl<S: CodecWalksEntryWrite> CodecWalksEntryEnvelopeForm for CodecWalksEntryOwned<S> {
    fn header(&self) -> u8 {
        self.header
    }
}

impl<S: CodecWalksEntryWrite> CodecWalksEntryForm for CodecWalksEntryOwned<S> {
    fn body(&self) -> CodecWalksEntryVariantForm<'_, impl super::codec_walks_unit::CodecWalksUnitForm, impl super::codec_walks_count::CodecWalksCountForm, impl super::codec_walks_run::CodecWalksRunForm, impl super::codec_walks_unit::CodecWalksUnitForm> {
        match &self.body {
            CodecWalksEntryOwnedVariant::CodecWalksUnit(_b) => CodecWalksEntryVariantForm::CodecWalksUnit(_b),
            CodecWalksEntryOwnedVariant::CodecWalksCount(_b) => CodecWalksEntryVariantForm::CodecWalksCount(_b),
            CodecWalksEntryOwnedVariant::CodecWalksRun(_b) => CodecWalksEntryVariantForm::CodecWalksRun(_b),
            CodecWalksEntryOwnedVariant::Default { tag, body } => CodecWalksEntryVariantForm::Default { tag: *tag, body },
        }
    }
}

impl<'a> CodecWalksEntryEnvelopeForm for CodecWalksEntryView<'a> {
    fn header(&self) -> u8 {
        self.header
    }
}

impl<'a> CodecWalksEntryForm for CodecWalksEntryView<'a> {
    fn body(&self) -> CodecWalksEntryVariantForm<'_, impl super::codec_walks_unit::CodecWalksUnitForm, impl super::codec_walks_count::CodecWalksCountForm, impl super::codec_walks_run::CodecWalksRunForm, impl super::codec_walks_unit::CodecWalksUnitForm> {
        match &self.body {
            CodecWalksEntryViewVariant::CodecWalksUnit(_b) => CodecWalksEntryVariantForm::CodecWalksUnit(_b),
            CodecWalksEntryViewVariant::CodecWalksCount(_b) => CodecWalksEntryVariantForm::CodecWalksCount(_b),
            CodecWalksEntryViewVariant::CodecWalksRun(_b) => CodecWalksEntryVariantForm::CodecWalksRun(_b),
            CodecWalksEntryViewVariant::Default { tag, body } => CodecWalksEntryVariantForm::Default { tag: *tag, body },
        }
    }
}

/// The codec `CodecWalksEntry` itself: what writes a form of its value (its value,
/// its view or its parts, [`CodecWalksEntryParts`]), holding no value and naming no
/// storage profile. A parent and every form write through it, so a
/// profile that cannot hold some field is never asked for here
/// (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecWalksEntryWire;

#[allow(dead_code)]
impl CodecWalksEntryWire {
    /// Encode the value `src` holds into the caller-owned sink: the bytes
    /// `CodecWalksEntry::encode` writes for it. A length, a count or a gate flag is
    /// computed from what
    /// `src` holds. Every value `src` can hold has a frame, so the
    /// only error is the sink's (docs/adr/0065).
    pub fn encode_form<S: CodecWalksEntryForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed(src, w)
    }

    /// The tag of the arm `src` holds ([`CodecWalksEntryVariantForm::tag`]).
    pub fn tag_of<S: CodecWalksEntryForm + ?Sized>(src: &S) -> u8 {
        src.body().tag()
    }

    /// [`Self::encode_form`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_printed<S: CodecWalksEntryForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed_in(src, w, &CodecWalksEntryOverrides::default())
    }

    /// [`Self::write_printed`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    #[inline(never)]
    pub fn write_printed_in<S: CodecWalksEntryForm + ?Sized, K: SceSink>(src: &S, w: &mut K, over: &CodecWalksEntryOverrides) -> Result<(), K::Error> {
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
            CodecWalksEntryVariantForm::CodecWalksUnit(_b) => super::codec_walks_unit::CodecWalksUnitForm::write_form(_b, w)?,
            CodecWalksEntryVariantForm::CodecWalksCount(_b) => super::codec_walks_count::CodecWalksCountForm::write_form(_b, w)?,
            CodecWalksEntryVariantForm::CodecWalksRun(_b) => super::codec_walks_run::CodecWalksRunForm::write_form(_b, w)?,
            CodecWalksEntryVariantForm::Default { body: _b, .. } => super::codec_walks_unit::CodecWalksUnitForm::write_form(_b, w)?,
        }
        Ok(())
    }

    /// The bytes [`Self::encode_form`] writes for `src`, found without
    /// writing them: the sum of the widths of its fields, each codec it
    /// holds by its own `size_of` (docs/adr/0200).
    #[inline]
    pub fn size_of<S: CodecWalksEntryForm + ?Sized>(src: &S) -> usize {
        Self::size_of_in(src, &CodecWalksEntryOverrides::default())
    }

    /// [`Self::size_of`] with the flags a parent sets in place of the
    /// ones `src` holds, the size of `write_printed_in`.
    #[allow(unused_variables, unused_assignments)]
    pub fn size_of_in<S: CodecWalksEntryForm + ?Sized>(src: &S, over: &CodecWalksEntryOverrides) -> usize {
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
            CodecWalksEntryVariantForm::CodecWalksUnit(_b) => super::codec_walks_unit::CodecWalksUnitWire::size_of(_b),
            CodecWalksEntryVariantForm::CodecWalksCount(_b) => super::codec_walks_count::CodecWalksCountWire::size_of(_b),
            CodecWalksEntryVariantForm::CodecWalksRun(_b) => super::codec_walks_run::CodecWalksRunWire::size_of(_b),
            CodecWalksEntryVariantForm::Default { body: _b, .. } => super::codec_walks_unit::CodecWalksUnitWire::size_of(_b),
        };
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecWalksEntryPartsBody::CodecWalksUnit`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_walks_unit<S: CodecWalksEntryEnvelopeForm + ?Sized, B: super::codec_walks_unit::CodecWalksUnitForm + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_walks_unit(src, body, w)
    }

    /// [`Self::encode_codec_walks_unit`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_walks_unit<S: CodecWalksEntryEnvelopeForm + ?Sized, B: super::codec_walks_unit::CodecWalksUnitForm + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_walks_unit_in(src, body, w, &CodecWalksEntryOverrides::default())
    }

    /// [`Self::write_codec_walks_unit`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_walks_unit_in<S: CodecWalksEntryEnvelopeForm + ?Sized, B: super::codec_walks_unit::CodecWalksUnitForm + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K, over: &CodecWalksEntryOverrides) -> Result<(), K::Error> {
        let _d_header_enc: u8 = 0;
        let mut _c_header: u8 = (src.header() & !0x60) | (_d_header_enc << 5);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x10) | (u8::from(_o) << 4);
        }
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        w.write_u8(_c_header)?;
        super::codec_walks_unit::CodecWalksUnitForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_walks_unit`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_walks_unit<S: CodecWalksEntryEnvelopeForm + ?Sized, B: super::codec_walks_unit::CodecWalksUnitForm + ?Sized>(src: &S, body: &B) -> usize {
        let over = &CodecWalksEntryOverrides::default();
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
        _n += super::codec_walks_unit::CodecWalksUnitWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecWalksEntryPartsBody::CodecWalksCount`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_walks_count<S: CodecWalksEntryEnvelopeForm + ?Sized, B: super::codec_walks_count::CodecWalksCountForm + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_walks_count(src, body, w)
    }

    /// [`Self::encode_codec_walks_count`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_walks_count<S: CodecWalksEntryEnvelopeForm + ?Sized, B: super::codec_walks_count::CodecWalksCountForm + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_walks_count_in(src, body, w, &CodecWalksEntryOverrides::default())
    }

    /// [`Self::write_codec_walks_count`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_walks_count_in<S: CodecWalksEntryEnvelopeForm + ?Sized, B: super::codec_walks_count::CodecWalksCountForm + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K, over: &CodecWalksEntryOverrides) -> Result<(), K::Error> {
        let _d_header_enc: u8 = 1;
        let mut _c_header: u8 = (src.header() & !0x60) | (_d_header_enc << 5);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x10) | (u8::from(_o) << 4);
        }
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        w.write_u8(_c_header)?;
        super::codec_walks_count::CodecWalksCountForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_walks_count`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_walks_count<S: CodecWalksEntryEnvelopeForm + ?Sized, B: super::codec_walks_count::CodecWalksCountForm + ?Sized>(src: &S, body: &B) -> usize {
        let over = &CodecWalksEntryOverrides::default();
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
        _n += super::codec_walks_count::CodecWalksCountWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecWalksEntryPartsBody::CodecWalksRun`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_walks_run<S: CodecWalksEntryEnvelopeForm + ?Sized, B: super::codec_walks_run::CodecWalksRunForm + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_walks_run(src, body, w)
    }

    /// [`Self::encode_codec_walks_run`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_walks_run<S: CodecWalksEntryEnvelopeForm + ?Sized, B: super::codec_walks_run::CodecWalksRunForm + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_walks_run_in(src, body, w, &CodecWalksEntryOverrides::default())
    }

    /// [`Self::write_codec_walks_run`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_walks_run_in<S: CodecWalksEntryEnvelopeForm + ?Sized, B: super::codec_walks_run::CodecWalksRunForm + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K, over: &CodecWalksEntryOverrides) -> Result<(), K::Error> {
        let _d_header_enc: u8 = 2;
        let mut _c_header: u8 = (src.header() & !0x60) | (_d_header_enc << 5);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x10) | (u8::from(_o) << 4);
        }
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        w.write_u8(_c_header)?;
        super::codec_walks_run::CodecWalksRunForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_walks_run`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_walks_run<S: CodecWalksEntryEnvelopeForm + ?Sized, B: super::codec_walks_run::CodecWalksRunForm + ?Sized>(src: &S, body: &B) -> usize {
        let over = &CodecWalksEntryOverrides::default();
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
        _n += super::codec_walks_run::CodecWalksRunWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the default arm, whose tag is `tag`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_default<S: CodecWalksEntryEnvelopeForm + ?Sized, B: super::codec_walks_unit::CodecWalksUnitForm + ?Sized, K: SceSink>(src: &S, tag: CodecWalksEntryUnknownTag, body: &B, w: &mut K) -> Result<(), K::Error> {
        Self::write_default(src, tag, body, w)
    }

    /// [`Self::encode_default`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_default<S: CodecWalksEntryEnvelopeForm + ?Sized, B: super::codec_walks_unit::CodecWalksUnitForm + ?Sized, K: SceSink>(src: &S, tag: CodecWalksEntryUnknownTag, body: &B, w: &mut K) -> Result<(), K::Error> {
        Self::write_default_in(src, tag, body, w, &CodecWalksEntryOverrides::default())
    }

    /// [`Self::write_default`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_default_in<S: CodecWalksEntryEnvelopeForm + ?Sized, B: super::codec_walks_unit::CodecWalksUnitForm + ?Sized, K: SceSink>(src: &S, tag: CodecWalksEntryUnknownTag, body: &B, w: &mut K, over: &CodecWalksEntryOverrides) -> Result<(), K::Error> {
        let _d_header_enc: u8 = tag.get();
        let mut _c_header: u8 = (src.header() & !0x60) | (_d_header_enc << 5);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x10) | (u8::from(_o) << 4);
        }
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        w.write_u8(_c_header)?;
        super::codec_walks_unit::CodecWalksUnitForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_default`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_default<S: CodecWalksEntryEnvelopeForm + ?Sized, B: super::codec_walks_unit::CodecWalksUnitForm + ?Sized>(src: &S, tag: CodecWalksEntryUnknownTag, body: &B) -> usize {
        let over = &CodecWalksEntryOverrides::default();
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
        _n += super::codec_walks_unit::CodecWalksUnitWire::size_of(body);
        _n
    }
}

impl<S: CodecWalksEntryForm + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S> for CodecWalksEntryWire {
    type Error<E> = E;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> where CodecError: From<K::Error> {
        <S as CodecWalksEntryForm>::write_form(src, w)
    }

    #[inline]
    fn size(src: &S) -> Result<usize, Self::Error<::core::convert::Infallible>> {
        Ok(Self::size_of(src))
    }
}

#[allow(dead_code)]
impl CodecWalksEntryWire {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: CodecWalksEntryForm + ?Sized>(src: &S) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: CodecWalksEntryForm + ?Sized>(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        <S as CodecWalksEntryForm>::write_form(src, &mut sink)?;
        Ok(sink.position())
    }
}


// ── View (ADR 0049) ──────────────────────────────────────────────────
/// What a read of `CodecWalksEntryView` asks of the hook it shows each chain entry to
/// (docs/adr/0171): a `ChainHook` of the entry of every chain the read reaches, this
/// codec's and those of every codec it reads. Every type that is all of them is one,
/// `()` among them. The view's table shows each entry it reads to the `ChainHook` of
/// the entry's type, which the trait answers (docs/adr/0180, D4).
#[allow(dead_code)]
pub trait CodecWalksEntryHook<'f>: super::codec_walks_unit::CodecWalksUnitHook<'f> + super::codec_walks_count::CodecWalksCountHook<'f> + super::codec_walks_run::CodecWalksRunHook<'f> {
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
        if let Some(shown) = <Self as super::codec_walks_unit::CodecWalksUnitHook<'f>>::show_table_entry(self, site, bytes, entry) {
            return Some(shown);
        }
        if let Some(shown) = <Self as super::codec_walks_count::CodecWalksCountHook<'f>>::show_table_entry(self, site, bytes, entry) {
            return Some(shown);
        }
        if let Some(shown) = <Self as super::codec_walks_run::CodecWalksRunHook<'f>>::show_table_entry(self, site, bytes, entry) {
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
        <Self as super::codec_walks_unit::CodecWalksUnitHook<'f>>::read_table_body(self, reader, admit, entry_of, rank, entry)
            || <Self as super::codec_walks_count::CodecWalksCountHook<'f>>::read_table_body(self, reader, admit, entry_of, rank, entry)
            || <Self as super::codec_walks_run::CodecWalksRunHook<'f>>::read_table_body(self, reader, admit, entry_of, rank, entry)
    }
}

impl<'f, H: ?Sized> CodecWalksEntryHook<'f> for H where H: super::codec_walks_unit::CodecWalksUnitHook<'f> + super::codec_walks_count::CodecWalksCountHook<'f> + super::codec_walks_run::CodecWalksRunHook<'f> {}

/// A `CodecWalksEntryHook` as the hook the table of `CodecWalksEntryView` shows each chain entry to
/// (docs/adr/0180, D4): each entry is shown to the `ChainHook` of its type, as the
/// printed read shows it.
#[allow(dead_code)]
pub struct CodecWalksEntryTableHook<'h, H: ?Sized>(pub &'h mut H);

impl<'f, H: ?Sized + CodecWalksEntryHook<'f>> ::sce_forge_runtime::table::TableHook<'f> for CodecWalksEntryTableHook<'_, H> {
    fn entry(
        &mut self,
        site: ::sce_forge_runtime::codec::ChainSite,
        bytes: &'f [u8],
        entry: ::sce_forge_runtime::table::ShownEntry<'_, 'f>,
    ) -> Result<(), ::sce_forge_runtime::codec::EntryRefused> {
        <H as CodecWalksEntryHook<'f>>::show_table_entry(self.0, site, bytes, entry).unwrap_or(Ok(()))
    }

    fn read_body(
        &mut self,
        reader: &mut ::sce_forge_runtime::codec::SceReader<'f>,
        admit: &::sce_forge_runtime::codec::ChainAdmit,
        entry_of: (&'static ::sce_forge_runtime::codec::ChainSite, u64),
        rank: Option<u32>,
        entry: &'f [u8],
    ) {
        <H as CodecWalksEntryHook<'f>>::read_table_body(self.0, reader, admit, entry_of, rank, entry);
    }
}

/// How a list of `CodecWalksEntry` reads its entries when it carries nothing from one
/// entry to the next: one walk for every such list of every codec.
#[allow(dead_code)]
pub struct CodecWalksEntryWalk;

impl ::sce_forge_runtime::codec::ListWalk<0> for CodecWalksEntryWalk {
    type Entry<'b> = CodecWalksEntryView<'b>;

    #[inline(always)]
    fn read<'b>(_r: &mut SceReader<'b>, _a: &[u8; 0]) -> Self::Entry<'b> {
        CodecWalksEntryView::read_with(_r, &mut ())
    }

    fn advance(_e: &Self::Entry<'_>, _s: &mut [u8; 0]) {  }
}

impl<'f, H: CodecWalksEntryHook<'f>> ::sce_forge_runtime::codec::ListWalkWith<'f, H, 0> for CodecWalksEntryWalk {
    #[inline(always)]
    fn read_into_with(_r: &mut SceReader<'f>, _out: &mut Self::Entry<'f>, _a: &[u8; 0], _h: &mut H) {
        CodecWalksEntryView::read_into_with(_r, _out, _h);
    }
}

/// The number each carrier of `CodecWalksEntry` holds, by its place among its
/// fields: what the scan of a chain of it reads its rule's ranges off
/// (docs/adr/0173).
impl<'a> ::sce_forge_runtime::codec::EntryCarriers for CodecWalksEntryView<'a> {
    #[inline]
    fn carrier(&self, field: u8) -> u64 {
        match field {
            0 => u64::from(self.header),
            _ => 0,
        }
    }
}
// `CodecWalksEntryView` is what a decode of `CodecWalksEntry` learned, not a
// copy of what the wire repeated: a scalar, a string or a bytes field is held
// as `CodecWalksEntry` holds it, an embedded body or a variant arm as its
// own view, and a bounded list as the frame it was read from, how many entries
// it holds and what a walk needs to read them again (`ListView`). Its size
// depends on the number of fields and not on any `sce:max-count`, so moving
// one copies a few words however long its lists may be. `decode` refuses the
// frames `CodecWalksEntry::decode` refuses, with the same error: the entries
// are decoded once to check them, and a walk afterwards cannot fail.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq)]
#[repr(C, u8)]
pub enum CodecWalksEntryViewVariant<'a> {
    CodecWalksUnit(CodecWalksUnitView) = 0,
    CodecWalksCount(CodecWalksCountView) = 1,
    CodecWalksRun(CodecWalksRunView<'a>) = 2,
    Default {
        tag: CodecWalksEntryUnknownTag,
        body: CodecWalksUnitView,
    } = 3,
}

impl<'a> Default for CodecWalksEntryViewVariant<'a> {
    fn default() -> Self {
        Self::CodecWalksUnit(CodecWalksUnitView::default())
    }
}

#[allow(dead_code)]
#[repr(C)]
#[derive(Default, Debug, Clone, PartialEq)]
pub struct CodecWalksEntryView<'a> {
    pub header: u8,
    pub body: CodecWalksEntryViewVariant<'a>,
}
#[allow(dead_code)]
impl<'a> CodecWalksEntryView<'a> {
    /// A view with every field at its own type's [`Default`]: the destination
    /// [`Self::decode_into`] fills.
    pub fn new() -> Self {
        Self::default()
    }

    /// Decode the next frame from `cursor`: the bytes, the bounds and the
    /// errors of [`CodecWalksEntryIn::decode`], held as a view. On success the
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
    pub fn read_with<H: CodecWalksEntryHook<'a>>(cursor: &mut SceReader<'a>, _hook: &mut H) -> Self {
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
    #[inline(never)]
    pub fn read_into(cursor: &mut SceReader<'a>, _out: &mut Self) {
        let _hook = &mut ();
        // Decode fixed prefix (RFC §synth-5-B variant primitive: fields
        // sit before the variant suffix on the wire).
        let raw = cursor.take_array::<1>();
        let header = raw[0];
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
        match (header >> 5) & 0x03 {
            0u8 => _out.body = CodecWalksEntryViewVariant::CodecWalksUnit(CodecWalksUnitView::read_with(cursor, _hook)),
            1u8 => {
                if !matches!(_out.body, CodecWalksEntryViewVariant::CodecWalksCount(_)) {
                    _out.body = CodecWalksEntryViewVariant::CodecWalksCount(CodecWalksCountView::default());
                }
                if let CodecWalksEntryViewVariant::CodecWalksCount(_b) = &mut _out.body {
                    CodecWalksCountView::read_into_with(cursor, _b, _hook);
                }
            }
            2u8 => {
                if !matches!(_out.body, CodecWalksEntryViewVariant::CodecWalksRun(_)) {
                    _out.body = CodecWalksEntryViewVariant::CodecWalksRun(CodecWalksRunView::default());
                }
                if let CodecWalksEntryViewVariant::CodecWalksRun(_b) = &mut _out.body {
                    CodecWalksRunView::read_into_with(cursor, _b, _hook);
                }
            }
            other => _out.body = CodecWalksEntryViewVariant::Default {
                tag: CodecWalksEntryUnknownTag(other),
                body: CodecWalksUnitView::read_with(cursor, _hook),
            },
        }
        _out.header = header;

    }

    /// [`Self::read_into`], under the name every view reads into its place
    /// with a chain hook: no read of this view reaches a chain, so `_hook` is
    /// shown nothing and the read is one body whatever the hook
    /// (docs/adr/0195, docs/adr/0227).
    #[inline(always)]
    pub fn read_into_with<H: CodecWalksEntryHook<'a>>(cursor: &mut SceReader<'a>, _out: &mut Self, _hook: &mut H) {
        Self::read_into(cursor, _out);
    }

    /// [`Self::decode_into`] with each chain entry shown to `hook`
    /// ([`Self::read_into_with`]), read where `_out` stands
    /// (docs/adr/0227); the frame's verdict is the first refusal, the hook's
    /// among them.
    pub fn decode_with<H: CodecWalksEntryHook<'a>>(cursor: &mut SceCursor<'a>, _out: &mut Self, hook: &mut H) -> Result<(), CodecError> {
        cursor.read_frame(|cursor| Self::read_into_with(cursor, _out, hook))
    }

    /// Fill `_out`, the builder form [`CodecWalksEntryIn`] a sender fills and
    /// encodes, with what this view says: every field, each embedded body, the
    /// variant arm, and each list entry as the walk yields it, built in the
    /// destination where it will live. Fails only where the destination cannot
    /// hold it, which a destination of the same declared bounds does.
    // The name every view's method has (ADR 0049), which borrows because a
    // view is read, not consumed. Clippy leaves an exported method's name
    // alone; a crate that includes this module privately is asked to rename
    // it, and the one name is what lets a codec reach every view it holds.
    #[allow(clippy::wrong_self_convention)]
    pub fn into_builder<D>(&self, _out: &mut CodecWalksEntryIn<::sce_forge_runtime::codec::Lent<'a, D>>) -> Result<(), CodecError> where D: CodecWalksEntryLentStorage {
        _out.header = self.header;
        match &self.body {
            CodecWalksEntryViewVariant::CodecWalksUnit(_b) => {
                _out.body = CodecWalksEntryVariantIn::CodecWalksUnit(Default::default());
                if let CodecWalksEntryVariantIn::CodecWalksUnit(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecWalksEntryViewVariant::CodecWalksCount(_b) => {
                _out.body = CodecWalksEntryVariantIn::CodecWalksCount(Default::default());
                if let CodecWalksEntryVariantIn::CodecWalksCount(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecWalksEntryViewVariant::CodecWalksRun(_b) => {
                _out.body = CodecWalksEntryVariantIn::CodecWalksRun(Default::default());
                if let CodecWalksEntryVariantIn::CodecWalksRun(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecWalksEntryViewVariant::Default { tag, body } => {
                _out.body = CodecWalksEntryVariantIn::Default {
                    tag: *tag,
                    body: Default::default(),
                };
                if let CodecWalksEntryVariantIn::Default { body: _o, .. } = &mut _out.body {
                    body.into_builder(_o)?;
                }
            }
        }
        Ok(())
    }


    /// Encode what this view says into the caller-owned sink: the bytes
    /// [`CodecWalksEntryIn::encode`] writes for the value [`Self::into_builder`]
    /// fills, written straight from the view, walking each list, without the
    /// builder. It writes the canonical wire, not the frame the view was decoded
    /// from, so a frame `decode` accepted in a form that is not canonical is
    /// not passed on as it came.
    pub fn encode<S: SceSink>(&self, w: &mut S) -> Result<(), S::Error> {
        CodecWalksEntryWire::encode_form(self, w)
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
// `CodecWalksEntry<'a>` above is a zero-copy view borrowing the decode
// buffer. Consumers that persist a decoded value beyond the buffer's
// lifetime — including the self-contained bounded-collection that stores
// elements by value — call `.try_into_owned()` for this lifetime-free
// `CodecWalksEntryOwned`. The rkyv-style Archived(borrowed) ↔ native
// (owned) split, both generated from the one SCXML source (SSOT).
//
// The owned form is parameterised by a storage profile rather than fixed at
// build-configuration time: `CodecWalksEntryOwned<Heap>` holds growable
// containers with the declared capacities advisory, `CodecWalksEntryOwned<Inline>`
// holds every field inline at its declared capacity and never allocates, and
// both exist in the same binary. `CodecWalksEntryOwned` alone is the build's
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
// `let v: CodecWalksEntryOwned = CodecWalksEntryOwned { .. };`
// — because the fields reach the profile through its associated container
// types, which cannot be run backwards to recover the profile from a value.
// Naming it once is also what lets each field's container infer, so no call
// site repeats a capacity. A capacity is not in this file at all except as
// what `Inline` holds: a deployment answers for the same tags from its own.

#[allow(dead_code)]
impl<'a, D> CodecWalksEntryVariantIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecWalksEntryLentStorage {
    /// Deep-copy this borrowed variant body into its owned mirror at the
    /// given storage profile. Fallible because a borrowed arm body's own
    /// projection re-checks its declared capacities (the same bounds decode
    /// enforces) — on the growable profile no check can fire.
    pub fn try_into_owned_in<S: CodecWalksEntryFrom<'a>>(self) -> Result<CodecWalksEntryOwnedVariant<S>, CodecError> {
        Ok(match self {
            Self::CodecWalksUnit(_b) => CodecWalksEntryOwnedVariant::CodecWalksUnit(_b),
            Self::CodecWalksCount(_b) => CodecWalksEntryOwnedVariant::CodecWalksCount(_b),
            Self::CodecWalksRun(_b) => CodecWalksEntryOwnedVariant::CodecWalksRun(_b.try_into_owned_in::<S>()?),
            Self::Default { tag, body } => CodecWalksEntryOwnedVariant::Default { tag, body },
        })
    }

    /// The same projection at the build's default storage profile.
    pub fn try_into_owned(self) -> Result<CodecWalksEntryOwnedVariant, CodecError> {
        self.try_into_owned_in()
    }
}

#[allow(dead_code)]
impl<S: CodecWalksEntryStorage> CodecWalksEntryOwnedVariant<S> {
    /// Re-borrow this owned variant body back into its borrowed mirror —
    /// the inverse of the projection above. Reuses the borrowed view's
    /// single `encode`; the owned form deliberately carries no encode of
    /// its own.
    pub fn as_borrowed(&self) -> CodecWalksEntryVariantIn<::sce_forge_runtime::codec::Lent<'_, S>> {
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
    pub fn as_borrowed_into<'o>(&'o self, _out: &mut CodecWalksEntryVariantIn<::sce_forge_runtime::codec::Lent<'o, S>>) {
        match self {
            CodecWalksEntryOwnedVariant::CodecWalksUnit(_b) => {
                *_out = CodecWalksEntryVariantIn::CodecWalksUnit(Default::default());
                if let CodecWalksEntryVariantIn::CodecWalksUnit(_o) = _out {
                    *_o = _b.clone();
                }
            }
            CodecWalksEntryOwnedVariant::CodecWalksCount(_b) => {
                *_out = CodecWalksEntryVariantIn::CodecWalksCount(Default::default());
                if let CodecWalksEntryVariantIn::CodecWalksCount(_o) = _out {
                    *_o = _b.clone();
                }
            }
            CodecWalksEntryOwnedVariant::CodecWalksRun(_b) => {
                *_out = CodecWalksEntryVariantIn::CodecWalksRun(Default::default());
                if let CodecWalksEntryVariantIn::CodecWalksRun(_o) = _out {
                    _b.as_borrowed_into(_o);
                }
            }
            CodecWalksEntryOwnedVariant::Default { tag, body } => {
                *_out = CodecWalksEntryVariantIn::Default { tag: *tag, body: Default::default() };
                if let CodecWalksEntryVariantIn::Default { body: _o, .. } = _out {
                    *_o = body.clone();
                }
            }
        }
        
    }
}

// The lent value at any profile `D` that holds its lists: what a decode of a
// frame gives where bytes and text borrow it, `CodecWalksEntry<'a>` being it
// at `Inline` (docs/adr/0077 §7).
#[allow(dead_code)]
impl<'a, D> CodecWalksEntryIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecWalksEntryLentStorage {
    /// Deep-copy this borrowed zero-copy view into an owned, lifetime-free
    /// [`CodecWalksEntryOwned`] held in the given storage profile. Call at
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
    pub fn try_into_owned_in<S: CodecWalksEntryFrom<'a>>(self) -> Result<CodecWalksEntryOwned<S>, CodecError> {
        Ok(CodecWalksEntryOwned {
            header: self.header,
            body: self.body.try_into_owned_in::<S>()?,
        })
    }

    /// The same projection at the build's default storage profile — growable
    /// where an allocator exists, inline on the heap-free tier.
    pub fn try_into_owned(self) -> Result<CodecWalksEntryOwned, CodecError> {
        self.try_into_owned_in()
    }
}

#[allow(dead_code)]
impl<S: CodecWalksEntryStorage> CodecWalksEntryOwned<S> {
    /// Re-borrow this owned value back into the zero-copy borrowed view —
    /// the inverse of `try_into_owned_in`. `encode` lives only on the
    /// borrowed view (the owned form is read-only), so an owned consumer
    /// reaches it via `as_borrowed` then `encode` / `encode_to_vec`.
    /// Each field is projected by reference — a cheap re-borrow, not a copy.
    pub fn as_borrowed(&self) -> CodecWalksEntryIn<::sce_forge_runtime::codec::Lent<'_, S>> {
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
    pub fn as_borrowed_into<'o>(&'o self, _out: &mut CodecWalksEntryIn<::sce_forge_runtime::codec::Lent<'o, S>>) {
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
    pub fn transcode_in<D: for<'x> CodecWalksEntryFrom<'x>>(&self) -> Result<CodecWalksEntryOwned<D>, CodecError> {
        self.as_borrowed().try_into_owned_in::<D>()
    }
}
