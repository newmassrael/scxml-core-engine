#![doc = "SCE-MAP: codec_ext_timestamp:24 :: _forge_body"]
// SCE-MAP: codec_ext_timestamp:24 :: _forge_body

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

// pub API: codecs are intended for cross-crate consumption (SCE_FORGE.md
// §6 codec). The kind-agnostic conformance harness only references a
// subset of fixtures, so unused-but-pub fields/methods would otherwise
// trigger dead_code on every codec build.
/// The field `zid` of `CodecExtTimestamp`, which a storage profile
/// answers for by this type.
#[allow(dead_code)]
pub struct CodecExtTimestampZidField;

impl ::sce_forge_runtime::codec::HoldsBytes<CodecExtTimestampZidField> for ::sce_forge_runtime::codec::Inline {
    type Bytes = ::sce_forge_runtime::codec::SceBytes<16, ::sce_forge_runtime::portable::Inline>;
}


/// What `CodecExtTimestampIn` and the codecs it holds ask of a storage profile.
#[allow(dead_code)]
pub trait CodecExtTimestampStorage: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsBytes<CodecExtTimestampZidField> {}

impl<S: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsBytes<CodecExtTimestampZidField>> CodecExtTimestampStorage for S {}

/// What `CodecExtTimestampIn<Lent<'a, D>>` asks of the profile `D`: how it holds
/// the lists of `CodecExtTimestamp` and of the codecs it holds, since the lent
/// form borrows every byte string and text from the frame (docs/adr/0077 §7).
#[allow(dead_code)]
pub trait CodecExtTimestampLentStorage: ::core::fmt::Debug + Clone + PartialEq {}

impl<D: ::core::fmt::Debug + Clone + PartialEq> CodecExtTimestampLentStorage for D {}

/// What a decode of a frame of the lifetime `'f` asks of a storage profile
/// beside CodecExtTimestampStorage: how it stores each field of that frame.
/// Where the build reads the value by its table, the profile also states
/// itself (CodecExtTimestampStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecExtTimestampFrom<'f>: CodecExtTimestampStorage + ::sce_forge_runtime::codec::StoresBytes<'f, CodecExtTimestampZidField> {
    /// Read a `CodecExtTimestampIn` through `cursor` in the form the build
    /// gives it: by its table, or by its printed body.
    #[doc(hidden)]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecExtTimestampIn<Self>
    where
        Self: Sized;

    /// [`Self::read_by_form`] into `out`, which the read writes over.
    #[doc(hidden)]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecExtTimestampIn<Self>)
    where
        Self: Sized;
}

impl<'f, S: CodecExtTimestampStorage + ::sce_forge_runtime::codec::StoresBytes<'f, CodecExtTimestampZidField>> CodecExtTimestampFrom<'f> for S {
    #[inline]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecExtTimestampIn<S> {
        CodecExtTimestampIn::<S>::read(cursor)
    }

    #[inline]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecExtTimestampIn<S>) {
        CodecExtTimestampIn::<S>::read_into(cursor, out);
    }
}

/// What a table of `CodecExtTimestampIn`, or of a codec it holds, asks of a
/// storage profile beside CodecExtTimestampStorage: that the profile and the
/// container of each field state their layouts (docs/adr/0180, D2). The impls
/// that read and write a value by its table ask it, and no public signature
/// does; the profile holds every codec its build keeps printed without it.
#[allow(dead_code)]
pub trait CodecExtTimestampStated: CodecExtTimestampStorage + ::sce_forge_runtime::table::StatedProfile + ::sce_forge_runtime::table::StatesBytes<CodecExtTimestampZidField> {}

impl<S: CodecExtTimestampStorage + ::sce_forge_runtime::table::StatedProfile + ::sce_forge_runtime::table::StatesBytes<CodecExtTimestampZidField>> CodecExtTimestampStated for S {}

/// What an encode of `CodecExtTimestampIn` asks of a storage profile beside
/// CodecExtTimestampStorage: that each codec it holds is written at the profile
/// too, and where the build writes the value by its table, that the profile
/// states itself (CodecExtTimestampStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecExtTimestampWrite: CodecExtTimestampStorage {
    /// Write `value` into `w` in the form the build gives it: by its table,
    /// or by its printed body, with the flags a parent sets where the codec
    /// has any (docs/adr/0180, D5).
    #[doc(hidden)]
    fn write_by_form<K: SceSink>(value: &CodecExtTimestampIn<Self>, w: &mut K) -> Result<(), K::Error>
    where
        Self: Sized;
}

impl<S: CodecExtTimestampStorage> CodecExtTimestampWrite for S {
    #[inline]
    fn write_by_form<K: SceSink>(value: &CodecExtTimestampIn<S>, w: &mut K) -> Result<(), K::Error> {
        CodecExtTimestampWire::write_printed(value, w)
    }
}
// `CodecExtTimestampIn<S>` is the one value this codec has, at the storage
// profile `S` (docs/adr/0077 §7). `CodecExtTimestamp<'a>` is it on `Lent`, which
// borrows bytes and text from the frame, and `CodecExtTimestampOwned<S>` names it
// at a profile that holds them.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
pub struct CodecExtTimestampIn<S: CodecExtTimestampStorage> {
    pub time: u64,
    pub zid_size: u8,
    pub zid: ::sce_forge_runtime::codec::Bounded<<S as ::sce_forge_runtime::codec::HoldsBytes<CodecExtTimestampZidField>>::Bytes, 16>,
}

/// The eager form: bytes and text borrowed from the frame, lists held inline.
#[allow(dead_code)]
pub type CodecExtTimestamp<'a> = CodecExtTimestampIn<::sce_forge_runtime::codec::Lent<'a>>;

/// The value at a profile that holds its bytes and text.
#[allow(dead_code)]
pub type CodecExtTimestampOwned<S = ::sce_forge_runtime::codec::DefaultStorage> = CodecExtTimestampIn<S>;

impl<S: CodecExtTimestampStorage> Default for CodecExtTimestampIn<S> {
    fn default() -> Self {
        Self {
            time: Default::default(),
            zid_size: Default::default(),
            zid: Default::default(),
        }
    }
}

#[allow(dead_code)]
impl<S: CodecExtTimestampStorage> CodecExtTimestampIn<S> {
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
    pub fn decode<'f>(cursor: &mut SceCursor<'f>) -> Result<Self, CodecError> where S: CodecExtTimestampFrom<'f> {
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
    pub fn decode_into<'f>(cursor: &mut SceCursor<'f>, _out: &mut Self) -> Result<(), CodecError> where S: CodecExtTimestampFrom<'f> {
        cursor.read_frame(|cursor| Self::read_into(cursor, _out))
    }

    /// Read the frame through `cursor`, the frame's reader, into `_out`: every
    /// read total, each refusal recorded in the reader and the first of them
    /// the frame's verdict, which the reader says once the frame is read
    /// (docs/adr/0128). A codec that embeds or dispatches to this one reads it
    /// through its own reader, so one frame has one verdict, and through this
    /// one function, out of line where the set reads it from two sites or more
    /// so that no site holds a copy (docs/adr/0136, docs/adr/0137).
    pub fn read_into<'f>(cursor: &mut SceReader<'f>, _out: &mut Self) where S: CodecExtTimestampFrom<'f> {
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
        let time = cursor.read_vle_u64();
        let zid_size = {
            let raw = cursor.take_array::<1>();
            raw[0]
        };
        let zid = {
            let _len = zid_size;
            if _len > 16 {
                cursor.fail(CodecError::LengthOutOfRange);
            }
            let _n = _len as usize;
            cursor.take_slice(_n)
        };
        let zid = cursor.settle(::sce_forge_runtime::codec::Bounded::new(::sce_forge_runtime::codec::FrameBytes::new(zid)).ok_or(CodecError::LengthOutOfRange));
        let zid = cursor.hold(zid.store::<S, CodecExtTimestampZidField>());
        _out.time = time;
        _out.zid_size = zid_size;
        _out.zid = zid;

    }

    /// [`Self::read_into`] of a value of its own: a list's entry, which the
    /// list then holds.
    pub fn read<'f>(cursor: &mut SceReader<'f>) -> Self where S: CodecExtTimestampFrom<'f> {
        let mut _out = Self::default();
        Self::read_into(cursor, &mut _out);
        _out
    }

    /// The largest frame of this codec: no value encodes to more bytes.
    /// What `encode_to_vec` reserves, and the size of a caller-owned
    /// `SliceSink` that holds every frame.
    pub const MAX_ENCODED_BYTES: usize = 26;

    /// Encode `self` into the caller-owned sink. Every value has a frame
    /// (docs/adr/0065), so the only error is the sink's own:
    /// `CodecError::BufferOverflow` from a bounded sink when the destination
    /// has insufficient remaining capacity, and none from a sink that cannot
    /// refuse (`VecSink`, `CountSink`).
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> where S: CodecExtTimestampWrite {
        CodecExtTimestampWire::encode_form(self, w)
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
        pub fn encode_to_vec(&self) -> Vec<u8> where S: CodecExtTimestampWrite {
            let mut _sce_v: Vec<u8> = Vec::with_capacity(Self::MAX_ENCODED_BYTES);
            let Ok(()) = self.encode(&mut VecSink::new(&mut _sce_v));
            _sce_v
        }
    }
}

// ── Form (docs/adr/0180, D5) ─────────────────────────────────────────
/// The forms of `CodecExtTimestamp` its printed body writes, each read through these
/// accessors and written by the form the build gives the codec. A length,
/// a count or the flag a gated field is announced by is not among them;
/// the encode computes those from what is.
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecExtTimestampSource`], by filling the
/// parts ([`CodecExtTimestampParts::of`]).
#[doc(hidden)]
pub trait CodecExtTimestampForm: ::sce_forge_runtime::__private::Form {
    /// The `time` field.
    fn time(&self) -> u64;
    /// The `zid` field.
    fn zid(&self) -> ::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::ByteRun, 16>;

    /// Write the value into `w` by the form the build gives the codec: its
    /// printed body, or its table. A parent writes a value it holds
    /// through this, whatever form the value is in.
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error>;

    /// The value read into the parts ([`CodecExtTimestampParts`]), handed to `then`: the
    /// one form the printed body of a codec that lowers its values writes
    /// (docs/adr/0058).
    fn lowered<R>(&self, then: impl FnOnce(&CodecExtTimestampParts<'_>) -> R) -> R;
}

impl<T: CodecExtTimestampForm + ?Sized> CodecExtTimestampForm for &T {
    fn time(&self) -> u64 {
        (**self).time()
    }
    fn zid(&self) -> ::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::ByteRun, 16> {
        (**self).zid()
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        (**self).write_form(w)
    }
    fn lowered<R>(&self, then: impl FnOnce(&CodecExtTimestampParts<'_>) -> R) -> R {
        (**self).lowered(then)
    }
}

// ── Source (ADR 0058) ────────────────────────────────────────────────
/// What a value of `CodecExtTimestamp` says: its presented fields, each in the type
/// its parts hold it in.
/// A consumer's type implements it, and its value reaches the encode through
/// the parts it fills ([`CodecExtTimestampParts::of`]), the one way in. A length, a count or
/// the flag a gated field is announced by is not among them; the encode
/// computes those from what is.
pub trait CodecExtTimestampSource {
    /// The `time` field.
    fn time(&self) -> u64;
    /// The `zid` field.
    fn zid(&self) -> ::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameRun<'_>, 16>;
}

/// A value of `CodecExtTimestamp` held in the types a caller already has, which the
/// encode alone reads (docs/adr/0180, D5): each list a slice of its
/// entries' parts within its bound, each body its own parts in place and
/// each byte string a run of slices. A consumer's value is read into it
/// by [`Self::of`], the one way it reaches the encode.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecExtTimestampParts<'a> {
    /// The `time` field.
    pub time: u64,
    /// The `zid` field.
    pub zid: ::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameRun<'a>, 16>,
}

impl<'a> ::sce_forge_runtime::__private::Form for CodecExtTimestampParts<'a> {}

impl<'a> CodecExtTimestampForm for CodecExtTimestampParts<'a> {
    fn time(&self) -> u64 {
        self.time
    }
    fn zid(&self) -> ::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::ByteRun, 16> {
        self.zid
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecExtTimestampWire::write_printed(self, w)
    }
    fn lowered<R>(&self, then: impl FnOnce(&CodecExtTimestampParts<'_>) -> R) -> R {
        then(self)
    }
}

#[allow(dead_code)]
impl<'a> CodecExtTimestampParts<'a> {
    /// The parts of what `src` says, each accessor of [`CodecExtTimestampSource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecExtTimestampSource + ?Sized>(src: &'a S) -> Self {
        Self {
            time: src.time(),
            zid: src.zid(),
        }
    }

    /// Encode the parts into the caller-owned sink: the bytes the codec's
    /// `encode` writes for the value they hold, by the form the build gives
    /// the codec.
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecExtTimestampWire::encode_form(self, w)
    }
}

#[allow(dead_code)]
impl<'a> CodecExtTimestampParts<'a> {
    /// The least value of `CodecExtTimestamp`'s parts: every number zero, every
    /// element a gate decides absent, every list, byte string and text
    /// empty, each body its own least value and the arm of the variant
    /// whose body has one (docs/adr/0180, amendment of 2026-12-13). A
    /// constant, which a writer fills a place no read reads with, as a
    /// slot of a list it stages: the build decided each fact a
    /// constructor of it would check.
    pub const VACANT: Self = Self {
        time: 0,
        zid: <::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameRun<'a>, 16>>::empty(),
    };
}

impl<S: CodecExtTimestampWrite> ::sce_forge_runtime::__private::Form for CodecExtTimestampOwned<S> {}

impl<S: CodecExtTimestampWrite> CodecExtTimestampForm for CodecExtTimestampOwned<S> {
    fn time(&self) -> u64 {
        self.time
    }
    fn zid(&self) -> ::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::ByteRun, 16> {
        self.zid.as_bytes()
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecExtTimestampWire::write_printed(self, w)
    }
    fn lowered<R>(&self, then: impl FnOnce(&CodecExtTimestampParts<'_>) -> R) -> R {
        let _r_zid = self.zid.as_bytes();
        then(&CodecExtTimestampParts { time: self.time, zid: ::sce_forge_runtime::codec::Bounded::lent(&_r_zid), })
    }
}

/// The codec `CodecExtTimestamp` itself: what writes a form of its value (its value,
/// its view or its parts, [`CodecExtTimestampParts`]), holding no value and naming no
/// storage profile. A parent and every form write through it, so a
/// profile that cannot hold some field is never asked for here
/// (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecExtTimestampWire;

#[allow(dead_code)]
impl CodecExtTimestampWire {
    /// Encode the value `src` holds into the caller-owned sink: the bytes
    /// `CodecExtTimestamp::encode` writes for it. A length, a count or a gate flag is
    /// computed from what
    /// `src` holds. Every value `src` can hold has a frame, so the
    /// only error is the sink's (docs/adr/0065).
    pub fn encode_form<S: CodecExtTimestampForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed(src, w)
    }

    /// [`Self::encode_form`] without the guard a parent has already made.
    /// `src` is read once into its parts, whatever form it is in, and the
    /// wire is written from that one form (`write_parts`).
    #[doc(hidden)]
    pub fn write_printed<S: CodecExtTimestampForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        src.lowered(|_p| Self::write_parts(_p, w))
    }

    /// The wire of `src`, the one form every form of this codec is read
    /// into: one writer for each sink, however many forms are written.
    fn write_parts<K: SceSink>(src: &CodecExtTimestampParts<'_>, w: &mut K) -> Result<(), K::Error> {
        let _n_d_zid_size_0: usize = src.zid().len();
        let _d_zid_size: u8 = _n_d_zid_size_0 as u8;
        w.write_vle_u64(src.time())?;
        w.write_u8(_d_zid_size)?;
        src.zid().write_to(w)?;
        Ok(())
    }

    /// The bytes [`Self::encode_form`] writes for `src`, found without
    /// writing them: the sum of the widths of its fields, each codec it
    /// holds by its own `size_of` (docs/adr/0200).
    pub fn size_of<S: CodecExtTimestampForm + ?Sized>(src: &S) -> usize {
        src.lowered(Self::size_parts)
    }

    /// The bytes the parts writer writes for the parts `src`.
    #[allow(unused_variables, unused_assignments)]
    fn size_parts(src: &CodecExtTimestampParts<'_>) -> usize {
        let mut _n: usize = 0;
        let _n_d_zid_size_0: usize = src.zid().len();
        let _d_zid_size: u8 = _n_d_zid_size_0 as u8;
        _n += ::sce_forge_runtime::codec::vle_width(src.time(), 64);
        _n += 1;
        _n += src.zid().len();
        _n
    }
}

impl<S: CodecExtTimestampForm + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S> for CodecExtTimestampWire {
    type Error<E> = E;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> where CodecError: From<K::Error> {
        <S as CodecExtTimestampForm>::write_form(src, w)
    }

    #[inline]
    fn size(src: &S) -> Result<usize, Self::Error<::core::convert::Infallible>> {
        Ok(Self::size_of(src))
    }
}

#[allow(dead_code)]
impl CodecExtTimestampWire {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: CodecExtTimestampForm + ?Sized>(src: &S) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: CodecExtTimestampForm + ?Sized>(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        <S as CodecExtTimestampForm>::write_form(src, &mut sink)?;
        Ok(sink.position())
    }
}


// ── Owned projection (storage-parameterised native form) ─────────────
// `CodecExtTimestamp<'a>` above is a zero-copy view borrowing the decode
// buffer. Consumers that persist a decoded value beyond the buffer's
// lifetime — including the self-contained bounded-collection that stores
// elements by value — call `.try_into_owned()` for this lifetime-free
// `CodecExtTimestampOwned`. The rkyv-style Archived(borrowed) ↔ native
// (owned) split, both generated from the one SCXML source (SSOT).
//
// The owned form is parameterised by a storage profile rather than fixed at
// build-configuration time: `CodecExtTimestampOwned<Heap>` holds growable
// containers with the declared capacities advisory, `CodecExtTimestampOwned<Inline>`
// holds every field inline at its declared capacity and never allocates, and
// both exist in the same binary. `CodecExtTimestampOwned` alone is the build's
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
// `let v: CodecExtTimestampOwned = CodecExtTimestampOwned { .. };`
// — because the fields reach the profile through its associated container
// types, which cannot be run backwards to recover the profile from a value.
// Naming it once is also what lets each field's container infer, so no call
// site repeats a capacity. A capacity is not in this file at all except as
// what `Inline` holds: a deployment answers for the same tags from its own.

// The lent value at any profile `D` that holds its lists: what a decode of a
// frame gives where bytes and text borrow it, `CodecExtTimestamp<'a>` being it
// at `Inline` (docs/adr/0077 §7).
#[allow(dead_code)]
impl<'a, D> CodecExtTimestampIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecExtTimestampLentStorage {
    /// Deep-copy this borrowed zero-copy view into an owned, lifetime-free
    /// [`CodecExtTimestampOwned`] held in the given storage profile. Call at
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
    pub fn try_into_owned_in<S: CodecExtTimestampFrom<'a>>(self) -> Result<CodecExtTimestampOwned<S>, CodecError> {
        Ok(CodecExtTimestampOwned {
            time: self.time,
            zid_size: self.zid_size,
            zid: self.zid.store::<S, CodecExtTimestampZidField>()?,
        })
    }

    /// The same projection at the build's default storage profile — growable
    /// where an allocator exists, inline on the heap-free tier.
    pub fn try_into_owned(self) -> Result<CodecExtTimestampOwned, CodecError> {
        self.try_into_owned_in()
    }
}

#[allow(dead_code)]
impl<S: CodecExtTimestampStorage> CodecExtTimestampOwned<S> {
    /// Re-borrow this owned value back into the zero-copy borrowed view —
    /// the inverse of `try_into_owned_in`. `encode` lives only on the
    /// borrowed view (the owned form is read-only), so an owned consumer
    /// reaches it via `as_borrowed` then `encode` / `encode_to_vec`.
    /// Each field is projected by reference — a cheap re-borrow, not a copy.
    pub fn as_borrowed(&self) -> CodecExtTimestampIn<::sce_forge_runtime::codec::Lent<'_, S>> {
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
    pub fn as_borrowed_into<'o>(&'o self, _out: &mut CodecExtTimestampIn<::sce_forge_runtime::codec::Lent<'o, S>>) {
        _out.time = self.time;
        _out.zid_size = self.zid_size;
        _out.zid = self.zid.as_bytes();
        
    }

    /// Move this value to a different storage profile — growable to inline
    /// when handing it to a path that must not allocate, or inline to
    /// growable when it is leaving that path.
    ///
    /// A checked projection through the borrowed view, not a re-decode: the
    /// bytes are copied once and every destination capacity is enforced, so
    /// a value that cannot fit the target profile is rejected here rather
    /// than truncated.
    pub fn transcode_in<D: for<'x> CodecExtTimestampFrom<'x>>(&self) -> Result<CodecExtTimestampOwned<D>, CodecError> {
        self.as_borrowed().try_into_owned_in::<D>()
    }
}
