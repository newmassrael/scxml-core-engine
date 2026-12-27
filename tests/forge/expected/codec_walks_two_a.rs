#![doc = "SCE-MAP: codec_walks_two_a:15 :: _forge_body"]
// SCE-MAP: codec_walks_two_a:15 :: _forge_body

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

use sce_forge_runtime::codec::{Bounded, ListView};
use super::codec_walks_handed_entry::CodecWalksHandedEntryView;

// pub API: codecs are intended for cross-crate consumption (SCE_FORGE.md
// §6 codec). The kind-agnostic conformance harness only references a
// subset of fixtures, so unused-but-pub fields/methods would otherwise
// trigger dead_code on every codec build.
use super::codec_walks_handed_entry::CodecWalksHandedEntryOwned;
/// The field `extensions` of `CodecWalksTwoA`, which a storage profile
/// answers for by this type.
#[allow(dead_code)]
pub struct CodecWalksTwoAExtensionsField;

// `Inline` does not answer for `extensions`: the protocol states no bound of
// it, so it is held only by a profile whose container grows, or by a deployment
// that gives it a capacity (docs/adr/0077 §7).

/// What `CodecWalksTwoAIn` and the codecs it holds ask of a storage profile.
#[allow(dead_code)]
pub trait CodecWalksTwoAStorage: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecWalksTwoAExtensionsField> + super::codec_walks_handed_entry::CodecWalksHandedEntryStorage {}

impl<S: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecWalksTwoAExtensionsField> + super::codec_walks_handed_entry::CodecWalksHandedEntryStorage> CodecWalksTwoAStorage for S {}

/// What `CodecWalksTwoAIn<Lent<'a, D>>` asks of the profile `D`: how it holds
/// the lists of `CodecWalksTwoA` and of the codecs it holds, since the lent
/// form borrows every byte string and text from the frame (docs/adr/0077 §7).
#[allow(dead_code)]
pub trait CodecWalksTwoALentStorage: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecWalksTwoAExtensionsField> + super::codec_walks_handed_entry::CodecWalksHandedEntryLentStorage {}

impl<D: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecWalksTwoAExtensionsField> + super::codec_walks_handed_entry::CodecWalksHandedEntryLentStorage> CodecWalksTwoALentStorage for D {}

/// What a decode of a frame of the lifetime `'f` asks of a storage profile
/// beside CodecWalksTwoAStorage: how it stores each field of that frame.
/// Where the build reads the value by its table, the profile also states
/// itself (CodecWalksTwoAStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecWalksTwoAFrom<'f>: CodecWalksTwoAStorage + super::codec_walks_handed_entry::CodecWalksHandedEntryFrom<'f> {
    /// Read a `CodecWalksTwoAIn` through `cursor` in the form the build
    /// gives it: by its table, or by its printed body.
    #[doc(hidden)]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecWalksTwoAIn<Self>
    where
        Self: Sized;

    /// [`Self::read_by_form`] into `out`, which the read writes over.
    #[doc(hidden)]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecWalksTwoAIn<Self>)
    where
        Self: Sized;
}

impl<'f, S: CodecWalksTwoAStorage + super::codec_walks_handed_entry::CodecWalksHandedEntryFrom<'f>> CodecWalksTwoAFrom<'f> for S {
    #[inline]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecWalksTwoAIn<S> {
        CodecWalksTwoAIn::<S>::read(cursor)
    }

    #[inline]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecWalksTwoAIn<S>) {
        CodecWalksTwoAIn::<S>::read_into(cursor, out);
    }
}

/// What a table of `CodecWalksTwoAIn`, or of a codec it holds, asks of a
/// storage profile beside CodecWalksTwoAStorage: that the profile and the
/// container of each field state their layouts (docs/adr/0180, D2). The impls
/// that read and write a value by its table ask it, and no public signature
/// does; the profile holds every codec its build keeps printed without it.
#[allow(dead_code)]
pub trait CodecWalksTwoAStated: CodecWalksTwoAStorage + ::sce_forge_runtime::table::StatedProfile + ::sce_forge_runtime::table::StatesList<CodecWalksTwoAExtensionsField> + super::codec_walks_handed_entry::CodecWalksHandedEntryStated {}

impl<S: CodecWalksTwoAStorage + ::sce_forge_runtime::table::StatedProfile + ::sce_forge_runtime::table::StatesList<CodecWalksTwoAExtensionsField> + super::codec_walks_handed_entry::CodecWalksHandedEntryStated> CodecWalksTwoAStated for S {}

/// What an encode of `CodecWalksTwoAIn` asks of a storage profile beside
/// CodecWalksTwoAStorage: that each codec it holds is written at the profile
/// too, and where the build writes the value by its table, that the profile
/// states itself (CodecWalksTwoAStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecWalksTwoAWrite: CodecWalksTwoAStorage + super::codec_walks_handed_entry::CodecWalksHandedEntryWrite {
    /// Write `value` into `w` in the form the build gives it: by its table,
    /// or by its printed body, with the flags a parent sets where the codec
    /// has any (docs/adr/0180, D5).
    #[doc(hidden)]
    fn write_by_form<K: SceSink>(value: &CodecWalksTwoAIn<Self>, w: &mut K) -> Result<(), K::Error>
    where
        Self: Sized;
}

impl<S: CodecWalksTwoAStorage + super::codec_walks_handed_entry::CodecWalksHandedEntryWrite> CodecWalksTwoAWrite for S {
    #[inline]
    fn write_by_form<K: SceSink>(value: &CodecWalksTwoAIn<S>, w: &mut K) -> Result<(), K::Error> {
        CodecWalksTwoAWire::write_printed(value, w)
    }
}
// `CodecWalksTwoAIn<S>` is the one value this codec has, at the storage
// profile `S` (docs/adr/0077 §7). `CodecWalksTwoA<'a>` is it on `Lent`, which
// borrows bytes and text from the frame, and `CodecWalksTwoAOwned<S>` names it
// at a profile that holds them.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
pub struct CodecWalksTwoAIn<S: CodecWalksTwoAStorage> {
    pub kind: u8,
    pub extensions: CodecWalksTwoAExtensionsList<S>,
    pub trailer: u8,
}

// No eager form at the default profile: `Lent<'a>` holds each list as `Inline`
// does, and `Inline` holds no list whose protocol states no bound
// (docs/adr/0077 §7). Name the eager form at a profile that holds its lists,
// `CodecWalksTwoAIn<Lent<'a, D>>`.

/// The value at a profile that holds its bytes and text, named
/// with the profile: the build's default on the heap-free tier is `Inline`, which
/// holds no field whose protocol states no bound (docs/adr/0077 §7).
#[allow(dead_code)]
pub type CodecWalksTwoAOwned<S> = CodecWalksTwoAIn<S>;

impl<S: CodecWalksTwoAStorage> Default for CodecWalksTwoAIn<S> {
    fn default() -> Self {
        Self {
            kind: Default::default(),
            extensions: Default::default(),
            trailer: Default::default(),
        }
    }
}

// `CodecWalksTwoA` is not a table of its value's layout (docs/adr/0180, D1):
// the list `extensions` holds its entries to a law, which no table states, so every build reads and writes it by its printed body.

/// How the chain `extensions` is read (docs/adr/0136): where it ends, and
/// how each entry is read, what it carries to the next and the kinds the
/// gates ask of it, each a part of this type, so the runtime's read of the
/// chain calls each by name.
#[allow(dead_code)]
pub struct CodecWalksTwoAExtensionsChain;

impl ::sce_forge_runtime::codec::ChainEnds for CodecWalksTwoAExtensionsChain {
    const END: ::sce_forge_runtime::codec::ChainEnd = ::sce_forge_runtime::codec::ChainEnd::Flag;
    const DEPTH: Option<u32> = None;
}

impl<'f, S: CodecWalksTwoAFrom<'f>> ::sce_forge_runtime::codec::ChainRule<'f, CodecWalksHandedEntryOwned<S>, 1> for CodecWalksTwoAExtensionsChain {
    type Kinds = ::sce_forge_runtime::codec::NoKinds;

    #[inline]
    fn read(_r: &mut SceReader<'f>, _a: &[u8; 1]) -> CodecWalksHandedEntryOwned<S> {
        CodecWalksHandedEntryOwned::<S>::read(_r, _a[0])
    }

    fn follows(_e: &CodecWalksHandedEntryOwned<S>) -> bool {
        _e.z()
    }

    fn carry(_e: &CodecWalksHandedEntryOwned<S>, _a: &mut [u8; 1]) {
        _a[0] = u8::from((u64::from(_e.header) & 127u64) == 4u64);
    }
}

#[allow(dead_code)]
impl<S: CodecWalksTwoAStorage> CodecWalksTwoAIn<S> {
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
    pub fn decode<'f>(cursor: &mut SceCursor<'f>) -> Result<Self, CodecError> where S: CodecWalksTwoAFrom<'f> {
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
    pub fn decode_into<'f>(cursor: &mut SceCursor<'f>, _out: &mut Self) -> Result<(), CodecError> where S: CodecWalksTwoAFrom<'f> {
        cursor.read_frame(|cursor| Self::read_into(cursor, _out))
    }

    /// Read the frame through `cursor`, the frame's reader, into `_out`: every
    /// read total, each refusal recorded in the reader and the first of them
    /// the frame's verdict, which the reader says once the frame is read
    /// (docs/adr/0128). A codec that embeds or dispatches to this one reads it
    /// through its own reader, so one frame has one verdict, and through this
    /// one function, out of line where the set reads it from two sites or more
    /// so that no site holds a copy (docs/adr/0136, docs/adr/0137).
    pub fn read_into<'f>(cursor: &mut SceReader<'f>, _out: &mut Self) where S: CodecWalksTwoAFrom<'f> {
        // Streaming decode (SSOT selection: `needs_streaming`).
        // The positional `raw[byte_off]` path is valid only when every
        // field's absolute offset is fixed at codegen time; this branch
        // handles every codec where it is not — present-if-gated fields
        // (runtime presence), VLE / repeat / TLV-chain / embed fields
        // (runtime width), string fields (UTF-8 decode), and a fixed field
        // after a variable-length payload (offset depends on the payload
        // length). Each field reads its own bytes from the reader and
        // consumes exactly what it read. Per-field `is_repeat` /
        // `is_tlv_chain` / `is_embed` route to their dedicated helpers;
        // every other field flows through `present_if_decode_stmt`, whose
        // non-gated arm covers plain fixed / tail / length-ref / VLE reads.
        let kind = {
            let raw = cursor.take_array::<1>();
            raw[0]
        };
        cursor.hold_with(|cursor| _out.extensions.refill_from((), |_vec| {
            ::sce_forge_runtime::codec::read_chain_into::<CodecWalksTwoAExtensionsChain, _, 1>(cursor, _vec, [0], &mut [])
        }));
        let trailer = {
            let raw = cursor.take_array::<1>();
            raw[0]
        };
        _out.kind = kind;
        _out.trailer = trailer;

    }

    /// [`Self::read_into`] of a value of its own: a list's entry, which the
    /// list then holds.
    pub fn read<'f>(cursor: &mut SceReader<'f>) -> Self where S: CodecWalksTwoAFrom<'f> {
        let mut _out = Self::default();
        Self::read_into(cursor, &mut _out);
        _out
    }


    /// Encode `self` into the caller-owned sink. Every value has a frame
    /// (docs/adr/0065), so the only error is the sink's own:
    /// `CodecError::BufferOverflow` from a bounded sink when the destination
    /// has insufficient remaining capacity, and none from a sink that cannot
    /// refuse (`VecSink`, `CountSink`).
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> where S: CodecWalksTwoAWrite {
        CodecWalksTwoAWire::encode_form(self, w)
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
        pub fn encode_to_vec(&self) -> Vec<u8> where S: CodecWalksTwoAWrite {
            let mut _sce_v: Vec<u8> = Vec::new();
            let Ok(()) = self.encode(&mut VecSink::new(&mut _sce_v));
            _sce_v
        }
    }
}

/// The law the entries of `extensions` follow in the inputs they say, which
/// the list holds them to (docs/adr/0065 §6 R8).
#[allow(dead_code)]
pub type CodecWalksTwoAExtensionsLaw = ::sce_forge_runtime::codec::AfterKey<CodecWalksTwoAExtensionsAfterMarker, CodecWalksTwoAExtensionsHas0x4Key>;

/// The list `extensions` at the storage profile `S`, held to its law
/// (docs/adr/0065 §6 R8).
#[allow(dead_code)]
pub type CodecWalksTwoAExtensionsList<S> = ::sce_forge_runtime::codec::Lawful<::sce_forge_runtime::codec::Bounded<<S as ::sce_forge_runtime::codec::HoldsList<CodecWalksTwoAExtensionsField>>::List<CodecWalksHandedEntryOwned<S>>, { usize::MAX }, 1>, CodecWalksTwoAExtensionsLaw>;

/// The input `after_marker` each entry of `extensions` says, which the list hands
/// every entry as whether the entry before has the identifier 0x4 and holds to its law (docs/adr/0065 §6 R8).
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecWalksTwoAExtensionsAfterMarker;

impl<E: super::codec_walks_handed_entry::CodecWalksHandedEntryForm + ?Sized> ::sce_forge_runtime::codec::Says<E> for CodecWalksTwoAExtensionsAfterMarker {
    fn says(entry: &E) -> Option<bool> {
        super::codec_walks_handed_entry::CodecWalksHandedEntryWire::input_after_marker(entry)
    }
}

/// The kind of entry the entry after which `extensions` supplies its input
/// set: an entry whose identifier is 0x4 (docs/adr/0065 §6 R8b).
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecWalksTwoAExtensionsHas0x4Key;

impl<E: super::codec_walks_handed_entry::CodecWalksHandedEntryForm + ?Sized> ::sce_forge_runtime::codec::Key<E> for CodecWalksTwoAExtensionsHas0x4Key {
    fn matches(entry: &E) -> bool {
        (u64::from(super::codec_walks_handed_entry::CodecWalksHandedEntryEnvelopeForm::header(entry)) & 0x7F) == 4u64
    }
}

// ── Source (docs/adr/0232) ───────────────────────────────────────────
/// What a value of `CodecWalksTwoA` says: its presented fields.
/// The codec's writer reads each accessor once where the value lies and
/// builds no parts (docs/adr/0232). A consumer's type implements it, as
/// the codec's own value, view and parts do. A length, a count or the
/// flag a gated field is announced by is not among them; the encode
/// computes those from what is.
pub trait CodecWalksTwoASource {
    /// The `kind` field.
    fn kind(&self) -> u8;
    /// The `extensions` field.
    fn extensions(&self) -> ::sce_forge_runtime::codec::Lawful<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_walks_handed_entry::CodecWalksHandedEntryForm> + Clone, { usize::MAX }, 1>, CodecWalksTwoAExtensionsLaw>;
    /// The `trailer` field.
    fn trailer(&self) -> u8;

    /// Write the value into `w` by the codec's printed body, which reads
    /// each accessor where the value lies. A parent writes a value it
    /// holds through this, whatever type holds it.
    #[doc(hidden)]
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecWalksTwoAWire::write_printed(self, w)
    }
}

#[doc(hidden)]
pub use self::CodecWalksTwoASource as CodecWalksTwoAForm;

impl<T: CodecWalksTwoAForm + ?Sized> CodecWalksTwoAForm for &T {
    fn kind(&self) -> u8 {
        (**self).kind()
    }
    fn extensions(&self) -> ::sce_forge_runtime::codec::Lawful<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_walks_handed_entry::CodecWalksHandedEntryForm> + Clone, { usize::MAX }, 1>, CodecWalksTwoAExtensionsLaw> {
        (**self).extensions()
    }
    fn trailer(&self) -> u8 {
        (**self).trailer()
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        (**self).write_form(w)
    }
}

/// A value of `CodecWalksTwoA` held in the types a caller already has, which the
/// encode alone reads (docs/adr/0180, D5): each list a slice of its
/// entries' parts within its bound, each body its own parts in place and
/// each byte string a run of slices. It is one form of the value, written
/// by the codec's source trait as a consumer's own value is
/// (docs/adr/0232).
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecWalksTwoAParts<'a> {
    /// The `kind` field.
    pub kind: u8,
    /// The `extensions` field.
    pub extensions: ::sce_forge_runtime::codec::Lawful<::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameSlice<'a, super::codec_walks_handed_entry::CodecWalksHandedEntryParts<'a>>, { usize::MAX }, 1>, CodecWalksTwoAExtensionsLaw>,
    /// The `trailer` field.
    pub trailer: u8,
}

impl<'a> CodecWalksTwoAForm for CodecWalksTwoAParts<'a> {
    fn kind(&self) -> u8 {
        self.kind
    }
    fn extensions(&self) -> ::sce_forge_runtime::codec::Lawful<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_walks_handed_entry::CodecWalksHandedEntryForm> + Clone, { usize::MAX }, 1>, CodecWalksTwoAExtensionsLaw> {
        self.extensions.walk()
    }
    fn trailer(&self) -> u8 {
        self.trailer
    }
}

#[allow(dead_code)]
impl<'a> CodecWalksTwoAParts<'a> {
    /// Encode the parts into the caller-owned sink: the bytes the codec's
    /// `encode` writes for the value they hold, by the form the build gives
    /// the codec.
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecWalksTwoAWire::encode_form(self, w)
    }
}

impl<S: CodecWalksTwoAWrite> CodecWalksTwoAForm for CodecWalksTwoAOwned<S> {
    fn kind(&self) -> u8 {
        self.kind
    }
    fn extensions(&self) -> ::sce_forge_runtime::codec::Lawful<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_walks_handed_entry::CodecWalksHandedEntryForm> + Clone, { usize::MAX }, 1>, CodecWalksTwoAExtensionsLaw> {
        self.extensions.list_walk()
    }
    fn trailer(&self) -> u8 {
        self.trailer
    }
}

impl<'a> CodecWalksTwoAForm for CodecWalksTwoAView<'a> {
    fn kind(&self) -> u8 {
        self.kind
    }
    fn extensions(&self) -> ::sce_forge_runtime::codec::Lawful<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_walks_handed_entry::CodecWalksHandedEntryForm> + Clone, { usize::MAX }, 1>, CodecWalksTwoAExtensionsLaw> {
        self.extensions.walk()
    }
    fn trailer(&self) -> u8 {
        self.trailer
    }
}

/// The codec `CodecWalksTwoA` itself: what writes a form of its value (its value,
/// its view or its parts, [`CodecWalksTwoAParts`]), holding no value and naming no
/// storage profile. A parent and every form write through it, so a
/// profile that cannot hold some field is never asked for here
/// (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecWalksTwoAWire;

#[allow(dead_code)]
impl CodecWalksTwoAWire {
    /// Encode the value `src` holds into the caller-owned sink: the bytes
    /// `CodecWalksTwoA::encode` writes for it. A length, a count or a gate flag is
    /// computed from what
    /// `src` holds. Every value `src` can hold has a frame, so the
    /// only error is the sink's (docs/adr/0065).
    pub fn encode_form<S: CodecWalksTwoAForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed(src, w)
    }

    /// [`Self::encode_form`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_printed<S: CodecWalksTwoAForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        let _k_extensions: usize = src.extensions().len();
        w.write_u8(src.kind())?;
        for (_i, _e) in src.extensions().into_iter().enumerate() {
            super::codec_walks_handed_entry::CodecWalksHandedEntryForm::write_form_in(&_e, w, &super::codec_walks_handed_entry::CodecWalksHandedEntryOverrides::header_z(_i + 1 < _k_extensions))?;
        }
        w.write_u8(src.trailer())?;
        Ok(())
    }

    /// The bytes [`Self::encode_form`] writes for `src`, found without
    /// writing them: the sum of the widths of its fields, each codec it
    /// holds by its own `size_of` (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    pub fn size_of<S: CodecWalksTwoAForm + ?Sized>(src: &S) -> usize {
        let mut _n: usize = 0;
        let _k_extensions: usize = src.extensions().len();
        _n += 1;
        for (_i, _e) in src.extensions().into_iter().enumerate() {
            _n += super::codec_walks_handed_entry::CodecWalksHandedEntryWire::size_of_in(&_e, &super::codec_walks_handed_entry::CodecWalksHandedEntryOverrides::header_z(_i + 1 < _k_extensions));
        }
        _n += 1;
        _n
    }
}

impl<S: CodecWalksTwoAForm + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S> for CodecWalksTwoAWire {
    type Error<E> = E;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> where CodecError: From<K::Error> {
        <S as CodecWalksTwoAForm>::write_form(src, w)
    }

    #[inline]
    fn size(src: &S) -> Result<usize, Self::Error<::core::convert::Infallible>> {
        Ok(Self::size_of(src))
    }
}

#[allow(dead_code)]
impl CodecWalksTwoAWire {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: CodecWalksTwoAForm + ?Sized>(src: &S) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: CodecWalksTwoAForm + ?Sized>(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        <S as CodecWalksTwoAForm>::write_form(src, &mut sink)?;
        Ok(sink.position())
    }
}


// ── View (ADR 0049) ──────────────────────────────────────────────────
/// What a read of `CodecWalksTwoAView` asks of the hook it shows each chain entry to
/// (docs/adr/0171): a `ChainHook` of the entry of every chain the read reaches, this
/// codec's and those of every codec it reads. Every type that is all of them is one,
/// `()` among them. The view's table shows each entry it reads to the `ChainHook` of
/// the entry's type, which the trait answers (docs/adr/0180, D4).
#[allow(dead_code)]
pub trait CodecWalksTwoAHook<'f>: ::sce_forge_runtime::codec::ChainHook<'f, super::codec_walks_handed_entry::CodecWalksHandedEntryView<'f>> + super::shared_bodies::SetBodiesHook<'f> + super::codec_walks_handed_entry::CodecWalksHandedEntryHook<'f> {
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
        if let Some(shown) = <Self as super::codec_walks_handed_entry::CodecWalksHandedEntryHook<'f>>::show_table_entry(self, site, bytes, entry) {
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
        entry_of: (::sce_forge_runtime::codec::ChainSite, u64),
        rank: Option<u32>,
        entry: &'f [u8],
    ) -> bool {
        <Self as super::codec_walks_handed_entry::CodecWalksHandedEntryHook<'f>>::read_table_body(self, reader, admit, entry_of, rank, entry)
    }
}

impl<'f, H: ?Sized> CodecWalksTwoAHook<'f> for H where H: ::sce_forge_runtime::codec::ChainHook<'f, super::codec_walks_handed_entry::CodecWalksHandedEntryView<'f>> + super::shared_bodies::SetBodiesHook<'f> + super::codec_walks_handed_entry::CodecWalksHandedEntryHook<'f> {}

/// A `CodecWalksTwoAHook` as the hook the table of `CodecWalksTwoAView` shows each chain entry to
/// (docs/adr/0180, D4): each entry is shown to the `ChainHook` of its type, as the
/// printed read shows it.
#[allow(dead_code)]
pub struct CodecWalksTwoATableHook<'h, H: ?Sized>(pub &'h mut H);

impl<'f, H: ?Sized + CodecWalksTwoAHook<'f>> ::sce_forge_runtime::table::TableHook<'f> for CodecWalksTwoATableHook<'_, H> {
    fn entry(
        &mut self,
        site: ::sce_forge_runtime::codec::ChainSite,
        bytes: &'f [u8],
        entry: ::sce_forge_runtime::table::ShownEntry<'_, 'f>,
    ) -> Result<(), ::sce_forge_runtime::codec::EntryRefused> {
        <H as CodecWalksTwoAHook<'f>>::show_table_entry(self.0, site, bytes, entry).unwrap_or(Ok(()))
    }

    fn read_body(
        &mut self,
        reader: &mut ::sce_forge_runtime::codec::SceReader<'f>,
        admit: &::sce_forge_runtime::codec::ChainAdmit,
        entry_of: (::sce_forge_runtime::codec::ChainSite, u64),
        rank: Option<u32>,
        entry: &'f [u8],
    ) {
        <H as CodecWalksTwoAHook<'f>>::read_table_body(self.0, reader, admit, entry_of, rank, entry);
    }
}

/// How a list of `CodecWalksTwoA` reads its entries when it carries nothing from one
/// entry to the next: one walk for every such list of every codec.
#[allow(dead_code)]
pub struct CodecWalksTwoAWalk;

impl ::sce_forge_runtime::codec::ListWalk<0> for CodecWalksTwoAWalk {
    type Entry<'b> = CodecWalksTwoAView<'b>;

    #[inline(always)]
    fn read<'b>(_r: &mut SceReader<'b>, _a: &[u8; 0]) -> Self::Entry<'b> {
        CodecWalksTwoAView::read_with(_r, &mut ())
    }

    fn advance(_e: &Self::Entry<'_>, _s: &mut [u8; 0]) {  }
}

impl<'f, H: CodecWalksTwoAHook<'f>> ::sce_forge_runtime::codec::ListWalkWith<'f, H, 0> for CodecWalksTwoAWalk {
    #[inline(always)]
    fn read_into_with(_r: &mut SceReader<'f>, _out: &mut Self::Entry<'f>, _a: &[u8; 0], _h: &mut H) {
        CodecWalksTwoAView::read_into_with(_r, _out, _h);
    }
}

/// The number each carrier of `CodecWalksTwoA` holds, by its place among its
/// fields: what the scan of a chain of it reads its rule's ranges off
/// (docs/adr/0173).
impl<'a> ::sce_forge_runtime::codec::EntryCarriers for CodecWalksTwoAView<'a> {
    #[inline]
    fn carrier(&self, _field: u8) -> u64 {
        0
    }
}
// `CodecWalksTwoAView` is what a decode of `CodecWalksTwoA` learned, not a
// copy of what the wire repeated: a scalar, a string or a bytes field is held
// as `CodecWalksTwoA` holds it, an embedded body or a variant arm as its
// own view, and a bounded list as the frame it was read from, how many entries
// it holds and what a walk needs to read them again (`ListView`). Its size
// depends on the number of fields and not on any `sce:max-count`, so moving
// one copies a few words however long its lists may be. `decode` refuses the
// frames `CodecWalksTwoA::decode` refuses, with the same error: the entries
// are decoded once to check them, and a walk afterwards cannot fail.
/// The site the entries of the chain `extensions` are shown to a hook at
/// (docs/adr/0130), a number of its set, which a hook that tells its chains
/// apart names rather than spells (docs/adr/0199, D6; docs/adr/0225, D7,
/// sixteenth amendment).
pub const CODEC_WALKS_TWO_A_EXTENSIONS_SITE: ::sce_forge_runtime::codec::ChainSite = ::sce_forge_runtime::codec::ChainSite::new(0xa5f6fc8b);

#[allow(dead_code)]
pub struct CodecWalksTwoAExtensionsWalk;

impl ::sce_forge_runtime::codec::ListWalk<1> for CodecWalksTwoAExtensionsWalk {
    type Entry<'b> = CodecWalksHandedEntryView<'b>;

    #[inline(always)]
    fn read<'b>(_r: &mut SceReader<'b>, _a: &[u8; 1]) -> Self::Entry<'b> {
        CodecWalksHandedEntryView::read_with(_r, _a[0], &mut ())
    }

    fn advance(_e: &Self::Entry<'_>, _s: &mut [u8; 1]) { _s[0] = u8::from((u64::from(_e.header) & 127u64) == 4u64); }
}

impl<'f, H: super::codec_walks_handed_entry::CodecWalksHandedEntryHook<'f>> ::sce_forge_runtime::codec::ListWalkWith<'f, H, 1> for CodecWalksTwoAExtensionsWalk {
    #[inline(always)]
    fn read_into_with(_r: &mut SceReader<'f>, _out: &mut Self::Entry<'f>, _a: &[u8; 1], _h: &mut H) {
        CodecWalksHandedEntryView::read_into_with(_r, _out, _a[0], _h);
    }
}


/// The rule of the site of the chain `extensions` (docs/adr/0225, D7): the site
/// its entries are shown to a hook at, and the places of its scan, of what
/// it admits and of the slot and the kind its view keeps and notes the
/// entry of each rank by, which the view's read hands the walk of its hook.
const CODEC_WALKS_TWO_A_EXTENSIONS_SITE_RULE: ::sce_forge_runtime::codec::ChainSiteRule<::sce_forge_runtime::codec::AdmitsReading<super::shared_bodies::SetChains, super::shared_bodies::SetBodies>> = ::sce_forge_runtime::codec::ChainSiteRule::new(CODEC_WALKS_TWO_A_EXTENSIONS_SITE, super::shared_bodies::SetChains::SCAN_891402C943AB3983, ::sce_forge_runtime::codec::AdmitsReading::new(super::shared_bodies::SetChains::ADMIT_B27A706064145390).placing(super::shared_bodies::SetChains::PLACES_10C9B6E0913E904B, ::sce_forge_runtime::codec::NO_PLACES));

#[allow(dead_code)]
#[repr(C)]
#[derive(Default, Debug, Clone, PartialEq)]
pub struct CodecWalksTwoAView<'a> {
    pub kind: u8,
    pub extensions: ::sce_forge_runtime::codec::Lawful<Bounded<::sce_forge_runtime::codec::NonEmptyListView<'a, CodecWalksTwoAExtensionsWalk, 1>, { usize::MAX }, 1>, CodecWalksTwoAExtensionsLaw>,
    pub trailer: u8,
    pub marker: ::sce_forge_runtime::codec::Maybe<super::codec_walks_handed_entry::CodecWalksHandedEntryView<'a>>,
    pub value: ::sce_forge_runtime::codec::Maybe<super::codec_walks_handed_entry::CodecWalksHandedEntryView<'a>>,
}
#[allow(dead_code)]
impl<'a> CodecWalksTwoAView<'a> {
    /// A view with every field at its own type's [`Default`]: the destination
    /// [`Self::decode_into`] fills.
    pub fn new() -> Self {
        Self::default()
    }

    /// Decode the next frame from `cursor`: the bytes, the bounds and the
    /// errors of [`CodecWalksTwoAIn::decode`], held as a view. On success the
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
        Self::read_with(cursor, &mut ())
    }

    /// [`Self::read`], each entry of every chain the frame holds, this view's
    /// and those of every body it reads, shown to `_hook` right after the entry
    /// is read (docs/adr/0130). What the hook refuses is the frame's refusal.
    /// The view's default is read into by [`Self::read_into_with`], the one
    /// body of a view that holds a body (docs/adr/0227, amendment of
    /// 2026-12-13), so no second copy of the body is printed here.
    pub fn read_with<H: CodecWalksTwoAHook<'a>>(cursor: &mut SceReader<'a>, _hook: &mut H) -> Self {
        let mut _out = Self::default();
        Self::read_into_with(cursor, &mut _out, _hook);
        _out
    }

    /// [`Self::read_into_with`] with `()` for the hook, which is shown
    /// nothing.
    pub fn read_into(cursor: &mut SceReader<'a>, _out: &mut Self) {
        Self::read_into_with(cursor, _out, &mut ());
    }

    /// [`Self::read_with`] into `_out`, the place the caller names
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
    /// Each entry the view keeps of a chain is kept by the walk in its field
    /// of `_out`, made none first (docs/adr/0227, amendment of 2026-12-22).
    /// On a refusal `_out` holds what the reads made of the frame and is not
    /// to be read.
    pub fn read_into_with<H: CodecWalksTwoAHook<'a>>(cursor: &mut SceReader<'a>, _out: &mut Self, _hook: &mut H) {
        // Streaming decode (SSOT selection: `needs_streaming`).
        // The positional `raw[byte_off]` path is valid only when every
        // field's absolute offset is fixed at codegen time; this branch
        // handles every codec where it is not — present-if-gated fields
        // (runtime presence), VLE / repeat / TLV-chain / embed fields
        // (runtime width), string fields (UTF-8 decode), and a fixed field
        // after a variable-length payload (offset depends on the payload
        // length). Each field reads its own bytes from the reader and
        // consumes exactly what it read. Per-field `is_repeat` /
        // `is_tlv_chain` / `is_embed` route to their dedicated helpers;
        // every other field flows through `present_if_decode_stmt`, whose
        // non-gated arm covers plain fixed / tail / length-ref / VLE reads.
        let kind = {
            let raw = cursor.take_array::<1>();
            raw[0]
        };
        _out.marker = ::sce_forge_runtime::codec::Maybe::none();
        _out.value = ::sce_forge_runtime::codec::Maybe::none();
        let mut _slots_extensions: [&mut ::sce_forge_runtime::codec::Maybe<super::codec_walks_handed_entry::CodecWalksHandedEntryView<'a>>; 2] = [&mut _out.marker, &mut _out.value];
        #[allow(clippy::needless_late_init)]
        let extensions: ::sce_forge_runtime::codec::Lawful<Bounded<::sce_forge_runtime::codec::NonEmptyListView<'a, CodecWalksTwoAExtensionsWalk, 1>, { usize::MAX }, 1>, CodecWalksTwoAExtensionsLaw>;
        {
            let _rest = cursor.rest();
            let mut _law = ::sce_forge_runtime::codec::Judging::<CodecWalksTwoAExtensionsLaw, _>::new(());
            let mut _first = None;
            let mut _keep: ::sce_forge_runtime::codec::Kept<'_, super::codec_walks_handed_entry::CodecWalksHandedEntryView<'_>, 1, _, _, _> = ::sce_forge_runtime::codec::Kept::new([0]).keeping(&mut _slots_extensions).heading(&mut _first).judging(&mut _law);
            let _count = ::sce_forge_runtime::codec::ChainHook::walk::<CodecWalksTwoAExtensionsWalk, _, 1>(_hook, cursor, CODEC_WALKS_TWO_A_EXTENSIONS_SITE_RULE, &mut _keep);
            let _first_end = _keep.first_end();
            extensions = cursor.require(::sce_forge_runtime::codec::NonEmptyListView::scanned(ListView::new(_rest, _count, [0]), _first, _first_end), CodecError::NeedMoreBytes).and_then(|_l| cursor.require(Bounded::new(_l), CodecError::TooManyElements)).and_then(|_l| cursor.require(_law.lawful(_l), CodecError::PresentIfMismatch)).unwrap_or_default();
        }
        let trailer = {
            let raw = cursor.take_array::<1>();
            raw[0]
        };
        _out.kind = kind;
        _out.extensions = extensions;
        _out.trailer = trailer;

    }

    /// [`Self::decode_into`] with each chain entry shown to `hook`
    /// ([`Self::read_into_with`]), read where `_out` stands
    /// (docs/adr/0227); the frame's verdict is the first refusal, the hook's
    /// among them.
    pub fn decode_with<H: CodecWalksTwoAHook<'a>>(cursor: &mut SceCursor<'a>, _out: &mut Self, hook: &mut H) -> Result<(), CodecError> {
        cursor.read_frame(|cursor| Self::read_into_with(cursor, _out, hook))
    }

    /// Fill `_out`, the builder form [`CodecWalksTwoAIn`] a sender fills and
    /// encodes, with what this view says: every field, each embedded body, the
    /// variant arm, and each list entry as the walk yields it, built in the
    /// destination where it will live. Fails only where the destination cannot
    /// hold it, which a destination of the same declared bounds does.
    // The name every view's method has (ADR 0049), which borrows because a
    // view is read, not consumed. Clippy leaves an exported method's name
    // alone; a crate that includes this module privately is asked to rename
    // it, and the one name is what lets a codec reach every view it holds.
    #[allow(clippy::wrong_self_convention)]
    pub fn into_builder<D>(&self, _out: &mut CodecWalksTwoAIn<::sce_forge_runtime::codec::Lent<'a, D>>) -> Result<(), CodecError> where D: CodecWalksTwoALentStorage {
        _out.kind = self.kind;
        _out.extensions.refill_from(self.extensions.start(), |_vec| {
            for _e in self.extensions.iter() {
                ::sce_forge_runtime::codec::SceList::try_push(_vec, Default::default())?;
                if let Some(_slot) = ::sce_forge_runtime::codec::SceList::last_mut(_vec) {
                    _e.into_builder(_slot)?;
                }
            }
            Ok(())
        })?;
        _out.trailer = self.trailer;
        Ok(())
    }


    /// Encode what this view says into the caller-owned sink: the bytes
    /// [`CodecWalksTwoAIn::encode`] writes for the value [`Self::into_builder`]
    /// fills, written straight from the view, walking each list, without the
    /// builder. It writes the canonical wire, not the frame the view was decoded
    /// from, so a frame `decode` accepted in a form that is not canonical is
    /// not passed on as it came.
    pub fn encode<S: SceSink>(&self, w: &mut S) -> Result<(), S::Error> {
        CodecWalksTwoAWire::encode_form(self, w)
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
}

// ── Owned projection (storage-parameterised native form) ─────────────
// `CodecWalksTwoA<'a>` above is a zero-copy view borrowing the decode
// buffer. Consumers that persist a decoded value beyond the buffer's
// lifetime — including the self-contained bounded-collection that stores
// elements by value — call `.try_into_owned()` for this lifetime-free
// `CodecWalksTwoAOwned`. The rkyv-style Archived(borrowed) ↔ native
// (owned) split, both generated from the one SCXML source (SSOT).
//
// The owned form is parameterised by a storage profile rather than fixed at
// build-configuration time: `CodecWalksTwoAOwned<Heap>` holds growable
// containers with the declared capacities advisory, `CodecWalksTwoAOwned<Inline>`
// holds every field inline at its declared capacity and never allocates, and
// both exist in the same binary. `CodecWalksTwoAOwned` alone is the build's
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
// `let v: CodecWalksTwoAOwned = CodecWalksTwoAOwned { .. };`
// — because the fields reach the profile through its associated container
// types, which cannot be run backwards to recover the profile from a value.
// Naming it once is also what lets each field's container infer, so no call
// site repeats a capacity. A capacity is not in this file at all except as
// what `Inline` holds: a deployment answers for the same tags from its own.

// The lent value at any profile `D` that holds its lists: what a decode of a
// frame gives where bytes and text borrow it, `CodecWalksTwoA<'a>` being it
// at `Inline` (docs/adr/0077 §7).
#[allow(dead_code)]
impl<'a, D> CodecWalksTwoAIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecWalksTwoALentStorage {
    /// Deep-copy this borrowed zero-copy view into an owned, lifetime-free
    /// [`CodecWalksTwoAOwned`] held in the given storage profile. Call at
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
    pub fn try_into_owned_in<S: CodecWalksTwoAFrom<'a>>(self) -> Result<CodecWalksTwoAOwned<S>, CodecError> {
        Ok(CodecWalksTwoAOwned {
            kind: self.kind,
            extensions: ::sce_forge_runtime::codec::try_collect_lawful(self.extensions, |_e| _e.try_into_owned_in::<S>())?,
            trailer: self.trailer,
        })
    }

    // No projection at the build's default profile: on the heap-free tier
    // that is `Inline`, which holds no field whose protocol states no bound
    // (docs/adr/0077 §7). Name the profile, `try_into_owned_in::<S>()`.
}

#[allow(dead_code)]
impl<S: CodecWalksTwoAStorage> CodecWalksTwoAOwned<S> {
    /// Re-borrow this owned value back into the zero-copy borrowed view —
    /// the inverse of `try_into_owned_in`. `encode` lives only on the
    /// borrowed view (the owned form is read-only), so an owned consumer
    /// reaches it via `try_as_borrowed` then `encode` / `encode_to_vec`.
    /// Each field is projected by reference — a cheap re-borrow, not a copy.
    /// Fallible: a bounded `<sce:repeat>` / `<sce:tlv-chain>` list holding
    /// more than its declared `N` raises `CodecError::TooManyElements` — the
    /// same bound decode enforces. Only a growable profile can hold such a
    /// list; on the inline profile the source is already within bounds.
    pub fn try_as_borrowed(&self) -> Result<CodecWalksTwoAIn<::sce_forge_runtime::codec::Lent<'_, S>>, CodecError> {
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
    pub fn try_as_borrowed_into<'o>(&'o self, _out: &mut CodecWalksTwoAIn<::sce_forge_runtime::codec::Lent<'o, S>>) -> Result<(), CodecError> {
        _out.kind = self.kind;
        _out.extensions.refill_from(self.extensions.start(), |_d| ::sce_forge_runtime::codec::try_project_bounded_into(_d, self.extensions.inner(), |_e| _e.try_as_borrowed()))?;
        _out.trailer = self.trailer;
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
    pub fn transcode_in<D: for<'x> CodecWalksTwoAFrom<'x>>(&self) -> Result<CodecWalksTwoAOwned<D>, CodecError> {
        self.try_as_borrowed()?.try_into_owned_in::<D>()
    }
}
