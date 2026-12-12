#![doc = "SCE-MAP: codec_zenoh_undecl_subscriber:46 :: _forge_body"]
// SCE-MAP: codec_zenoh_undecl_subscriber:46 :: _forge_body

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

use super::codec_zenoh_decl_ext_keyexpr::CodecZenohDeclExtKeyexprView;

// pub API: codecs are intended for cross-crate consumption (SCE_FORGE.md
// §6 codec). The kind-agnostic conformance harness only references a
// subset of fixtures, so unused-but-pub fields/methods would otherwise
// trigger dead_code on every codec build.
use super::codec_zenoh_decl_ext_keyexpr::CodecZenohDeclExtKeyexprOwned;
/// What `CodecZenohUndeclSubscriberIn` and the codecs it holds ask of a storage profile.
#[allow(dead_code)]
pub trait CodecZenohUndeclSubscriberStorage: ::core::fmt::Debug + Clone + PartialEq + super::codec_zenoh_decl_ext_keyexpr::CodecZenohDeclExtKeyexprStorage {}

impl<S: ::core::fmt::Debug + Clone + PartialEq + super::codec_zenoh_decl_ext_keyexpr::CodecZenohDeclExtKeyexprStorage> CodecZenohUndeclSubscriberStorage for S {}

/// What `CodecZenohUndeclSubscriberIn<Lent<'a, D>>` asks of the profile `D`: how it holds
/// the lists of `CodecZenohUndeclSubscriber` and of the codecs it holds, since the lent
/// form borrows every byte string and text from the frame (docs/adr/0077 §7).
#[allow(dead_code)]
pub trait CodecZenohUndeclSubscriberLentStorage: ::core::fmt::Debug + Clone + PartialEq + super::codec_zenoh_decl_ext_keyexpr::CodecZenohDeclExtKeyexprLentStorage {}

impl<D: ::core::fmt::Debug + Clone + PartialEq + super::codec_zenoh_decl_ext_keyexpr::CodecZenohDeclExtKeyexprLentStorage> CodecZenohUndeclSubscriberLentStorage for D {}

/// What a decode of a frame of the lifetime `'f` asks of a storage profile
/// beside CodecZenohUndeclSubscriberStorage: how it stores each field of that frame.
/// Where the build reads the value by its table, the profile also states
/// itself (CodecZenohUndeclSubscriberStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecZenohUndeclSubscriberFrom<'f>: CodecZenohUndeclSubscriberStorage + super::codec_zenoh_decl_ext_keyexpr::CodecZenohDeclExtKeyexprFrom<'f> {
    /// Read a `CodecZenohUndeclSubscriberIn` through `cursor` in the form the build
    /// gives it: by its table, or by its printed body.
    #[doc(hidden)]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, z: u8) -> CodecZenohUndeclSubscriberIn<Self>
    where
        Self: Sized;

    /// [`Self::read_by_form`] into `out`, which the read writes over.
    #[doc(hidden)]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecZenohUndeclSubscriberIn<Self>, z: u8)
    where
        Self: Sized;
}

impl<'f, S: CodecZenohUndeclSubscriberStorage + super::codec_zenoh_decl_ext_keyexpr::CodecZenohDeclExtKeyexprFrom<'f>> CodecZenohUndeclSubscriberFrom<'f> for S {
    #[inline]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, z: u8) -> CodecZenohUndeclSubscriberIn<S> {
        CodecZenohUndeclSubscriberIn::<S>::read(cursor, z)
    }

    #[inline]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecZenohUndeclSubscriberIn<S>, z: u8) {
        CodecZenohUndeclSubscriberIn::<S>::read_into(cursor, out, z);
    }
}

/// What a table of `CodecZenohUndeclSubscriberIn`, or of a codec it holds, asks of a
/// storage profile beside CodecZenohUndeclSubscriberStorage: that the profile and the
/// container of each field state their layouts (docs/adr/0180, D2). The impls
/// that read and write a value by its table ask it, and no public signature
/// does; the profile holds every codec its build keeps printed without it.
#[allow(dead_code)]
pub trait CodecZenohUndeclSubscriberStated: CodecZenohUndeclSubscriberStorage + ::sce_forge_runtime::table::StatedProfile + super::codec_zenoh_decl_ext_keyexpr::CodecZenohDeclExtKeyexprStated {}

impl<S: CodecZenohUndeclSubscriberStorage + ::sce_forge_runtime::table::StatedProfile + super::codec_zenoh_decl_ext_keyexpr::CodecZenohDeclExtKeyexprStated> CodecZenohUndeclSubscriberStated for S {}

/// What an encode of `CodecZenohUndeclSubscriberIn` asks of a storage profile beside
/// CodecZenohUndeclSubscriberStorage: that each codec it holds is written at the profile
/// too, and where the build writes the value by its table, that the profile
/// states itself (CodecZenohUndeclSubscriberStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecZenohUndeclSubscriberWrite: CodecZenohUndeclSubscriberStorage + super::codec_zenoh_decl_ext_keyexpr::CodecZenohDeclExtKeyexprWrite {
    /// Write `value` into `w` in the form the build gives it: by its table,
    /// or by its printed body, with the flags a parent sets where the codec
    /// has any (docs/adr/0180, D5).
    #[doc(hidden)]
    fn write_by_form<K: SceSink>(value: &CodecZenohUndeclSubscriberIn<Self>, w: &mut K) -> Result<(), K::Error>
    where
        Self: Sized;
}

impl<S: CodecZenohUndeclSubscriberStorage + super::codec_zenoh_decl_ext_keyexpr::CodecZenohDeclExtKeyexprWrite> CodecZenohUndeclSubscriberWrite for S {
    #[inline]
    fn write_by_form<K: SceSink>(value: &CodecZenohUndeclSubscriberIn<S>, w: &mut K) -> Result<(), K::Error> {
        CodecZenohUndeclSubscriberWire::write_printed(value, w)
    }
}
// `CodecZenohUndeclSubscriberIn<S>` is the one value this codec has, at the storage
// profile `S` (docs/adr/0077 §7). `CodecZenohUndeclSubscriber<'a>` is it on `Lent`, which
// borrows bytes and text from the frame, and `CodecZenohUndeclSubscriberOwned<S>` names it
// at a profile that holds them.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
pub struct CodecZenohUndeclSubscriberIn<S: CodecZenohUndeclSubscriberStorage> {
    pub id: u32,
    pub ext_keyexpr: ::sce_forge_runtime::codec::Maybe<CodecZenohDeclExtKeyexprOwned<S>>,
}

/// The eager form: bytes and text borrowed from the frame, lists held inline.
#[allow(dead_code)]
pub type CodecZenohUndeclSubscriber<'a> = CodecZenohUndeclSubscriberIn<::sce_forge_runtime::codec::Lent<'a>>;

/// The value at a profile that holds its bytes and text.
#[allow(dead_code)]
pub type CodecZenohUndeclSubscriberOwned<S = ::sce_forge_runtime::codec::DefaultStorage> = CodecZenohUndeclSubscriberIn<S>;

impl<S: CodecZenohUndeclSubscriberStorage> Default for CodecZenohUndeclSubscriberIn<S> {
    fn default() -> Self {
        Self {
            id: Default::default(),
            ext_keyexpr: Default::default(),
        }
    }
}

// `CodecZenohUndeclSubscriber` is not a table of its value's layout (docs/adr/0180, D1):
// its caller hands it flag inputs, which no table reads, so every build reads and writes it by its printed body.

#[allow(dead_code)]
impl<S: CodecZenohUndeclSubscriberStorage> CodecZenohUndeclSubscriberIn<S> {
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
    pub fn decode<'f>(cursor: &mut SceCursor<'f>, z: u8) -> Result<Self, CodecError> where S: CodecZenohUndeclSubscriberFrom<'f> {
        let mut _out = Self::default();
        Self::decode_into(cursor, &mut _out, z)?;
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
    pub fn decode_into<'f>(cursor: &mut SceCursor<'f>, _out: &mut Self, z: u8) -> Result<(), CodecError> where S: CodecZenohUndeclSubscriberFrom<'f> {
        cursor.read_frame(|cursor| Self::read_into(cursor, _out, z))
    }

    /// Read the frame through `cursor`, the frame's reader, into `_out`: every
    /// read total, each refusal recorded in the reader and the first of them
    /// the frame's verdict, which the reader says once the frame is read
    /// (docs/adr/0128). A codec that embeds or dispatches to this one reads it
    /// through its own reader, so one frame has one verdict, and through this
    /// one function, out of line where the set reads it from two sites or more
    /// so that no site holds a copy (docs/adr/0136, docs/adr/0137).
    pub fn read_into<'f>(cursor: &mut SceReader<'f>, _out: &mut Self, z: u8) where S: CodecZenohUndeclSubscriberFrom<'f> {
        // Declared-but-unconsumed flag inputs: defensive suppress per declared
        // `<sce:flag-input>` so codecs that haven't (yet) consumed an
        // input via `present-if` compile cleanly. The validator enforces
        // declaration; consumption is a per-codec design choice.
        let _ = z;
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
        let id = cursor.read_vle_u32();
        if (z & 0x01u8) != 0 {
            CodecZenohDeclExtKeyexprOwned::<S>::read_into(cursor, _out.ext_keyexpr.get_or_insert_with(CodecZenohDeclExtKeyexprOwned::<S>::default));
        } else {
            _out.ext_keyexpr = Default::default();
        }
        _out.id = id;

    }

    /// [`Self::read_into`] of a value of its own: a list's entry, which the
    /// list then holds.
    pub fn read<'f>(cursor: &mut SceReader<'f>, z: u8) -> Self where S: CodecZenohUndeclSubscriberFrom<'f> {
        let mut _out = Self::default();
        Self::read_into(cursor, &mut _out, z);
        _out
    }

    /// The largest frame of this codec: no value encodes to more bytes.
    /// What `encode_to_vec` reserves, and the size of a caller-owned
    /// `SliceSink` that holds every frame.
    pub const MAX_ENCODED_BYTES: usize = 65560;

    /// Encode `self` into the caller-owned sink. Every value has a frame
    /// (docs/adr/0065), so the only error is the sink's own:
    /// `CodecError::BufferOverflow` from a bounded sink when the destination
    /// has insufficient remaining capacity, and none from a sink that cannot
    /// refuse (`VecSink`, `CountSink`).
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> where S: CodecZenohUndeclSubscriberWrite {
        CodecZenohUndeclSubscriberWire::encode_form(self, w)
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
        pub fn encode_to_vec(&self) -> Vec<u8> where S: CodecZenohUndeclSubscriberWrite {
            let mut _sce_v: Vec<u8> = Vec::with_capacity(Self::MAX_ENCODED_BYTES);
            let Ok(()) = self.encode(&mut VecSink::new(&mut _sce_v));
            _sce_v
        }
    }
}

// ── Form (docs/adr/0180, D5) ─────────────────────────────────────────
/// The forms of `CodecZenohUndeclSubscriber` its printed body writes, each read through these
/// accessors and written by the form the build gives the codec. A length,
/// a count or the flag a gated field is announced by is not among them;
/// the encode computes those from what is.
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecZenohUndeclSubscriberSource`], by filling the
/// parts ([`CodecZenohUndeclSubscriberParts::of`]).
#[doc(hidden)]
pub trait CodecZenohUndeclSubscriberForm: ::sce_forge_runtime::__private::Form {
    /// The `id` field.
    fn id(&self) -> u32;
    /// The `ext_keyexpr` field.
    fn ext_keyexpr(&self) -> Option<&impl super::codec_zenoh_decl_ext_keyexpr::CodecZenohDeclExtKeyexprForm>;

    /// Write the value into `w` by the form the build gives the codec: its
    /// printed body, or its table. A parent writes a value it holds
    /// through this, whatever form the value is in.
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error>;
}

impl<T: CodecZenohUndeclSubscriberForm + ?Sized> CodecZenohUndeclSubscriberForm for &T {
    fn id(&self) -> u32 {
        (**self).id()
    }
    fn ext_keyexpr(&self) -> Option<&impl super::codec_zenoh_decl_ext_keyexpr::CodecZenohDeclExtKeyexprForm> {
        (**self).ext_keyexpr()
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        (**self).write_form(w)
    }
}

// ── Source (ADR 0058) ────────────────────────────────────────────────
/// What a value of `CodecZenohUndeclSubscriber` says: its presented fields, each in the type
/// its parts hold it in.
/// A consumer's type implements it, and its value reaches the encode through
/// the parts it fills ([`CodecZenohUndeclSubscriberParts::of`]), the one way in. A length, a count or
/// the flag a gated field is announced by is not among them; the encode
/// computes those from what is.
pub trait CodecZenohUndeclSubscriberSource {
    /// The `id` field.
    fn id(&self) -> u32;
    /// The `ext_keyexpr` field.
    fn ext_keyexpr(&self) -> Option<super::codec_zenoh_decl_ext_keyexpr::CodecZenohDeclExtKeyexprParts<'_>>;
}

/// A value of `CodecZenohUndeclSubscriber` held in the types a caller already has, which the
/// encode alone reads (docs/adr/0180, D5): each list a slice of its
/// entries' parts within its bound, each body its own parts in place and
/// each byte string a run of slices. A consumer's value is read into it
/// by [`Self::of`], the one way it reaches the encode.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecZenohUndeclSubscriberParts<'a> {
    /// The `id` field.
    pub id: u32,
    /// The `ext_keyexpr` field.
    pub ext_keyexpr: ::sce_forge_runtime::codec::Maybe<super::codec_zenoh_decl_ext_keyexpr::CodecZenohDeclExtKeyexprParts<'a>>,
}

impl<'a> ::sce_forge_runtime::__private::Form for CodecZenohUndeclSubscriberParts<'a> {}

impl<'a> CodecZenohUndeclSubscriberForm for CodecZenohUndeclSubscriberParts<'a> {
    fn id(&self) -> u32 {
        self.id
    }
    fn ext_keyexpr(&self) -> Option<&impl super::codec_zenoh_decl_ext_keyexpr::CodecZenohDeclExtKeyexprForm> {
        self.ext_keyexpr.as_option()
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecZenohUndeclSubscriberWire::write_printed(self, w)
    }
}

#[allow(dead_code)]
impl<'a> CodecZenohUndeclSubscriberParts<'a> {
    /// The parts of what `src` says, each accessor of [`CodecZenohUndeclSubscriberSource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecZenohUndeclSubscriberSource + ?Sized>(src: &'a S) -> Self {
        Self {
            id: src.id(),
            ext_keyexpr: src.ext_keyexpr().into(),
        }
    }

    /// Encode the parts into the caller-owned sink: the bytes the codec's
    /// `encode` writes for the value they hold, by the form the build gives
    /// the codec.
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecZenohUndeclSubscriberWire::encode_form(self, w)
    }
}

impl<S: CodecZenohUndeclSubscriberWrite> ::sce_forge_runtime::__private::Form for CodecZenohUndeclSubscriberOwned<S> {}

impl<S: CodecZenohUndeclSubscriberWrite> CodecZenohUndeclSubscriberForm for CodecZenohUndeclSubscriberOwned<S> {
    fn id(&self) -> u32 {
        self.id
    }
    fn ext_keyexpr(&self) -> Option<&impl super::codec_zenoh_decl_ext_keyexpr::CodecZenohDeclExtKeyexprForm> {
        self.ext_keyexpr.as_option()
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecZenohUndeclSubscriberWire::write_printed(self, w)
    }
}

impl<'a> ::sce_forge_runtime::__private::Form for CodecZenohUndeclSubscriberView<'a> {}

impl<'a> CodecZenohUndeclSubscriberForm for CodecZenohUndeclSubscriberView<'a> {
    fn id(&self) -> u32 {
        self.id
    }
    fn ext_keyexpr(&self) -> Option<&impl super::codec_zenoh_decl_ext_keyexpr::CodecZenohDeclExtKeyexprForm> {
        self.ext_keyexpr.as_option()
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecZenohUndeclSubscriberWire::write_printed(self, w)
    }
}

/// The codec `CodecZenohUndeclSubscriber` itself: what writes a form of its value (its value,
/// its view or its parts, [`CodecZenohUndeclSubscriberParts`]), holding no value and naming no
/// storage profile. A parent and every form write through it, so a
/// profile that cannot hold some field is never asked for here
/// (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecZenohUndeclSubscriberWire;

#[allow(dead_code)]
impl CodecZenohUndeclSubscriberWire {
    /// Encode the value `src` holds into the caller-owned sink: the bytes
    /// `CodecZenohUndeclSubscriber::encode` writes for it. A length, a count or a gate flag is
    /// computed from what
    /// `src` holds. Every value `src` can hold has a frame, so the
    /// only error is the sink's (docs/adr/0065).
    pub fn encode_form<S: CodecZenohUndeclSubscriberForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed(src, w)
    }

    /// The flag-input `Z` that `src` says: set exactly when `ext_keyexpr` is present.
    /// A parent hands the decode this bit and derives it from here for the
    /// encode.
    pub fn input_z<S: CodecZenohUndeclSubscriberForm + ?Sized>(src: &S) -> bool {
        CodecZenohUndeclSubscriberForm::ext_keyexpr(src).is_some()
    }

    /// [`Self::encode_form`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_printed<S: CodecZenohUndeclSubscriberForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        w.write_vle_u32(src.id())?;
        if let Some(_v) = src.ext_keyexpr() {
            super::codec_zenoh_decl_ext_keyexpr::CodecZenohDeclExtKeyexprForm::write_form(_v, w)?;
        }
        Ok(())
    }

    /// The bytes [`Self::encode_form`] writes for `src`, found without
    /// writing them: the sum of the widths of its fields, each codec it
    /// holds by its own `size_of` (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    pub fn size_of<S: CodecZenohUndeclSubscriberForm + ?Sized>(src: &S) -> usize {
        let mut _n: usize = 0;
        _n += ::sce_forge_runtime::codec::vle_width(u64::from(src.id()), 32);
        if let Some(_v) = src.ext_keyexpr() {
            _n += super::codec_zenoh_decl_ext_keyexpr::CodecZenohDeclExtKeyexprWire::size_of(_v);
        }
        _n
    }
}

impl<S: CodecZenohUndeclSubscriberForm + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S> for CodecZenohUndeclSubscriberWire {
    type Error<E> = E;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> where CodecError: From<K::Error> {
        <S as CodecZenohUndeclSubscriberForm>::write_form(src, w)
    }

    #[inline]
    fn size(src: &S) -> Result<usize, Self::Error<::core::convert::Infallible>> {
        Ok(Self::size_of(src))
    }
}

#[allow(dead_code)]
impl CodecZenohUndeclSubscriberWire {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: CodecZenohUndeclSubscriberForm + ?Sized>(src: &S) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: CodecZenohUndeclSubscriberForm + ?Sized>(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        <S as CodecZenohUndeclSubscriberForm>::write_form(src, &mut sink)?;
        Ok(sink.position())
    }
}


// ── View (ADR 0049) ──────────────────────────────────────────────────
/// What a read of `CodecZenohUndeclSubscriberView` asks of the hook it shows each chain entry to
/// (docs/adr/0171): a `ChainHook` of the entry of every chain the read reaches, this
/// codec's and those of every codec it reads. Every type that is all of them is one,
/// `()` among them. The view's table shows each entry it reads to the `ChainHook` of
/// the entry's type, which the trait answers (docs/adr/0180, D4).
#[allow(dead_code)]
pub trait CodecZenohUndeclSubscriberHook<'f>: super::codec_zenoh_decl_ext_keyexpr::CodecZenohDeclExtKeyexprHook<'f> {
    /// Whether the `ChainHook` of the type of `entry`, an entry the view's table
    /// reads, judges the entries of a chain by what it admits; `None` for an entry
    /// of a type no chain the read reaches holds.
    #[doc(hidden)]
    fn table_admits(&self, entry: &'static ::sce_forge_runtime::table::TableKey) -> Option<bool> {
        if let Some(admits) = <Self as super::codec_zenoh_decl_ext_keyexpr::CodecZenohDeclExtKeyexprHook<'f>>::table_admits(self, entry) {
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
        if let Some(shown) = <Self as super::codec_zenoh_decl_ext_keyexpr::CodecZenohDeclExtKeyexprHook<'f>>::show_table_entry(self, site, bytes, entry) {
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
        if let Some(set) = <Self as super::codec_zenoh_decl_ext_keyexpr::CodecZenohDeclExtKeyexprHook<'f>>::table_admission(self, entry, site) {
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
        <Self as super::codec_zenoh_decl_ext_keyexpr::CodecZenohDeclExtKeyexprHook<'f>>::table_refused(self, entry, site, refused)
    }
}

impl<'f, H: ?Sized> CodecZenohUndeclSubscriberHook<'f> for H where H: super::codec_zenoh_decl_ext_keyexpr::CodecZenohDeclExtKeyexprHook<'f> {}

/// A `CodecZenohUndeclSubscriberHook` as the hook the table of `CodecZenohUndeclSubscriberView` shows each chain entry to
/// (docs/adr/0180, D4): each entry is shown to the `ChainHook` of its type, as the
/// printed read shows it, and judged by what its chain admits where that hook reads
/// as a participant.
#[allow(dead_code)]
pub struct CodecZenohUndeclSubscriberTableHook<'h, H: ?Sized>(pub &'h mut H);

impl<'f, H: ?Sized + CodecZenohUndeclSubscriberHook<'f>> ::sce_forge_runtime::table::TableHook<'f> for CodecZenohUndeclSubscriberTableHook<'_, H> {
    fn admits(&self, entry: &'static ::sce_forge_runtime::table::TableKey) -> bool {
        <H as CodecZenohUndeclSubscriberHook<'f>>::table_admits(self.0, entry).unwrap_or(true)
    }

    fn entry(
        &mut self,
        site: ::sce_forge_runtime::codec::ChainSite,
        bytes: &'f [u8],
        entry: ::sce_forge_runtime::table::ShownEntry<'_, 'f>,
    ) -> Result<(), ::sce_forge_runtime::codec::EntryRefused> {
        <H as CodecZenohUndeclSubscriberHook<'f>>::show_table_entry(self.0, site, bytes, entry).unwrap_or(Ok(()))
    }

    fn admission(
        &self,
        entry: &'static ::sce_forge_runtime::table::TableKey,
        site: ::sce_forge_runtime::codec::ChainSite,
    ) -> &'static ::sce_forge_runtime::codec::AdmissionSet {
        <H as CodecZenohUndeclSubscriberHook<'f>>::table_admission(self.0, entry, site)
            .unwrap_or(&::sce_forge_runtime::codec::AdmissionSet::DOCUMENT)
    }

    fn refused(
        &mut self,
        entry: &'static ::sce_forge_runtime::table::TableKey,
        site: ::sce_forge_runtime::codec::ChainSite,
        refused: ::sce_forge_runtime::codec::RefusedEntry,
    ) {
        <H as CodecZenohUndeclSubscriberHook<'f>>::table_refused(self.0, entry, site, refused);
    }
}

/// How a list of `CodecZenohUndeclSubscriber` reads its entries when it carries nothing from one
/// entry to the next: one walk for every such list of every codec.
#[allow(dead_code)]
pub struct CodecZenohUndeclSubscriberWalk;

impl ::sce_forge_runtime::codec::ListWalk<1> for CodecZenohUndeclSubscriberWalk {
    type Entry<'b> = CodecZenohUndeclSubscriberView<'b>;

    #[inline(always)]
    fn read<'b>(_r: &mut SceReader<'b>, _a: &[u8; 1]) -> Self::Entry<'b> {
        CodecZenohUndeclSubscriberView::read_with(_r, _a[0], &mut ())
    }

    fn advance(_e: &Self::Entry<'_>, _s: &mut [u8; 1]) {  }
}

impl<'f, H: CodecZenohUndeclSubscriberHook<'f>> ::sce_forge_runtime::codec::ListWalkWith<'f, H, 1> for CodecZenohUndeclSubscriberWalk {
    #[inline(always)]
    fn read_with(_r: &mut SceReader<'f>, _a: &[u8; 1], _h: &mut H) -> Self::Entry<'f> {
        CodecZenohUndeclSubscriberView::read_with(_r, _a[0], _h)
    }
}

/// The number each carrier of `CodecZenohUndeclSubscriber` holds, by its place among its
/// fields: what the scan of a chain of it reads its rule's ranges off
/// (docs/adr/0173).
impl<'a> ::sce_forge_runtime::codec::EntryCarriers for CodecZenohUndeclSubscriberView<'a> {
    #[inline]
    fn carrier(&self, _field: u8) -> u64 {
        0
    }
}
// `CodecZenohUndeclSubscriberView` is what a decode of `CodecZenohUndeclSubscriber` learned, not a
// copy of what the wire repeated: a scalar, a string or a bytes field is held
// as `CodecZenohUndeclSubscriber` holds it, an embedded body or a variant arm as its
// own view, and a bounded list as the frame it was read from, how many entries
// it holds and what a walk needs to read them again (`ListView`). Its size
// depends on the number of fields and not on any `sce:max-count`, so moving
// one copies a few words however long its lists may be. `decode` refuses the
// frames `CodecZenohUndeclSubscriber::decode` refuses, with the same error: the entries
// are decoded once to check them, and a walk afterwards cannot fail.
#[allow(dead_code)]
#[repr(C)]
#[derive(Default, Debug, Clone, PartialEq)]
pub struct CodecZenohUndeclSubscriberView<'a> {
    pub id: u32,
    pub ext_keyexpr: ::sce_forge_runtime::codec::Maybe<CodecZenohDeclExtKeyexprView<'a>>,
}

#[allow(dead_code)]
impl<'a> CodecZenohUndeclSubscriberView<'a> {
    /// A view with every field at its own type's [`Default`]: the destination
    /// [`Self::decode_into`] fills.
    pub fn new() -> Self {
        Self::default()
    }

    /// Decode the next frame from `cursor`: the bytes, the bounds and the
    /// errors of [`CodecZenohUndeclSubscriberIn::decode`], held as a view. On success the
    /// cursor advances past the consumed bytes; on a refusal it does not move.
    /// The view is the value its read builds, answered as it is: no default of
    /// it is made first and copied over (docs/adr/0137).
    pub fn decode(cursor: &mut SceCursor<'a>, z: u8) -> Result<Self, CodecError> {
        cursor.read_frame(|cursor| Self::read(cursor, z))
    }

    /// [`Self::decode`] into a destination the caller owns, read where it
    /// stands ([`Self::read_into`]): no view is built elsewhere and copied in
    /// (docs/adr/0227). On `Err`, `_out` holds what the reads made of the
    /// frame and is not to be read.
    pub fn decode_into(cursor: &mut SceCursor<'a>, _out: &mut Self, z: u8) -> Result<(), CodecError> {
        cursor.read_frame(|cursor| Self::read_into(cursor, _out, z))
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
    pub fn read(cursor: &mut SceReader<'a>, z: u8) -> Self {
        let _hook = &mut ();
        // Declared-but-unconsumed flag inputs: defensive suppress per declared
        // `<sce:flag-input>` so codecs that haven't (yet) consumed an
        // input via `present-if` compile cleanly. The validator enforces
        // declaration; consumption is a per-codec design choice.
        let _ = z;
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
        let id = cursor.read_vle_u32();
        #[allow(clippy::needless_late_init)]
        let ext_keyexpr: Option<CodecZenohDeclExtKeyexprView<'a>>;
        if (z & 0x01u8) != 0 {
            ext_keyexpr = Some(CodecZenohDeclExtKeyexprView::read_with(cursor, _hook));
        } else {
            ext_keyexpr = Default::default();
        }
        Self {
            id,
            ext_keyexpr: ext_keyexpr.into(),
        }

    }

    /// [`Self::read`], under the name every view reads with a chain hook
    /// (docs/adr/0130): no read of this view reaches a chain, so `_hook` is
    /// shown nothing and the read is one body whatever the hook
    /// (docs/adr/0195).
    #[inline(always)]
    pub fn read_with<H: CodecZenohUndeclSubscriberHook<'a>>(cursor: &mut SceReader<'a>, z: u8, _hook: &mut H) -> Self {
        Self::read(cursor, z)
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
    pub fn read_into(cursor: &mut SceReader<'a>, _out: &mut Self, z: u8) {
        let _hook = &mut ();
        // Declared-but-unconsumed flag inputs: defensive suppress per declared
        // `<sce:flag-input>` so codecs that haven't (yet) consumed an
        // input via `present-if` compile cleanly. The validator enforces
        // declaration; consumption is a per-codec design choice.
        let _ = z;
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
        let id = cursor.read_vle_u32();
        if (z & 0x01u8) != 0 {
            if let Some(_b) = _out.ext_keyexpr.as_option_mut() {
                CodecZenohDeclExtKeyexprView::read_into_with(cursor, _b, _hook);
            } else {
                _out.ext_keyexpr.set(CodecZenohDeclExtKeyexprView::read_with(cursor, _hook));
            }
        } else {
            _out.ext_keyexpr = Default::default();
        }
        _out.id = id;

    }

    /// [`Self::read_into`], under the name every view reads into its place
    /// with a chain hook: no read of this view reaches a chain, so `_hook` is
    /// shown nothing and the read is one body whatever the hook
    /// (docs/adr/0195, docs/adr/0227).
    #[inline(always)]
    pub fn read_into_with<H: CodecZenohUndeclSubscriberHook<'a>>(cursor: &mut SceReader<'a>, _out: &mut Self, z: u8, _hook: &mut H) {
        Self::read_into(cursor, _out, z);
    }

    /// [`Self::decode_into`] with each chain entry shown to `hook`
    /// ([`Self::read_into_with`]), read where `_out` stands
    /// (docs/adr/0227); the frame's verdict is the first refusal, the hook's
    /// among them.
    pub fn decode_with<H: CodecZenohUndeclSubscriberHook<'a>>(cursor: &mut SceCursor<'a>, _out: &mut Self, z: u8, hook: &mut H) -> Result<(), CodecError> {
        cursor.read_frame(|cursor| Self::read_into_with(cursor, _out, z, hook))
    }

    /// Fill `_out`, the builder form [`CodecZenohUndeclSubscriberIn`] a sender fills and
    /// encodes, with what this view says: every field, each embedded body, the
    /// variant arm, and each list entry as the walk yields it, built in the
    /// destination where it will live. Fails only where the destination cannot
    /// hold it, which a destination of the same declared bounds does.
    // The name every view's method has (ADR 0049), which borrows because a
    // view is read, not consumed. Clippy leaves an exported method's name
    // alone; a crate that includes this module privately is asked to rename
    // it, and the one name is what lets a codec reach every view it holds.
    #[allow(clippy::wrong_self_convention)]
    pub fn into_builder<D>(&self, _out: &mut CodecZenohUndeclSubscriberIn<::sce_forge_runtime::codec::Lent<'a, D>>) -> Result<(), CodecError> where D: CodecZenohUndeclSubscriberLentStorage {
        _out.id = self.id;
        match self.ext_keyexpr.as_option() {
            Some(_b) => _b.into_builder(_out.ext_keyexpr.insert(Default::default()))?,
            None => _out.ext_keyexpr = Default::default(),
        }
        Ok(())
    }

    /// Worst-case encoded byte count for this codec, as
    /// [`CodecZenohUndeclSubscriberIn::MAX_ENCODED_BYTES`].
    pub const MAX_ENCODED_BYTES: usize = 65560;

    /// Encode what this view says into the caller-owned sink: the bytes
    /// [`CodecZenohUndeclSubscriberIn::encode`] writes for the value [`Self::into_builder`]
    /// fills, written straight from the view, walking each list, without the
    /// builder. It writes the canonical wire, not the frame the view was decoded
    /// from, so a frame `decode` accepted in a form that is not canonical is
    /// not passed on as it came.
    pub fn encode<S: SceSink>(&self, w: &mut S) -> Result<(), S::Error> {
        CodecZenohUndeclSubscriberWire::encode_form(self, w)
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

// ── Owned projection (storage-parameterised native form) ─────────────
// `CodecZenohUndeclSubscriber<'a>` above is a zero-copy view borrowing the decode
// buffer. Consumers that persist a decoded value beyond the buffer's
// lifetime — including the self-contained bounded-collection that stores
// elements by value — call `.try_into_owned()` for this lifetime-free
// `CodecZenohUndeclSubscriberOwned`. The rkyv-style Archived(borrowed) ↔ native
// (owned) split, both generated from the one SCXML source (SSOT).
//
// The owned form is parameterised by a storage profile rather than fixed at
// build-configuration time: `CodecZenohUndeclSubscriberOwned<Heap>` holds growable
// containers with the declared capacities advisory, `CodecZenohUndeclSubscriberOwned<Inline>`
// holds every field inline at its declared capacity and never allocates, and
// both exist in the same binary. `CodecZenohUndeclSubscriberOwned` alone is the build's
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
// `let v: CodecZenohUndeclSubscriberOwned = CodecZenohUndeclSubscriberOwned { .. };`
// — because the fields reach the profile through its associated container
// types, which cannot be run backwards to recover the profile from a value.
// Naming it once is also what lets each field's container infer, so no call
// site repeats a capacity. A capacity is not in this file at all except as
// what `Inline` holds: a deployment answers for the same tags from its own.

// The lent value at any profile `D` that holds its lists: what a decode of a
// frame gives where bytes and text borrow it, `CodecZenohUndeclSubscriber<'a>` being it
// at `Inline` (docs/adr/0077 §7).
#[allow(dead_code)]
impl<'a, D> CodecZenohUndeclSubscriberIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecZenohUndeclSubscriberLentStorage {
    /// Deep-copy this borrowed zero-copy view into an owned, lifetime-free
    /// [`CodecZenohUndeclSubscriberOwned`] held in the given storage profile. Call at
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
    pub fn try_into_owned_in<S: CodecZenohUndeclSubscriberFrom<'a>>(self) -> Result<CodecZenohUndeclSubscriberOwned<S>, CodecError> {
        Ok(CodecZenohUndeclSubscriberOwned {
            id: self.id,
            ext_keyexpr: self.ext_keyexpr.into_option().map(|_v| _v.try_into_owned_in::<S>()).transpose()?.into(),
        })
    }

    /// The same projection at the build's default storage profile — growable
    /// where an allocator exists, inline on the heap-free tier.
    pub fn try_into_owned(self) -> Result<CodecZenohUndeclSubscriberOwned, CodecError> {
        self.try_into_owned_in()
    }
}

#[allow(dead_code)]
impl<S: CodecZenohUndeclSubscriberStorage> CodecZenohUndeclSubscriberOwned<S> {
    /// Re-borrow this owned value back into the zero-copy borrowed view —
    /// the inverse of `try_into_owned_in`. `encode` lives only on the
    /// borrowed view (the owned form is read-only), so an owned consumer
    /// reaches it via `as_borrowed` then `encode` / `encode_to_vec`.
    /// Each field is projected by reference — a cheap re-borrow, not a copy.
    pub fn as_borrowed(&self) -> CodecZenohUndeclSubscriberIn<::sce_forge_runtime::codec::Lent<'_, S>> {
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
    pub fn as_borrowed_into<'o>(&'o self, _out: &mut CodecZenohUndeclSubscriberIn<::sce_forge_runtime::codec::Lent<'o, S>>) {
        _out.id = self.id;
        match self.ext_keyexpr.as_option() {
            Some(_v) => _v.as_borrowed_into(_out.ext_keyexpr.insert(Default::default())),
            None => _out.ext_keyexpr = Default::default(),
        }
        
    }

    /// Move this value to a different storage profile — growable to inline
    /// when handing it to a path that must not allocate, or inline to
    /// growable when it is leaving that path.
    ///
    /// A checked projection through the borrowed view, not a re-decode: the
    /// bytes are copied once and every destination capacity is enforced, so
    /// a value that cannot fit the target profile is rejected here rather
    /// than truncated.
    pub fn transcode_in<D: for<'x> CodecZenohUndeclSubscriberFrom<'x>>(&self) -> Result<CodecZenohUndeclSubscriberOwned<D>, CodecError> {
        self.as_borrowed().try_into_owned_in::<D>()
    }
}
