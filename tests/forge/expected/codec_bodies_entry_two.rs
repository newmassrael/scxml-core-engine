#![doc = "SCE-MAP: codec_bodies_entry_two:13 :: _forge_body"]
// SCE-MAP: codec_bodies_entry_two:13 :: _forge_body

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


/// What a hook of the bodies of the chains of the set over `CodecBodiesEntryTwo` is asked to be (docs/adr/0225,
/// D7, amendment of 2026-12-20): a `BodyHook` of each view a body is read as.
#[allow(dead_code)]
pub trait CodecBodiesEntryTwoBodiesHook<'f>: ::sce_forge_runtime::codec::BodyHook<'f, <super::codec_bodies_word::CodecBodiesWordWalk as ::sce_forge_runtime::codec::ListWalk<0>>::Entry<'f>> {}

impl<'f, H: ?Sized + ::sce_forge_runtime::codec::BodyHook<'f, <super::codec_bodies_word::CodecBodiesWordWalk as ::sce_forge_runtime::codec::ListWalk<0>>::Entry<'f>>> CodecBodiesEntryTwoBodiesHook<'f> for H {}

/// How the bodies of the known identities of the chains of the set over `CodecBodiesEntryTwo` are read
/// (docs/adr/0199, D4; docs/adr/0225, D7, amendments of 2026-12-20): each by
/// the codec of the number its table holds for its rank where its chain's
/// admission holds, or the one the set the read is judged by names for it,
/// once, its view shown to the hook before the entry is. One type for every
/// chain, so one walk.
#[allow(dead_code)]
pub enum CodecBodiesEntryTwoBodies {}

/// The number of the codec the body of each rank of the chains of the set over `CodecBodiesEntryTwo` is read by,
/// the run of each admission once, end to end; each admission holds where
/// its own starts (docs/adr/0225, D7, amendments of 2026-12-20).
impl ::sce_forge_runtime::codec::ChainBodyNumbers for CodecBodiesEntryTwoBodies {
    const NUMBERS: &'static [u8] = &[::sce_forge_runtime::codec::NO_PLACE, 0];
}

impl<'f, H: ?Sized + CodecBodiesEntryTwoBodiesHook<'f>> ::sce_forge_runtime::codec::ChainBodies<'f, H> for CodecBodiesEntryTwoBodies {
    fn numbered(codec: &str) -> Option<u8> {
        match codec {
            "codec_bodies_word" => Some(0),
            _ => None,
        }
    }

    #[inline(always)]
    fn read(
        reader: &mut ::sce_forge_runtime::codec::SceReader<'f>,
        hook: &mut H,
        set: &::sce_forge_runtime::codec::AdmissionSet,
        entry_of: (&'static ::sce_forge_runtime::codec::ChainSite, u64),
        body: u8,
        entry: &'f [u8],
    ) -> Result<(), ::sce_forge_runtime::codec::Refusal> {
        match body {
            0 => ::sce_forge_runtime::codec::read_known_body::<super::codec_bodies_word::CodecBodiesWordWalk, H>(reader, hook, set, entry_of, (entry, 1)),
            _ => Ok(()),
        }
    }
}


// pub API: codecs are intended for cross-crate consumption (SCE_FORGE.md
// §6 codec). The kind-agnostic conformance harness only references a
// subset of fixtures, so unused-but-pub fields/methods would otherwise
// trigger dead_code on every codec build.
#[allow(dead_code)]
#[repr(C)]
#[derive(Default, Debug, Clone, PartialEq)]
pub struct CodecBodiesEntryTwo {
    pub header: u8,
    pub value: u16,
}

#[allow(dead_code)]
impl CodecBodiesEntryTwo {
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
        cursor.read_frame(Self::read)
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

    /// Read the frame through `cursor`, the frame's reader, as a value built
    /// once from its fields: every read total, each refusal recorded in the
    /// reader and the first of them the frame's verdict, which the reader says
    /// once the frame is read (docs/adr/0128). A codec that embeds or
    /// dispatches to this one reads it through this one function, out of line
    /// where the set reads it from two sites or more so that no site holds a
    /// copy (docs/adr/0136, docs/adr/0137).
    #[inline(never)]
    pub fn read(cursor: &mut SceReader<'_>) -> Self {
        let raw = cursor.take_array::<3>();
        let header = raw[0];
        let value = ((raw[1] as u16) << 8) | raw[2] as u16;
        Self {
            header,
            value,
        }
    }

    /// [`Self::read`] into a destination the caller owns, so a codec that
    /// embeds or dispatches to this one reads it where it will live.
    pub fn read_into(cursor: &mut SceReader<'_>, _out: &mut Self) {
        *_out = Self::read(cursor);
    }

    /// [`Self::read`], under the name every view reads with a chain hook
    /// (docs/adr/0130): `CodecBodiesEntryTwo` is its own view and holds no chain,
    /// so `_hook` is shown nothing and may be any hook.
    #[inline(always)]
    pub fn read_with<H>(cursor: &mut SceReader<'_>, _hook: &mut H) -> Self {
        Self::read(cursor)
    }

    /// [`Self::read_into`], under the name every view reads into its place
    /// with a chain hook (docs/adr/0227): `CodecBodiesEntryTwo` is its own view
    /// and holds no chain, so `_hook` is shown nothing and may be any hook.
    #[inline(always)]
    pub fn read_into_with<H>(cursor: &mut SceReader<'_>, _out: &mut Self, _hook: &mut H) {
        Self::read_into(cursor, _out);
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
        CodecBodiesEntryTwoWire::encode_form(self, w)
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

/// Flags of `CodecBodiesEntryTwo` a parent sets in place of the ones a value presents:
/// the end flag of a chain whose entries are `CodecBodiesEntryTwo`, which the chain
/// derives from where an entry stands.
#[doc(hidden)]
#[derive(Debug, Default, Clone, Copy)]
pub struct CodecBodiesEntryTwoOverrides {
    /// The `M` flag of `header`, when a parent sets it.
    pub header_m: Option<bool>,
    /// The `Z` flag of `header`, when a parent sets it.
    pub header_z: Option<bool>,
}

#[allow(dead_code)]
impl CodecBodiesEntryTwoOverrides {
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
/// What a value of `CodecBodiesEntryTwo` says: its presented fields.
/// The codec's writer reads each accessor once where the value lies and
/// builds no parts (docs/adr/0232). A consumer's type implements it, as
/// the codec's own value, view and parts do. A length, a count or the
/// flag a gated field is announced by is not among them; the encode
/// computes those from what is.
pub trait CodecBodiesEntryTwoSource {
    /// The `header` field.
    fn header(&self) -> u8;
    /// The `value` field.
    fn value(&self) -> u16;

    /// [`Self::write_form`] with the flags a parent sets in place of the
    /// ones the value holds.
    #[doc(hidden)]
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecBodiesEntryTwoOverrides) -> Result<(), K::Error> {
        CodecBodiesEntryTwoWire::write_printed_in(self, w, over)
    }

    /// Write the value into `w` by the codec's printed body, which reads
    /// each accessor where the value lies. A parent writes a value it
    /// holds through this, whatever type holds it.
    #[doc(hidden)]
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        self.write_form_in(w, &CodecBodiesEntryTwoOverrides::default())
    }
}

#[doc(hidden)]
pub use self::CodecBodiesEntryTwoSource as CodecBodiesEntryTwoForm;

impl<T: CodecBodiesEntryTwoForm + ?Sized> CodecBodiesEntryTwoForm for &T {
    fn header(&self) -> u8 {
        (**self).header()
    }
    fn value(&self) -> u16 {
        (**self).value()
    }
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecBodiesEntryTwoOverrides) -> Result<(), K::Error> {
        (**self).write_form_in(w, over)
    }
}

/// A value of `CodecBodiesEntryTwo` held in the types a caller already has, which the
/// encode alone reads (docs/adr/0180, D5): each list a slice of its
/// entries' parts within its bound, each body its own parts in place and
/// each byte string a run of slices. It is one form of the value, written
/// by the codec's source trait as a consumer's own value is
/// (docs/adr/0232).
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecBodiesEntryTwoParts {
    /// The `header` field.
    pub header: u8,
    /// The `value` field.
    pub value: u16,
}

impl CodecBodiesEntryTwoForm for CodecBodiesEntryTwoParts {
    fn header(&self) -> u8 {
        self.header
    }
    fn value(&self) -> u16 {
        self.value
    }
}

#[allow(dead_code)]
impl CodecBodiesEntryTwoParts {
    /// Encode the parts into the caller-owned sink: the bytes the codec's
    /// `encode` writes for the value they hold, by the form the build gives
    /// the codec.
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecBodiesEntryTwoWire::encode_form(self, w)
    }
}

#[allow(dead_code)]
impl CodecBodiesEntryTwoParts {
    /// The least value of `CodecBodiesEntryTwo`'s parts: every number zero, every
    /// element a gate decides absent, every list, byte string and text
    /// empty, each body its own least value and the arm of the variant
    /// whose body has one (docs/adr/0180, amendment of 2026-12-13). A
    /// constant, which a writer fills a place no read reads with, as a
    /// slot of a list it stages: the build decided each fact a
    /// constructor of it would check.
    pub const VACANT: Self = Self {
        header: 0,
        value: 0,
    };
}

impl CodecBodiesEntryTwoForm for CodecBodiesEntryTwo {
    fn header(&self) -> u8 {
        self.header
    }
    fn value(&self) -> u16 {
        self.value
    }
}

/// The codec `CodecBodiesEntryTwo` itself: what writes a form of its value (its value,
/// its view or its parts, [`CodecBodiesEntryTwoParts`]), holding no value and naming no
/// storage profile. A parent and every form write through it, so a
/// profile that cannot hold some field is never asked for here
/// (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecBodiesEntryTwoWire;

#[allow(dead_code)]
impl CodecBodiesEntryTwoWire {
    /// Encode the value `src` holds into the caller-owned sink: the bytes
    /// `CodecBodiesEntryTwo::encode` writes for it. A length, a count or a gate flag is
    /// computed from what
    /// `src` holds. Every value `src` can hold has a frame, so the
    /// only error is the sink's (docs/adr/0065).
    pub fn encode_form<S: CodecBodiesEntryTwoForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed(src, w)
    }

    /// [`Self::encode_form`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_printed<S: CodecBodiesEntryTwoForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed_in(src, w, &CodecBodiesEntryTwoOverrides::default())
    }

    /// [`Self::write_printed`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    #[inline(never)]
    pub fn write_printed_in<S: CodecBodiesEntryTwoForm + ?Sized, K: SceSink>(src: &S, w: &mut K, over: &CodecBodiesEntryTwoOverrides) -> Result<(), K::Error> {
        let mut _c_header: u8 = src.header();
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x10) | (u8::from(_o) << 4);
        }
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        w.write_u8(_c_header)?;
        w.write_u8((src.value() >> 8 & 0xFF) as u8)?;
        w.write_u8((src.value() & 0xFF) as u8)?;
        Ok(())
    }

    /// The bytes [`Self::encode_form`] writes for `src`, found without
    /// writing them: the sum of the widths of its fields, each codec it
    /// holds by its own `size_of` (docs/adr/0200).
    #[inline]
    pub fn size_of<S: CodecBodiesEntryTwoForm + ?Sized>(src: &S) -> usize {
        Self::size_of_in(src, &CodecBodiesEntryTwoOverrides::default())
    }

    /// [`Self::size_of`] with the flags a parent sets in place of the
    /// ones `src` holds, the size of `write_printed_in`.
    pub fn size_of_in<S: CodecBodiesEntryTwoForm + ?Sized>(src: &S, over: &CodecBodiesEntryTwoOverrides) -> usize {
        let _ = src;
        let _ = over;
        3
    }
}

impl<S: CodecBodiesEntryTwoForm + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S> for CodecBodiesEntryTwoWire {
    type Error<E> = E;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> where CodecError: From<K::Error> {
        <S as CodecBodiesEntryTwoForm>::write_form(src, w)
    }

    #[inline]
    fn size(src: &S) -> Result<usize, Self::Error<::core::convert::Infallible>> {
        Ok(Self::size_of(src))
    }
}

#[allow(dead_code)]
impl CodecBodiesEntryTwoWire {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: CodecBodiesEntryTwoForm + ?Sized>(src: &S) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: CodecBodiesEntryTwoForm + ?Sized>(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        <S as CodecBodiesEntryTwoForm>::write_form(src, &mut sink)?;
        Ok(sink.position())
    }
}


// ── View (ADR 0049) ──────────────────────────────────────────────────
/// What a read of `CodecBodiesEntryTwoView` asks of the hook it shows each chain entry to
/// (docs/adr/0171): a `ChainHook` of the entry of every chain the read reaches, this
/// codec's and those of every codec it reads. Every type that is all of them is one,
/// `()` among them. The view's table shows each entry it reads to the `ChainHook` of
/// the entry's type, which the trait answers (docs/adr/0180, D4).
#[allow(dead_code)]
pub trait CodecBodiesEntryTwoHook<'f> {
    /// Show `entry`, an entry of the chain `site` the view's table read, to the
    /// `ChainHook` of its type; `None` for an entry of a type no chain the read
    /// reaches holds.
    #[doc(hidden)]
    fn show_table_entry(
        &mut self,
        _site: ::sce_forge_runtime::codec::ChainSite,
        _bytes: &'f [u8],
        _entry: ::sce_forge_runtime::table::ShownEntry<'_, 'f>,
    ) -> Option<Result<(), ::sce_forge_runtime::codec::EntryRefused>> {
        None
    }

    /// Read the body of the entry of the identity `entry_of.1`, whole, of the
    /// chain `entry_of.0` the view's table admitted, which occupies `entry` and
    /// whose rank's body is read by the codec of the number at `place` of the
    /// table of the bodies of its entry codec, as `set` judges it, and show its
    /// view to the hook, by those bodies (docs/adr/0225, D7, amendments of
    /// 2026-12-20); `None` where the read reaches no body of the chain.
    #[doc(hidden)]
    fn read_table_body(
        &mut self,
        _reader: &mut ::sce_forge_runtime::codec::SceReader<'f>,
        _entry_of: (&'static ::sce_forge_runtime::codec::ChainSite, u64),
        _set: &::sce_forge_runtime::codec::AdmissionSet,
        _place: usize,
        _entry: &'f [u8],
    ) -> Option<Result<(), ::sce_forge_runtime::codec::Refusal>> {
        None
    }
}

impl<'f, H: ?Sized> CodecBodiesEntryTwoHook<'f> for H {}

/// A `CodecBodiesEntryTwoHook` as the hook the table of `CodecBodiesEntryTwoView` shows each chain entry to
/// (docs/adr/0180, D4): each entry is shown to the `ChainHook` of its type, as the
/// printed read shows it.
#[allow(dead_code)]
pub struct CodecBodiesEntryTwoTableHook<'h, H: ?Sized>(pub &'h mut H);

impl<'f, H: ?Sized + CodecBodiesEntryTwoHook<'f>> ::sce_forge_runtime::table::TableHook<'f> for CodecBodiesEntryTwoTableHook<'_, H> {
    fn entry(
        &mut self,
        site: ::sce_forge_runtime::codec::ChainSite,
        bytes: &'f [u8],
        entry: ::sce_forge_runtime::table::ShownEntry<'_, 'f>,
    ) -> Result<(), ::sce_forge_runtime::codec::EntryRefused> {
        <H as CodecBodiesEntryTwoHook<'f>>::show_table_entry(self.0, site, bytes, entry).unwrap_or(Ok(()))
    }

    fn read_body(
        &mut self,
        reader: &mut ::sce_forge_runtime::codec::SceReader<'f>,
        entry_of: (&'static ::sce_forge_runtime::codec::ChainSite, u64),
        set: &::sce_forge_runtime::codec::AdmissionSet,
        place: usize,
        entry: &'f [u8],
    ) -> Result<(), ::sce_forge_runtime::codec::Refusal> {
        <H as CodecBodiesEntryTwoHook<'f>>::read_table_body(self.0, reader, entry_of, set, place, entry).unwrap_or(Ok(()))
    }
}

/// How a list of `CodecBodiesEntryTwo` reads its entries when it carries nothing from one
/// entry to the next: one walk for every such list of every codec.
#[allow(dead_code)]
pub struct CodecBodiesEntryTwoWalk;

impl ::sce_forge_runtime::codec::ListWalk<0> for CodecBodiesEntryTwoWalk {
    type Entry<'b> = CodecBodiesEntryTwoView;

    #[inline(always)]
    fn read<'b>(_r: &mut SceReader<'b>, _a: &[u8; 0]) -> Self::Entry<'b> {
        CodecBodiesEntryTwoView::read_with(_r, &mut ())
    }

    fn advance(_e: &Self::Entry<'_>, _s: &mut [u8; 0]) {  }
}

impl<'f, H: CodecBodiesEntryTwoHook<'f>> ::sce_forge_runtime::codec::ListWalkWith<'f, H, 0> for CodecBodiesEntryTwoWalk {
    #[inline(always)]
    fn read_with(_r: &mut SceReader<'f>, _a: &[u8; 0], _h: &mut H) -> Self::Entry<'f> {
        CodecBodiesEntryTwoView::read_with(_r, _h)
    }
}

/// The number each carrier of `CodecBodiesEntryTwo` holds, by its place among its
/// fields: what the scan of a chain of it reads its rule's ranges off
/// (docs/adr/0173).
impl ::sce_forge_runtime::codec::EntryCarriers for CodecBodiesEntryTwoView {
    #[inline]
    fn carrier(&self, field: u8) -> u64 {
        match field {
            0 => u64::from(self.header),
            _ => 0,
        }
    }
}
// `CodecBodiesEntryTwo` holds no bounded list, embedded body or variant, so a
// view of it would hold what it holds. Its view is the codec itself under the
// name every codec's view has, which lets a codec that embeds, lists or
// dispatches to it name `CodecBodiesEntryTwoView` whatever kind of codec it is.
#[allow(dead_code)]
pub type CodecBodiesEntryTwoView = CodecBodiesEntryTwo;

#[allow(dead_code)]
impl CodecBodiesEntryTwo {
    /// Fill `_out` with what this value says, as the view of any other codec
    /// does (`CodecBodiesEntryTwoView` is this type, so it takes part in the same
    /// call).
    // The name every view's method has (ADR 0049), which borrows because a
    // view is read, not consumed. Clippy leaves an exported method's name
    // alone; a crate that includes this module privately is asked to rename
    // it, and the one name is what lets a codec reach every view it holds.
    #[allow(clippy::wrong_self_convention)]
    pub fn into_builder(&self, _out: &mut Self) -> Result<(), CodecError> {
        _out.clone_from(self);
        Ok(())
    }
}
