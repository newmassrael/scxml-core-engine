#![doc = "SCE-MAP: codec_walks_handed_entry:12 :: _forge_body"]
// SCE-MAP: codec_walks_handed_entry:12 :: _forge_body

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
use super::codec_walks_run_handed::CodecWalksRunHandedView;

/// A tag `CodecWalksHandedEntry` names no arm for, which its default arm holds: a
/// value inside the 2 bits the tag is read from and outside
/// every arm's tag (docs/adr/0065 §6 R3). A default arm is written with the tag
/// it holds and read back as the default arm, so no tag it holds is refused.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct CodecWalksHandedEntryUnknownTag(u8);

#[allow(dead_code)]
impl CodecWalksHandedEntryUnknownTag {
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

impl ::sce_forge_runtime::codec::UnknownTag for CodecWalksHandedEntryUnknownTag {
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
use super::codec_walks_run_handed::CodecWalksRunHandedOwned;
/// What `CodecWalksHandedEntryIn` and the codecs it holds ask of a storage profile.
#[allow(dead_code)]
pub trait CodecWalksHandedEntryStorage: ::core::fmt::Debug + Clone + PartialEq + super::codec_walks_run_handed::CodecWalksRunHandedStorage {}

impl<S: ::core::fmt::Debug + Clone + PartialEq + super::codec_walks_run_handed::CodecWalksRunHandedStorage> CodecWalksHandedEntryStorage for S {}

/// What `CodecWalksHandedEntryIn<Lent<'a, D>>` asks of the profile `D`: how it holds
/// the lists of `CodecWalksHandedEntry` and of the codecs it holds, since the lent
/// form borrows every byte string and text from the frame (docs/adr/0077 §7).
#[allow(dead_code)]
pub trait CodecWalksHandedEntryLentStorage: ::core::fmt::Debug + Clone + PartialEq + super::codec_walks_run_handed::CodecWalksRunHandedLentStorage {}

impl<D: ::core::fmt::Debug + Clone + PartialEq + super::codec_walks_run_handed::CodecWalksRunHandedLentStorage> CodecWalksHandedEntryLentStorage for D {}

/// What a decode of a frame of the lifetime `'f` asks of a storage profile
/// beside CodecWalksHandedEntryStorage: how it stores each field of that frame.
/// Where the build reads the value by its table, the profile also states
/// itself (CodecWalksHandedEntryStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecWalksHandedEntryFrom<'f>: CodecWalksHandedEntryStorage + super::codec_walks_run_handed::CodecWalksRunHandedFrom<'f> {
    /// Read a `CodecWalksHandedEntryIn` through `cursor` in the form the build
    /// gives it: by its table, or by its printed body.
    #[doc(hidden)]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, after_marker: u8) -> CodecWalksHandedEntryIn<Self>
    where
        Self: Sized;

    /// [`Self::read_by_form`] into `out`, which the read writes over.
    #[doc(hidden)]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecWalksHandedEntryIn<Self>, after_marker: u8)
    where
        Self: Sized;
}

impl<'f, S: CodecWalksHandedEntryStorage + super::codec_walks_run_handed::CodecWalksRunHandedFrom<'f>> CodecWalksHandedEntryFrom<'f> for S {
    #[inline]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, after_marker: u8) -> CodecWalksHandedEntryIn<S> {
        CodecWalksHandedEntryIn::<S>::read(cursor, after_marker)
    }

    #[inline]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecWalksHandedEntryIn<S>, after_marker: u8) {
        CodecWalksHandedEntryIn::<S>::read_into(cursor, out, after_marker);
    }
}

/// What a table of `CodecWalksHandedEntryIn`, or of a codec it holds, asks of a
/// storage profile beside CodecWalksHandedEntryStorage: that the profile and the
/// container of each field state their layouts (docs/adr/0180, D2). The impls
/// that read and write a value by its table ask it, and no public signature
/// does; the profile holds every codec its build keeps printed without it.
#[allow(dead_code)]
pub trait CodecWalksHandedEntryStated: CodecWalksHandedEntryStorage + ::sce_forge_runtime::table::StatedProfile + super::codec_walks_run_handed::CodecWalksRunHandedStated {}

impl<S: CodecWalksHandedEntryStorage + ::sce_forge_runtime::table::StatedProfile + super::codec_walks_run_handed::CodecWalksRunHandedStated> CodecWalksHandedEntryStated for S {}

/// What an encode of `CodecWalksHandedEntryIn` asks of a storage profile beside
/// CodecWalksHandedEntryStorage: that each codec it holds is written at the profile
/// too, and where the build writes the value by its table, that the profile
/// states itself (CodecWalksHandedEntryStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecWalksHandedEntryWrite: CodecWalksHandedEntryStorage + super::codec_walks_run_handed::CodecWalksRunHandedWrite {
    /// Write `value` into `w` in the form the build gives it: by its table,
    /// or by its printed body, with the flags a parent sets where the codec
    /// has any (docs/adr/0180, D5).
    #[doc(hidden)]
    fn write_by_form<K: SceSink>(value: &CodecWalksHandedEntryIn<Self>, w: &mut K, over: &CodecWalksHandedEntryOverrides) -> Result<(), K::Error>
    where
        Self: Sized;
}

impl<S: CodecWalksHandedEntryStorage + super::codec_walks_run_handed::CodecWalksRunHandedWrite> CodecWalksHandedEntryWrite for S {
    #[inline]
    fn write_by_form<K: SceSink>(value: &CodecWalksHandedEntryIn<S>, w: &mut K, over: &CodecWalksHandedEntryOverrides) -> Result<(), K::Error> {
        CodecWalksHandedEntryWire::write_printed_in(value, w, over)
    }
}
// `CodecWalksHandedEntryIn<S>` is the one value this codec has, at the storage
// profile `S` (docs/adr/0077 §7). `CodecWalksHandedEntry<'a>` is it on `Lent`, which
// borrows bytes and text from the frame, and `CodecWalksHandedEntryOwned<S>` names it
// at a profile that holds them.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
pub struct CodecWalksHandedEntryIn<S: CodecWalksHandedEntryStorage> {
    pub header: u8,
    pub body: CodecWalksHandedEntryVariantIn<S>,
}

// No eager form at the default profile: `Lent<'a>` holds each list as `Inline`
// does, and `Inline` holds no list whose protocol states no bound
// (docs/adr/0077 §7). Name the eager form at a profile that holds its lists,
// `CodecWalksHandedEntryIn<Lent<'a, D>>`.

/// The value at a profile that holds its bytes and text, named
/// with the profile: the build's default on the heap-free tier is `Inline`, which
/// holds no field whose protocol states no bound (docs/adr/0077 §7).
#[allow(dead_code)]
pub type CodecWalksHandedEntryOwned<S> = CodecWalksHandedEntryIn<S>;

impl<S: CodecWalksHandedEntryStorage> Default for CodecWalksHandedEntryIn<S> {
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
pub enum CodecWalksHandedEntryVariantIn<S: CodecWalksHandedEntryStorage> {
    CodecWalksUnit(CodecWalksUnit),
    CodecWalksCount(CodecWalksCount),
    CodecWalksRunHanded(CodecWalksRunHandedOwned<S>),
    Default {
        tag: CodecWalksHandedEntryUnknownTag,
        body: CodecWalksUnit,
    },
}


#[allow(dead_code)]
pub type CodecWalksHandedEntryOwnedVariant<S> = CodecWalksHandedEntryVariantIn<S>;

impl<S: CodecWalksHandedEntryStorage> Default for CodecWalksHandedEntryVariantIn<S> {
    fn default() -> Self {
        // RFC variant-default-uniformity: pick the declared default
        // arm (`<sce:arm default="true"/>`) so a freshly-constructed
        // envelope round-trips byte-exactly through `encode() ->
        // decode()` — pairs with the inner codec's `<sce:flag value=>`
        // -baked `Default::default()` to close the dispatch loop.
        Self::CodecWalksUnit(CodecWalksUnit::default())
    }
}

// `CodecWalksHandedEntry` is not a table of its value's layout (docs/adr/0180, D1):
// its caller hands it flag inputs, which no table reads, so every build reads and writes it by its printed body.

#[allow(dead_code)]
impl<S: CodecWalksHandedEntryStorage> CodecWalksHandedEntryIn<S> {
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
    pub fn decode<'f>(cursor: &mut SceCursor<'f>, after_marker: u8) -> Result<Self, CodecError> where S: CodecWalksHandedEntryFrom<'f> {
        let mut _out = Self::default();
        Self::decode_into(cursor, &mut _out, after_marker)?;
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
    pub fn decode_into<'f>(cursor: &mut SceCursor<'f>, _out: &mut Self, after_marker: u8) -> Result<(), CodecError> where S: CodecWalksHandedEntryFrom<'f> {
        cursor.read_frame(|cursor| Self::read_into(cursor, _out, after_marker))
    }

    /// Read the frame through `cursor`, the frame's reader, into `_out`: every
    /// read total, each refusal recorded in the reader and the first of them
    /// the frame's verdict, which the reader says once the frame is read
    /// (docs/adr/0128). A codec that embeds or dispatches to this one reads it
    /// through its own reader, so one frame has one verdict, and through this
    /// one function, out of line where the set reads it from two sites or more
    /// so that no site holds a copy (docs/adr/0136, docs/adr/0137).
    #[inline(never)]
    pub fn read_into<'f>(cursor: &mut SceReader<'f>, _out: &mut Self, after_marker: u8) where S: CodecWalksHandedEntryFrom<'f> {
        // Declared-but-unconsumed flag inputs: defensive suppress per declared
        // `<sce:flag-input>` so codecs that haven't (yet) consumed an
        // input via `present-if` compile cleanly. The validator enforces
        // declaration; consumption is a per-codec design choice.
        let _ = after_marker;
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
                if !matches!(_out.body, CodecWalksHandedEntryVariantIn::CodecWalksUnit(_)) {
                    _out.body = CodecWalksHandedEntryVariantIn::CodecWalksUnit(CodecWalksUnit::default());
                }
                if let CodecWalksHandedEntryVariantIn::CodecWalksUnit(_b) = &mut _out.body {
                    CodecWalksUnit::read_into(cursor, _b);
                }
            }
            1u8 => {
                if !matches!(_out.body, CodecWalksHandedEntryVariantIn::CodecWalksCount(_)) {
                    _out.body = CodecWalksHandedEntryVariantIn::CodecWalksCount(CodecWalksCount::default());
                }
                if let CodecWalksHandedEntryVariantIn::CodecWalksCount(_b) = &mut _out.body {
                    CodecWalksCount::read_into(cursor, _b);
                }
            }
            2u8 => {
                if !matches!(_out.body, CodecWalksHandedEntryVariantIn::CodecWalksRunHanded(_)) {
                    _out.body = CodecWalksHandedEntryVariantIn::CodecWalksRunHanded(CodecWalksRunHandedOwned::<S>::default());
                }
                if let CodecWalksHandedEntryVariantIn::CodecWalksRunHanded(_b) = &mut _out.body {
                    CodecWalksRunHandedOwned::<S>::read_into(cursor, _b, after_marker);
                }
            }
            other => {
                if let CodecWalksHandedEntryVariantIn::Default { tag, .. } = &mut _out.body {
                    *tag = CodecWalksHandedEntryUnknownTag(other);
                } else {
                    _out.body = CodecWalksHandedEntryVariantIn::Default {
                        tag: CodecWalksHandedEntryUnknownTag(other),
                        body: CodecWalksUnit::default(),
                    };
                }
                if let CodecWalksHandedEntryVariantIn::Default { body: _b, .. } = &mut _out.body {
                    CodecWalksUnit::read_into(cursor, _b);
                }
            }
        }
        _out.header = header;

    }

    /// [`Self::read_into`] of a value of its own: a list's entry, which the
    /// list then holds.
    pub fn read<'f>(cursor: &mut SceReader<'f>, after_marker: u8) -> Self where S: CodecWalksHandedEntryFrom<'f> {
        let mut _out = Self::default();
        Self::read_into(cursor, &mut _out, after_marker);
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
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> where S: CodecWalksHandedEntryWrite {
        CodecWalksHandedEntryWire::encode_form(self, w)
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
        pub fn encode_to_vec(&self) -> Vec<u8> where S: CodecWalksHandedEntryWrite {
            let mut _sce_v: Vec<u8> = Vec::new();
            let Ok(()) = self.encode(&mut VecSink::new(&mut _sce_v));
            _sce_v
        }
    }
}

/// The arm of `CodecWalksHandedEntry`'s variant a value holds, each arm's body as the
/// source it says. The tag is not among them: `CodecWalksHandedEntry` derives it from
/// the arm, as it derives a length, and a default arm presents the tag
/// it could not name.
// A default arm's tag is read by the codec that embeds this one and
// derives its own carrier bits from the arm, which not every build uses.
#[allow(dead_code)]
pub enum CodecWalksHandedEntryVariantForm<'s, A0: ?Sized, A1: ?Sized, A2: ?Sized, D: ?Sized> {
    CodecWalksUnit(&'s A0),
    CodecWalksCount(&'s A1),
    CodecWalksRunHanded(&'s A2),
    Default { tag: CodecWalksHandedEntryUnknownTag, body: &'s D },
}

impl<'s, A0: ?Sized, A1: ?Sized, A2: ?Sized, D: ?Sized> CodecWalksHandedEntryVariantForm<'s, A0, A1, A2, D> {
    /// The tag of the arm this is: the value the document gives a known
    /// arm, and the tag a default arm holds. It is the tag the encode
    /// writes, or the one a caller hands the decode for a variant whose
    /// wire form carries none.
    pub fn tag(&self) -> u8 {
        match self {
            Self::CodecWalksUnit(_) => 0,
            Self::CodecWalksCount(_) => 1,
            Self::CodecWalksRunHanded(_) => 2,
            Self::Default { tag, .. } => tag.get(),
        }
    }
}

/// Flags of `CodecWalksHandedEntry` a parent sets in place of the ones a value presents:
/// the end flag of a chain whose entries are `CodecWalksHandedEntry`, which the chain
/// derives from where an entry stands.
#[doc(hidden)]
#[derive(Debug, Default, Clone, Copy)]
pub struct CodecWalksHandedEntryOverrides {
    /// The `M` flag of `header`, when a parent sets it.
    pub header_m: Option<bool>,
    /// The `Z` flag of `header`, when a parent sets it.
    pub header_z: Option<bool>,
}

#[allow(dead_code)]
impl CodecWalksHandedEntryOverrides {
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
/// What a value of `CodecWalksHandedEntry` says beside the arm of its variant: its
/// presented fields, which the entry of an arm (`CodecWalksHandedEntryWire::encode_{arm}`)
/// reads apart from the arm's body (docs/adr/0171).
/// The codec's writer reads each accessor once where the value lies and
/// builds no parts (docs/adr/0232). A consumer's type implements it, as
/// the codec's own value, view and parts do. A length, a count or the
/// flag a gated field is announced by is not among them; the encode
/// computes those from what is.
pub trait CodecWalksHandedEntryEnvelopeSource {
    /// The `header` field.
    fn header(&self) -> u8;
}

/// What a value of `CodecWalksHandedEntry` says: its presented fields
/// ([`CodecWalksHandedEntryEnvelopeSource`]) and the arm of its variant it holds, each
/// arm's body a source of the arm's codec.
pub trait CodecWalksHandedEntrySource: CodecWalksHandedEntryEnvelopeSource {
    /// The arm of the variant this value holds.
    fn body(&self) -> CodecWalksHandedEntryVariantForm<'_, impl super::codec_walks_unit::CodecWalksUnitForm, impl super::codec_walks_count::CodecWalksCountForm, impl super::codec_walks_run_handed::CodecWalksRunHandedForm, impl super::codec_walks_unit::CodecWalksUnitForm>;

    /// [`Self::write_form`] with the flags a parent sets in place of the
    /// ones the value holds.
    #[doc(hidden)]
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecWalksHandedEntryOverrides) -> Result<(), K::Error> {
        CodecWalksHandedEntryWire::write_printed_in(self, w, over)
    }

    /// Write the value into `w` by the codec's printed body, which reads
    /// each accessor where the value lies. A parent writes a value it
    /// holds through this, whatever type holds it.
    #[doc(hidden)]
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        self.write_form_in(w, &CodecWalksHandedEntryOverrides::default())
    }
}

#[doc(hidden)]
pub use self::CodecWalksHandedEntryEnvelopeSource as CodecWalksHandedEntryEnvelopeForm;

#[doc(hidden)]
pub use self::CodecWalksHandedEntrySource as CodecWalksHandedEntryForm;

impl<T: CodecWalksHandedEntryEnvelopeForm + ?Sized> CodecWalksHandedEntryEnvelopeForm for &T {
    fn header(&self) -> u8 {
        (**self).header()
    }
}

impl<T: CodecWalksHandedEntryForm + ?Sized> CodecWalksHandedEntryForm for &T {
    fn body(&self) -> CodecWalksHandedEntryVariantForm<'_, impl super::codec_walks_unit::CodecWalksUnitForm, impl super::codec_walks_count::CodecWalksCountForm, impl super::codec_walks_run_handed::CodecWalksRunHandedForm, impl super::codec_walks_unit::CodecWalksUnitForm> {
        (**self).body()
    }
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecWalksHandedEntryOverrides) -> Result<(), K::Error> {
        (**self).write_form_in(w, over)
    }
}

/// The arm of `CodecWalksHandedEntry`'s variant that [`CodecWalksHandedEntryParts`] holds, its body in place.
// The arms hold bodies of different sizes in place, as the value's enum
// does, which a table reads by its layout.
#[allow(dead_code, clippy::large_enum_variant)]
#[repr(C, u8)]
#[derive(Debug, Clone)]
pub enum CodecWalksHandedEntryPartsBody<'a> {
    CodecWalksUnit(super::codec_walks_unit::CodecWalksUnitParts) = 0,
    CodecWalksCount(super::codec_walks_count::CodecWalksCountParts) = 1,
    CodecWalksRunHanded(super::codec_walks_run_handed::CodecWalksRunHandedParts<'a>) = 2,
    /// The tag the grammar could not name, and the body it holds.
    Default { tag: CodecWalksHandedEntryUnknownTag, body: super::codec_walks_unit::CodecWalksUnitParts } = 3,
}

/// A value of `CodecWalksHandedEntry` held in the types a caller already has, which the
/// encode alone reads (docs/adr/0180, D5): each list a slice of its
/// entries' parts within its bound, each body its own parts in place and
/// each byte string a run of slices. It is one form of the value, written
/// by the codec's source trait as a consumer's own value is
/// (docs/adr/0232).
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecWalksHandedEntryParts<'a> {
    /// The `header` field.
    pub header: u8,
    /// The arm of the variant this value holds.
    pub body: CodecWalksHandedEntryPartsBody<'a>,
}

/// The fields of [`CodecWalksHandedEntryParts`] beside the arm of the variant, in the same
/// types: what the entry of an arm is handed with that arm's body
/// (docs/adr/0171).
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecWalksHandedEntryEnvelopeParts {
    /// The `header` field.
    pub header: u8,
}

impl<'a> CodecWalksHandedEntryEnvelopeForm for CodecWalksHandedEntryParts<'a> {
    fn header(&self) -> u8 {
        self.header
    }
}

impl<'a> CodecWalksHandedEntryForm for CodecWalksHandedEntryParts<'a> {
    fn body(&self) -> CodecWalksHandedEntryVariantForm<'_, impl super::codec_walks_unit::CodecWalksUnitForm, impl super::codec_walks_count::CodecWalksCountForm, impl super::codec_walks_run_handed::CodecWalksRunHandedForm, impl super::codec_walks_unit::CodecWalksUnitForm> {
        match &self.body {
            CodecWalksHandedEntryPartsBody::CodecWalksUnit(_b) => CodecWalksHandedEntryVariantForm::CodecWalksUnit(_b),
            CodecWalksHandedEntryPartsBody::CodecWalksCount(_b) => CodecWalksHandedEntryVariantForm::CodecWalksCount(_b),
            CodecWalksHandedEntryPartsBody::CodecWalksRunHanded(_b) => CodecWalksHandedEntryVariantForm::CodecWalksRunHanded(_b),
            CodecWalksHandedEntryPartsBody::Default { tag, body } => CodecWalksHandedEntryVariantForm::Default { tag: *tag, body },
        }
    }
}

impl CodecWalksHandedEntryEnvelopeForm for CodecWalksHandedEntryEnvelopeParts {
    fn header(&self) -> u8 {
        self.header
    }
}

#[allow(dead_code)]
impl<'a> CodecWalksHandedEntryParts<'a> {
    /// Encode the parts into the caller-owned sink: the bytes the codec's
    /// `encode` writes for the value they hold, by the form the build gives
    /// the codec.
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecWalksHandedEntryWire::encode_form(self, w)
    }
}

#[allow(dead_code)]
impl<'a> CodecWalksHandedEntryParts<'a> {
    /// The least value of `CodecWalksHandedEntry`'s parts: every number zero, every
    /// element a gate decides absent, every list, byte string and text
    /// empty, each body its own least value and the arm of the variant
    /// whose body has one (docs/adr/0180, amendment of 2026-12-13). A
    /// constant, which a writer fills a place no read reads with, as a
    /// slot of a list it stages: the build decided each fact a
    /// constructor of it would check.
    pub const VACANT: Self = Self {
        header: 0,
        body: CodecWalksHandedEntryPartsBody::CodecWalksUnit(<super::codec_walks_unit::CodecWalksUnitParts>::VACANT),
    };
}

impl<S: CodecWalksHandedEntryWrite> CodecWalksHandedEntryEnvelopeForm for CodecWalksHandedEntryOwned<S> {
    fn header(&self) -> u8 {
        self.header
    }
}

impl<S: CodecWalksHandedEntryWrite> CodecWalksHandedEntryForm for CodecWalksHandedEntryOwned<S> {
    fn body(&self) -> CodecWalksHandedEntryVariantForm<'_, impl super::codec_walks_unit::CodecWalksUnitForm, impl super::codec_walks_count::CodecWalksCountForm, impl super::codec_walks_run_handed::CodecWalksRunHandedForm, impl super::codec_walks_unit::CodecWalksUnitForm> {
        match &self.body {
            CodecWalksHandedEntryOwnedVariant::CodecWalksUnit(_b) => CodecWalksHandedEntryVariantForm::CodecWalksUnit(_b),
            CodecWalksHandedEntryOwnedVariant::CodecWalksCount(_b) => CodecWalksHandedEntryVariantForm::CodecWalksCount(_b),
            CodecWalksHandedEntryOwnedVariant::CodecWalksRunHanded(_b) => CodecWalksHandedEntryVariantForm::CodecWalksRunHanded(_b),
            CodecWalksHandedEntryOwnedVariant::Default { tag, body } => CodecWalksHandedEntryVariantForm::Default { tag: *tag, body },
        }
    }
}

impl<'a> CodecWalksHandedEntryEnvelopeForm for CodecWalksHandedEntryView<'a> {
    fn header(&self) -> u8 {
        self.header
    }
}

impl<'a> CodecWalksHandedEntryForm for CodecWalksHandedEntryView<'a> {
    fn body(&self) -> CodecWalksHandedEntryVariantForm<'_, impl super::codec_walks_unit::CodecWalksUnitForm, impl super::codec_walks_count::CodecWalksCountForm, impl super::codec_walks_run_handed::CodecWalksRunHandedForm, impl super::codec_walks_unit::CodecWalksUnitForm> {
        match &self.body {
            CodecWalksHandedEntryViewVariant::CodecWalksUnit(_b) => CodecWalksHandedEntryVariantForm::CodecWalksUnit(_b),
            CodecWalksHandedEntryViewVariant::CodecWalksCount(_b) => CodecWalksHandedEntryVariantForm::CodecWalksCount(_b),
            CodecWalksHandedEntryViewVariant::CodecWalksRunHanded(_b) => CodecWalksHandedEntryVariantForm::CodecWalksRunHanded(_b),
            CodecWalksHandedEntryViewVariant::Default { tag, body } => CodecWalksHandedEntryVariantForm::Default { tag: *tag, body },
        }
    }
}

/// The codec `CodecWalksHandedEntry` itself: what writes a form of its value (its value,
/// its view or its parts, [`CodecWalksHandedEntryParts`]), holding no value and naming no
/// storage profile. A parent and every form write through it, so a
/// profile that cannot hold some field is never asked for here
/// (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecWalksHandedEntryWire;

#[allow(dead_code)]
impl CodecWalksHandedEntryWire {
    /// Encode the value `src` holds into the caller-owned sink: the bytes
    /// `CodecWalksHandedEntry::encode` writes for it. A length, a count or a gate flag is
    /// computed from what
    /// `src` holds. Every value `src` can hold has a frame, so the
    /// only error is the sink's (docs/adr/0065).
    pub fn encode_form<S: CodecWalksHandedEntryForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed(src, w)
    }

    /// The flag-input `after_marker` that `src` says: the input the arm it holds says, and `None` from an arm that does not read it.
    /// A parent hands the decode this bit and derives it from here for the
    /// encode.
    pub fn input_after_marker<S: CodecWalksHandedEntryForm + ?Sized>(src: &S) -> Option<bool> {
        match CodecWalksHandedEntryForm::body(src) { CodecWalksHandedEntryVariantForm::CodecWalksRunHanded(_b) => Some(super::codec_walks_run_handed::CodecWalksRunHandedWire::input_after_marker(_b)), _ => None, }
    }

    /// The tag of the arm `src` holds ([`CodecWalksHandedEntryVariantForm::tag`]).
    pub fn tag_of<S: CodecWalksHandedEntryForm + ?Sized>(src: &S) -> u8 {
        src.body().tag()
    }

    /// [`Self::encode_form`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_printed<S: CodecWalksHandedEntryForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed_in(src, w, &CodecWalksHandedEntryOverrides::default())
    }

    /// [`Self::write_printed`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    #[inline(never)]
    pub fn write_printed_in<S: CodecWalksHandedEntryForm + ?Sized, K: SceSink>(src: &S, w: &mut K, over: &CodecWalksHandedEntryOverrides) -> Result<(), K::Error> {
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
            CodecWalksHandedEntryVariantForm::CodecWalksUnit(_b) => super::codec_walks_unit::CodecWalksUnitForm::write_form(_b, w)?,
            CodecWalksHandedEntryVariantForm::CodecWalksCount(_b) => super::codec_walks_count::CodecWalksCountForm::write_form(_b, w)?,
            CodecWalksHandedEntryVariantForm::CodecWalksRunHanded(_b) => super::codec_walks_run_handed::CodecWalksRunHandedForm::write_form(_b, w)?,
            CodecWalksHandedEntryVariantForm::Default { body: _b, .. } => super::codec_walks_unit::CodecWalksUnitForm::write_form(_b, w)?,
        }
        Ok(())
    }

    /// The bytes [`Self::encode_form`] writes for `src`, found without
    /// writing them: the sum of the widths of its fields, each codec it
    /// holds by its own `size_of` (docs/adr/0200).
    #[inline]
    pub fn size_of<S: CodecWalksHandedEntryForm + ?Sized>(src: &S) -> usize {
        Self::size_of_in(src, &CodecWalksHandedEntryOverrides::default())
    }

    /// [`Self::size_of`] with the flags a parent sets in place of the
    /// ones `src` holds, the size of `write_printed_in`.
    #[allow(unused_variables, unused_assignments)]
    pub fn size_of_in<S: CodecWalksHandedEntryForm + ?Sized>(src: &S, over: &CodecWalksHandedEntryOverrides) -> usize {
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
            CodecWalksHandedEntryVariantForm::CodecWalksUnit(_b) => super::codec_walks_unit::CodecWalksUnitWire::size_of(_b),
            CodecWalksHandedEntryVariantForm::CodecWalksCount(_b) => super::codec_walks_count::CodecWalksCountWire::size_of(_b),
            CodecWalksHandedEntryVariantForm::CodecWalksRunHanded(_b) => super::codec_walks_run_handed::CodecWalksRunHandedWire::size_of(_b),
            CodecWalksHandedEntryVariantForm::Default { body: _b, .. } => super::codec_walks_unit::CodecWalksUnitWire::size_of(_b),
        };
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecWalksHandedEntryPartsBody::CodecWalksUnit`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_walks_unit<S: CodecWalksHandedEntryEnvelopeForm + ?Sized, B: super::codec_walks_unit::CodecWalksUnitForm + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_walks_unit(src, body, w)
    }

    /// [`Self::encode_codec_walks_unit`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_walks_unit<S: CodecWalksHandedEntryEnvelopeForm + ?Sized, B: super::codec_walks_unit::CodecWalksUnitForm + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_walks_unit_in(src, body, w, &CodecWalksHandedEntryOverrides::default())
    }

    /// [`Self::write_codec_walks_unit`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_walks_unit_in<S: CodecWalksHandedEntryEnvelopeForm + ?Sized, B: super::codec_walks_unit::CodecWalksUnitForm + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K, over: &CodecWalksHandedEntryOverrides) -> Result<(), K::Error> {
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
    pub fn count_codec_walks_unit<S: CodecWalksHandedEntryEnvelopeForm + ?Sized, B: super::codec_walks_unit::CodecWalksUnitForm + ?Sized>(src: &S, body: &B) -> usize {
        let over = &CodecWalksHandedEntryOverrides::default();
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
    /// the arm `CodecWalksHandedEntryPartsBody::CodecWalksCount`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_walks_count<S: CodecWalksHandedEntryEnvelopeForm + ?Sized, B: super::codec_walks_count::CodecWalksCountForm + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_walks_count(src, body, w)
    }

    /// [`Self::encode_codec_walks_count`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_walks_count<S: CodecWalksHandedEntryEnvelopeForm + ?Sized, B: super::codec_walks_count::CodecWalksCountForm + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_walks_count_in(src, body, w, &CodecWalksHandedEntryOverrides::default())
    }

    /// [`Self::write_codec_walks_count`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_walks_count_in<S: CodecWalksHandedEntryEnvelopeForm + ?Sized, B: super::codec_walks_count::CodecWalksCountForm + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K, over: &CodecWalksHandedEntryOverrides) -> Result<(), K::Error> {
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
    pub fn count_codec_walks_count<S: CodecWalksHandedEntryEnvelopeForm + ?Sized, B: super::codec_walks_count::CodecWalksCountForm + ?Sized>(src: &S, body: &B) -> usize {
        let over = &CodecWalksHandedEntryOverrides::default();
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
    /// the arm `CodecWalksHandedEntryPartsBody::CodecWalksRunHanded`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_walks_run_handed<S: CodecWalksHandedEntryEnvelopeForm + ?Sized, B: super::codec_walks_run_handed::CodecWalksRunHandedForm + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_walks_run_handed(src, body, w)
    }

    /// [`Self::encode_codec_walks_run_handed`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_walks_run_handed<S: CodecWalksHandedEntryEnvelopeForm + ?Sized, B: super::codec_walks_run_handed::CodecWalksRunHandedForm + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_walks_run_handed_in(src, body, w, &CodecWalksHandedEntryOverrides::default())
    }

    /// [`Self::write_codec_walks_run_handed`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_walks_run_handed_in<S: CodecWalksHandedEntryEnvelopeForm + ?Sized, B: super::codec_walks_run_handed::CodecWalksRunHandedForm + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K, over: &CodecWalksHandedEntryOverrides) -> Result<(), K::Error> {
        let _d_header_enc: u8 = 2;
        let mut _c_header: u8 = (src.header() & !0x60) | (_d_header_enc << 5);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x10) | (u8::from(_o) << 4);
        }
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        w.write_u8(_c_header)?;
        super::codec_walks_run_handed::CodecWalksRunHandedForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_walks_run_handed`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_walks_run_handed<S: CodecWalksHandedEntryEnvelopeForm + ?Sized, B: super::codec_walks_run_handed::CodecWalksRunHandedForm + ?Sized>(src: &S, body: &B) -> usize {
        let over = &CodecWalksHandedEntryOverrides::default();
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
        _n += super::codec_walks_run_handed::CodecWalksRunHandedWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the default arm, whose tag is `tag`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_default<S: CodecWalksHandedEntryEnvelopeForm + ?Sized, B: super::codec_walks_unit::CodecWalksUnitForm + ?Sized, K: SceSink>(src: &S, tag: CodecWalksHandedEntryUnknownTag, body: &B, w: &mut K) -> Result<(), K::Error> {
        Self::write_default(src, tag, body, w)
    }

    /// [`Self::encode_default`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_default<S: CodecWalksHandedEntryEnvelopeForm + ?Sized, B: super::codec_walks_unit::CodecWalksUnitForm + ?Sized, K: SceSink>(src: &S, tag: CodecWalksHandedEntryUnknownTag, body: &B, w: &mut K) -> Result<(), K::Error> {
        Self::write_default_in(src, tag, body, w, &CodecWalksHandedEntryOverrides::default())
    }

    /// [`Self::write_default`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_default_in<S: CodecWalksHandedEntryEnvelopeForm + ?Sized, B: super::codec_walks_unit::CodecWalksUnitForm + ?Sized, K: SceSink>(src: &S, tag: CodecWalksHandedEntryUnknownTag, body: &B, w: &mut K, over: &CodecWalksHandedEntryOverrides) -> Result<(), K::Error> {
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
    pub fn count_default<S: CodecWalksHandedEntryEnvelopeForm + ?Sized, B: super::codec_walks_unit::CodecWalksUnitForm + ?Sized>(src: &S, tag: CodecWalksHandedEntryUnknownTag, body: &B) -> usize {
        let over = &CodecWalksHandedEntryOverrides::default();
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

impl<S: CodecWalksHandedEntryForm + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S> for CodecWalksHandedEntryWire {
    type Error<E> = E;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> where CodecError: From<K::Error> {
        <S as CodecWalksHandedEntryForm>::write_form(src, w)
    }

    #[inline]
    fn size(src: &S) -> Result<usize, Self::Error<::core::convert::Infallible>> {
        Ok(Self::size_of(src))
    }
}

#[allow(dead_code)]
impl CodecWalksHandedEntryWire {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: CodecWalksHandedEntryForm + ?Sized>(src: &S) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: CodecWalksHandedEntryForm + ?Sized>(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        <S as CodecWalksHandedEntryForm>::write_form(src, &mut sink)?;
        Ok(sink.position())
    }
}


// ── View (ADR 0049) ──────────────────────────────────────────────────
/// What a read of `CodecWalksHandedEntryView` asks of the hook it shows each chain entry to
/// (docs/adr/0171): a `ChainHook` of the entry of every chain the read reaches, this
/// codec's and those of every codec it reads. Every type that is all of them is one,
/// `()` among them. The view's table shows each entry it reads to the `ChainHook` of
/// the entry's type, which the trait answers (docs/adr/0180, D4).
#[allow(dead_code)]
pub trait CodecWalksHandedEntryHook<'f>: super::codec_walks_unit::CodecWalksUnitHook<'f> + super::codec_walks_count::CodecWalksCountHook<'f> + super::codec_walks_run_handed::CodecWalksRunHandedHook<'f> {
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
        if let Some(shown) = <Self as super::codec_walks_run_handed::CodecWalksRunHandedHook<'f>>::show_table_entry(self, site, bytes, entry) {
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
            || <Self as super::codec_walks_run_handed::CodecWalksRunHandedHook<'f>>::read_table_body(self, reader, admit, entry_of, rank, entry)
    }
}

impl<'f, H: ?Sized> CodecWalksHandedEntryHook<'f> for H where H: super::codec_walks_unit::CodecWalksUnitHook<'f> + super::codec_walks_count::CodecWalksCountHook<'f> + super::codec_walks_run_handed::CodecWalksRunHandedHook<'f> {}

/// A `CodecWalksHandedEntryHook` as the hook the table of `CodecWalksHandedEntryView` shows each chain entry to
/// (docs/adr/0180, D4): each entry is shown to the `ChainHook` of its type, as the
/// printed read shows it.
#[allow(dead_code)]
pub struct CodecWalksHandedEntryTableHook<'h, H: ?Sized>(pub &'h mut H);

impl<'f, H: ?Sized + CodecWalksHandedEntryHook<'f>> ::sce_forge_runtime::table::TableHook<'f> for CodecWalksHandedEntryTableHook<'_, H> {
    fn entry(
        &mut self,
        site: ::sce_forge_runtime::codec::ChainSite,
        bytes: &'f [u8],
        entry: ::sce_forge_runtime::table::ShownEntry<'_, 'f>,
    ) -> Result<(), ::sce_forge_runtime::codec::EntryRefused> {
        <H as CodecWalksHandedEntryHook<'f>>::show_table_entry(self.0, site, bytes, entry).unwrap_or(Ok(()))
    }

    fn read_body(
        &mut self,
        reader: &mut ::sce_forge_runtime::codec::SceReader<'f>,
        admit: &::sce_forge_runtime::codec::ChainAdmit,
        entry_of: (&'static ::sce_forge_runtime::codec::ChainSite, u64),
        rank: Option<u32>,
        entry: &'f [u8],
    ) {
        <H as CodecWalksHandedEntryHook<'f>>::read_table_body(self.0, reader, admit, entry_of, rank, entry);
    }
}

/// How a list of `CodecWalksHandedEntry` reads its entries when it carries nothing from one
/// entry to the next: one walk for every such list of every codec.
#[allow(dead_code)]
pub struct CodecWalksHandedEntryWalk;

impl ::sce_forge_runtime::codec::ListWalk<1> for CodecWalksHandedEntryWalk {
    type Entry<'b> = CodecWalksHandedEntryView<'b>;

    #[inline(always)]
    fn read<'b>(_r: &mut SceReader<'b>, _a: &[u8; 1]) -> Self::Entry<'b> {
        CodecWalksHandedEntryView::read_with(_r, _a[0], &mut ())
    }

    fn advance(_e: &Self::Entry<'_>, _s: &mut [u8; 1]) {  }
}

impl<'f, H: CodecWalksHandedEntryHook<'f>> ::sce_forge_runtime::codec::ListWalkWith<'f, H, 1> for CodecWalksHandedEntryWalk {
    #[inline(always)]
    fn read_into_with(_r: &mut SceReader<'f>, _out: &mut Self::Entry<'f>, _a: &[u8; 1], _h: &mut H) {
        CodecWalksHandedEntryView::read_into_with(_r, _out, _a[0], _h);
    }
}

/// The number each carrier of `CodecWalksHandedEntry` holds, by its place among its
/// fields: what the scan of a chain of it reads its rule's ranges off
/// (docs/adr/0173).
impl<'a> ::sce_forge_runtime::codec::EntryCarriers for CodecWalksHandedEntryView<'a> {
    #[inline]
    fn carrier(&self, field: u8) -> u64 {
        match field {
            0 => u64::from(self.header),
            _ => 0,
        }
    }
}
// `CodecWalksHandedEntryView` is what a decode of `CodecWalksHandedEntry` learned, not a
// copy of what the wire repeated: a scalar, a string or a bytes field is held
// as `CodecWalksHandedEntry` holds it, an embedded body or a variant arm as its
// own view, and a bounded list as the frame it was read from, how many entries
// it holds and what a walk needs to read them again (`ListView`). Its size
// depends on the number of fields and not on any `sce:max-count`, so moving
// one copies a few words however long its lists may be. `decode` refuses the
// frames `CodecWalksHandedEntry::decode` refuses, with the same error: the entries
// are decoded once to check them, and a walk afterwards cannot fail.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq)]
pub enum CodecWalksHandedEntryViewVariant<'a> {
    CodecWalksUnit(CodecWalksUnitView),
    CodecWalksCount(CodecWalksCountView),
    CodecWalksRunHanded(CodecWalksRunHandedView<'a>),
    Default {
        tag: CodecWalksHandedEntryUnknownTag,
        body: CodecWalksUnitView,
    },
}

impl<'a> Default for CodecWalksHandedEntryViewVariant<'a> {
    fn default() -> Self {
        Self::CodecWalksUnit(CodecWalksUnitView::default())
    }
}

#[allow(dead_code)]
#[repr(C)]
#[derive(Default, Debug, Clone, PartialEq)]
pub struct CodecWalksHandedEntryView<'a> {
    pub header: u8,
    pub body: CodecWalksHandedEntryViewVariant<'a>,
}
#[allow(dead_code)]
impl<'a> CodecWalksHandedEntryView<'a> {
    /// A view with every field at its own type's [`Default`]: the destination
    /// [`Self::decode_into`] fills.
    pub fn new() -> Self {
        Self::default()
    }

    /// Decode the next frame from `cursor`: the bytes, the bounds and the
    /// errors of [`CodecWalksHandedEntryIn::decode`], held as a view. On success the
    /// cursor advances past the consumed bytes; on a refusal it does not move.
    /// The view is the value its read builds, answered as it is: no default of
    /// it is made first and copied over (docs/adr/0137).
    pub fn decode(cursor: &mut SceCursor<'a>, after_marker: u8) -> Result<Self, CodecError> {
        cursor.read_frame(|cursor| Self::read(cursor, after_marker))
    }

    /// [`Self::decode`] into a destination the caller owns, read where it
    /// stands ([`Self::read_into`]): no view is built elsewhere and copied in
    /// (docs/adr/0227). On `Err`, `_out` holds what the reads made of the
    /// frame and is not to be read.
    pub fn decode_into(cursor: &mut SceCursor<'a>, _out: &mut Self, after_marker: u8) -> Result<(), CodecError> {
        cursor.read_frame(|cursor| Self::read_into(cursor, _out, after_marker))
    }

    /// Read the frame through `cursor`, the frame's reader, as a view: the
    /// view's default read into by [`Self::read_into`], the one body of a view
    /// that holds a body, an arm of its variant or an embedded body, read where
    /// it stands (docs/adr/0227, amendment of 2026-12-13). Every read is total,
    /// each refusal is recorded in the reader and the first of them is the
    /// frame's verdict.
    pub fn read(cursor: &mut SceReader<'a>, after_marker: u8) -> Self {
        let mut _out = Self::default();
        Self::read_into(cursor, &mut _out, after_marker);
        _out
    }

    /// [`Self::read`], under the name every view reads with a chain hook
    /// (docs/adr/0130): no read of this view reaches a chain, so `_hook` is
    /// shown nothing and the read is one body whatever the hook
    /// (docs/adr/0195).
    #[inline(always)]
    pub fn read_with<H: CodecWalksHandedEntryHook<'a>>(cursor: &mut SceReader<'a>, after_marker: u8, _hook: &mut H) -> Self {
        Self::read(cursor, after_marker)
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
    pub fn read_into(cursor: &mut SceReader<'a>, _out: &mut Self, after_marker: u8) {
        let _hook = &mut ();
        // Declared-but-unconsumed flag inputs: defensive suppress per declared
        // `<sce:flag-input>` so codecs that haven't (yet) consumed an
        // input via `present-if` compile cleanly. The validator enforces
        // declaration; consumption is a per-codec design choice.
        let _ = after_marker;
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
            0u8 => _out.body = CodecWalksHandedEntryViewVariant::CodecWalksUnit(CodecWalksUnitView::read_with(cursor, _hook)),
            1u8 => {
                if !matches!(_out.body, CodecWalksHandedEntryViewVariant::CodecWalksCount(_)) {
                    _out.body = CodecWalksHandedEntryViewVariant::CodecWalksCount(CodecWalksCountView::default());
                }
                if let CodecWalksHandedEntryViewVariant::CodecWalksCount(_b) = &mut _out.body {
                    CodecWalksCountView::read_into_with(cursor, _b, _hook);
                }
            }
            2u8 => _out.body = CodecWalksHandedEntryViewVariant::CodecWalksRunHanded(CodecWalksRunHandedView::read_with(cursor, after_marker, _hook)),
            other => _out.body = CodecWalksHandedEntryViewVariant::Default {
                tag: CodecWalksHandedEntryUnknownTag(other),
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
    pub fn read_into_with<H: CodecWalksHandedEntryHook<'a>>(cursor: &mut SceReader<'a>, _out: &mut Self, after_marker: u8, _hook: &mut H) {
        Self::read_into(cursor, _out, after_marker);
    }

    /// [`Self::decode_into`] with each chain entry shown to `hook`
    /// ([`Self::read_into_with`]), read where `_out` stands
    /// (docs/adr/0227); the frame's verdict is the first refusal, the hook's
    /// among them.
    pub fn decode_with<H: CodecWalksHandedEntryHook<'a>>(cursor: &mut SceCursor<'a>, _out: &mut Self, after_marker: u8, hook: &mut H) -> Result<(), CodecError> {
        cursor.read_frame(|cursor| Self::read_into_with(cursor, _out, after_marker, hook))
    }

    /// Fill `_out`, the builder form [`CodecWalksHandedEntryIn`] a sender fills and
    /// encodes, with what this view says: every field, each embedded body, the
    /// variant arm, and each list entry as the walk yields it, built in the
    /// destination where it will live. Fails only where the destination cannot
    /// hold it, which a destination of the same declared bounds does.
    // The name every view's method has (ADR 0049), which borrows because a
    // view is read, not consumed. Clippy leaves an exported method's name
    // alone; a crate that includes this module privately is asked to rename
    // it, and the one name is what lets a codec reach every view it holds.
    #[allow(clippy::wrong_self_convention)]
    pub fn into_builder<D>(&self, _out: &mut CodecWalksHandedEntryIn<::sce_forge_runtime::codec::Lent<'a, D>>) -> Result<(), CodecError> where D: CodecWalksHandedEntryLentStorage {
        _out.header = self.header;
        match &self.body {
            CodecWalksHandedEntryViewVariant::CodecWalksUnit(_b) => {
                _out.body = CodecWalksHandedEntryVariantIn::CodecWalksUnit(Default::default());
                if let CodecWalksHandedEntryVariantIn::CodecWalksUnit(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecWalksHandedEntryViewVariant::CodecWalksCount(_b) => {
                _out.body = CodecWalksHandedEntryVariantIn::CodecWalksCount(Default::default());
                if let CodecWalksHandedEntryVariantIn::CodecWalksCount(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecWalksHandedEntryViewVariant::CodecWalksRunHanded(_b) => {
                _out.body = CodecWalksHandedEntryVariantIn::CodecWalksRunHanded(Default::default());
                if let CodecWalksHandedEntryVariantIn::CodecWalksRunHanded(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecWalksHandedEntryViewVariant::Default { tag, body } => {
                _out.body = CodecWalksHandedEntryVariantIn::Default {
                    tag: *tag,
                    body: Default::default(),
                };
                if let CodecWalksHandedEntryVariantIn::Default { body: _o, .. } = &mut _out.body {
                    body.into_builder(_o)?;
                }
            }
        }
        Ok(())
    }


    /// Encode what this view says into the caller-owned sink: the bytes
    /// [`CodecWalksHandedEntryIn::encode`] writes for the value [`Self::into_builder`]
    /// fills, written straight from the view, walking each list, without the
    /// builder. It writes the canonical wire, not the frame the view was decoded
    /// from, so a frame `decode` accepted in a form that is not canonical is
    /// not passed on as it came.
    pub fn encode<S: SceSink>(&self, w: &mut S) -> Result<(), S::Error> {
        CodecWalksHandedEntryWire::encode_form(self, w)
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
// `CodecWalksHandedEntry<'a>` above is a zero-copy view borrowing the decode
// buffer. Consumers that persist a decoded value beyond the buffer's
// lifetime — including the self-contained bounded-collection that stores
// elements by value — call `.try_into_owned()` for this lifetime-free
// `CodecWalksHandedEntryOwned`. The rkyv-style Archived(borrowed) ↔ native
// (owned) split, both generated from the one SCXML source (SSOT).
//
// The owned form is parameterised by a storage profile rather than fixed at
// build-configuration time: `CodecWalksHandedEntryOwned<Heap>` holds growable
// containers with the declared capacities advisory, `CodecWalksHandedEntryOwned<Inline>`
// holds every field inline at its declared capacity and never allocates, and
// both exist in the same binary. `CodecWalksHandedEntryOwned` alone is the build's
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
// `let v: CodecWalksHandedEntryOwned = CodecWalksHandedEntryOwned { .. };`
// — because the fields reach the profile through its associated container
// types, which cannot be run backwards to recover the profile from a value.
// Naming it once is also what lets each field's container infer, so no call
// site repeats a capacity. A capacity is not in this file at all except as
// what `Inline` holds: a deployment answers for the same tags from its own.

#[allow(dead_code)]
impl<'a, D> CodecWalksHandedEntryVariantIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecWalksHandedEntryLentStorage {
    /// Deep-copy this borrowed variant body into its owned mirror at the
    /// given storage profile. Fallible because a borrowed arm body's own
    /// projection re-checks its declared capacities (the same bounds decode
    /// enforces) — on the growable profile no check can fire.
    pub fn try_into_owned_in<S: CodecWalksHandedEntryFrom<'a>>(self) -> Result<CodecWalksHandedEntryOwnedVariant<S>, CodecError> {
        Ok(match self {
            Self::CodecWalksUnit(_b) => CodecWalksHandedEntryOwnedVariant::CodecWalksUnit(_b),
            Self::CodecWalksCount(_b) => CodecWalksHandedEntryOwnedVariant::CodecWalksCount(_b),
            Self::CodecWalksRunHanded(_b) => CodecWalksHandedEntryOwnedVariant::CodecWalksRunHanded(_b.try_into_owned_in::<S>()?),
            Self::Default { tag, body } => CodecWalksHandedEntryOwnedVariant::Default { tag, body },
        })
    }
}

#[allow(dead_code)]
impl<S: CodecWalksHandedEntryStorage> CodecWalksHandedEntryOwnedVariant<S> {
    /// Re-borrow this owned variant body back into its borrowed mirror —
    /// the inverse of the projection above. Reuses the borrowed view's
    /// single `encode`; the owned form deliberately carries no encode of
    /// its own.
    pub fn try_as_borrowed(&self) -> Result<CodecWalksHandedEntryVariantIn<::sce_forge_runtime::codec::Lent<'_, S>>, CodecError> {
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
    pub fn try_as_borrowed_into<'o>(&'o self, _out: &mut CodecWalksHandedEntryVariantIn<::sce_forge_runtime::codec::Lent<'o, S>>) -> Result<(), CodecError> {
        match self {
            CodecWalksHandedEntryOwnedVariant::CodecWalksUnit(_b) => {
                *_out = CodecWalksHandedEntryVariantIn::CodecWalksUnit(Default::default());
                if let CodecWalksHandedEntryVariantIn::CodecWalksUnit(_o) = _out {
                    *_o = _b.clone();
                }
            }
            CodecWalksHandedEntryOwnedVariant::CodecWalksCount(_b) => {
                *_out = CodecWalksHandedEntryVariantIn::CodecWalksCount(Default::default());
                if let CodecWalksHandedEntryVariantIn::CodecWalksCount(_o) = _out {
                    *_o = _b.clone();
                }
            }
            CodecWalksHandedEntryOwnedVariant::CodecWalksRunHanded(_b) => {
                *_out = CodecWalksHandedEntryVariantIn::CodecWalksRunHanded(Default::default());
                if let CodecWalksHandedEntryVariantIn::CodecWalksRunHanded(_o) = _out {
                    _b.try_as_borrowed_into(_o)?;
                }
            }
            CodecWalksHandedEntryOwnedVariant::Default { tag, body } => {
                *_out = CodecWalksHandedEntryVariantIn::Default { tag: *tag, body: Default::default() };
                if let CodecWalksHandedEntryVariantIn::Default { body: _o, .. } = _out {
                    *_o = body.clone();
                }
            }
        }
        Ok(())
    }
}

// The lent value at any profile `D` that holds its lists: what a decode of a
// frame gives where bytes and text borrow it, `CodecWalksHandedEntry<'a>` being it
// at `Inline` (docs/adr/0077 §7).
#[allow(dead_code)]
impl<'a, D> CodecWalksHandedEntryIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecWalksHandedEntryLentStorage {
    /// Deep-copy this borrowed zero-copy view into an owned, lifetime-free
    /// [`CodecWalksHandedEntryOwned`] held in the given storage profile. Call at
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
    pub fn try_into_owned_in<S: CodecWalksHandedEntryFrom<'a>>(self) -> Result<CodecWalksHandedEntryOwned<S>, CodecError> {
        Ok(CodecWalksHandedEntryOwned {
            header: self.header,
            body: self.body.try_into_owned_in::<S>()?,
        })
    }

    // No projection at the build's default profile: on the heap-free tier
    // that is `Inline`, which holds no field whose protocol states no bound
    // (docs/adr/0077 §7). Name the profile, `try_into_owned_in::<S>()`.
}

#[allow(dead_code)]
impl<S: CodecWalksHandedEntryStorage> CodecWalksHandedEntryOwned<S> {
    /// Re-borrow this owned value back into the zero-copy borrowed view —
    /// the inverse of `try_into_owned_in`. `encode` lives only on the
    /// borrowed view (the owned form is read-only), so an owned consumer
    /// reaches it via `try_as_borrowed` then `encode` / `encode_to_vec`.
    /// Each field is projected by reference — a cheap re-borrow, not a copy.
    /// Fallible: a bounded `<sce:repeat>` / `<sce:tlv-chain>` list holding
    /// more than its declared `N` raises `CodecError::TooManyElements` — the
    /// same bound decode enforces. Only a growable profile can hold such a
    /// list; on the inline profile the source is already within bounds.
    pub fn try_as_borrowed(&self) -> Result<CodecWalksHandedEntryIn<::sce_forge_runtime::codec::Lent<'_, S>>, CodecError> {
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
    pub fn try_as_borrowed_into<'o>(&'o self, _out: &mut CodecWalksHandedEntryIn<::sce_forge_runtime::codec::Lent<'o, S>>) -> Result<(), CodecError> {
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
    pub fn transcode_in<D: for<'x> CodecWalksHandedEntryFrom<'x>>(&self) -> Result<CodecWalksHandedEntryOwned<D>, CodecError> {
        self.try_as_borrowed()?.try_into_owned_in::<D>()
    }
}
