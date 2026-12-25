#![doc = "SCE-MAP: codec_subbyte:3 :: _forge_body"]
// SCE-MAP: codec_subbyte:3 :: _forge_body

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
#[allow(dead_code)]
#[repr(C)]
#[derive(Default, Debug, Clone, PartialEq)]
pub struct CodecSubbyte {
    pub priority: u8,
    pub channel: u8,
    pub direction: u8,
}

// `CodecSubbyte` is not a table of its value's layout (docs/adr/0180, D1):
// the field `priority` is 3 bits within a byte, which no table states, so every build reads and writes it by its printed body.

#[allow(dead_code)]
impl CodecSubbyte {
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
    pub fn read(cursor: &mut SceReader<'_>) -> Self {
        let raw = cursor.take_array::<1>();
        let priority = (raw[0] >> 5) & 0x07;
        let channel = (raw[0] >> 2) & 0x07;
        let direction = raw[0] & 0x03;
        Self {
            priority,
            channel,
            direction,
        }
    }

    /// [`Self::read`] into a destination the caller owns, so a codec that
    /// embeds or dispatches to this one reads it where it will live.
    pub fn read_into(cursor: &mut SceReader<'_>, _out: &mut Self) {
        *_out = Self::read(cursor);
    }

    /// The largest frame of this codec: no value encodes to more bytes.
    /// What `encode_to_vec` reserves, and the size of a caller-owned
    /// `SliceSink` that holds every frame.
    pub const MAX_ENCODED_BYTES: usize = 1;

    /// Encode `self` into the caller-owned sink. Returns the value's refusal
    /// when the encoding cannot carry it (a length past its type, a list past
    /// its bound, a gate that disagrees with a presence; the document declares
    /// `sce:encode-may-fail`), or the sink's own error:
    /// `CodecError::BufferOverflow` from a bounded sink when the destination
    /// has insufficient remaining capacity.
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), CodecError> where CodecError: From<K::Error> {
        CodecSubbyteWire::encode_form(self, w)
    }

    sce_forge_runtime::with_alloc! {
        /// Heap-backed convenience facade. Pre-reserves
        /// `MAX_ENCODED_BYTES` so the worst-case write path performs at
        /// most one allocation, then delegates to `encode` over a
        /// `VecSink`. Returns the freshly-encoded byte vector, or the error
        /// `encode` refuses a value with: one the encoding cannot carry (a
        /// length past its type, a list past its bound) or one a gate
        /// disagrees with. Callers targeting zero-alloc hot paths should call
        /// `encode` directly against a caller-owned sink.
        ///
        /// Present exactly where `sce-forge-runtime` is built with its `alloc`
        /// feature, as `VecSink` is: the runtime's `with_alloc!` reads that
        /// choice, so the crate that includes this unit declares nothing for it
        /// (docs/adr/0053, amendment of 2026-12-07). `no_std` builds without
        /// `alloc` see only the sink-based primary `encode`.
        pub fn encode_to_vec(&self) -> Result<Vec<u8>, CodecError> {
            let mut _sce_v: Vec<u8> = Vec::with_capacity(Self::MAX_ENCODED_BYTES);
            let mut _sce_sink = VecSink::new(&mut _sce_v);
            self.encode(&mut _sce_sink)?;
            Ok(_sce_v)
        }
    }
}

// ── Source (docs/adr/0232) ───────────────────────────────────────────
/// What a value of `CodecSubbyte` says: its presented fields.
/// The codec's writer reads each accessor once where the value lies and
/// builds no parts (docs/adr/0232). A consumer's type implements it, as
/// the codec's own value, view and parts do. A length, a count or the
/// flag a gated field is announced by is not among them; the encode
/// computes those from what is.
pub trait CodecSubbyteSource {
    /// The `priority` field.
    fn priority(&self) -> u8;
    /// The `channel` field.
    fn channel(&self) -> u8;
    /// The `direction` field.
    fn direction(&self) -> u8;

    /// Write the value into `w` by the codec's printed body, which reads
    /// each accessor where the value lies. A parent writes a value it
    /// holds through this, whatever type holds it.
    #[doc(hidden)]
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), CodecError> where CodecError: From<K::Error> {
        CodecSubbyteWire::write_printed(self, w)
    }
}

#[doc(hidden)]
pub use self::CodecSubbyteSource as CodecSubbyteForm;

impl<T: CodecSubbyteForm + ?Sized> CodecSubbyteForm for &T {
    fn priority(&self) -> u8 {
        (**self).priority()
    }
    fn channel(&self) -> u8 {
        (**self).channel()
    }
    fn direction(&self) -> u8 {
        (**self).direction()
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), CodecError> where CodecError: From<K::Error> {
        (**self).write_form(w)
    }
}

/// A value of `CodecSubbyte` held in the types a caller already has, which the
/// encode alone reads (docs/adr/0180, D5): each list a slice of its
/// entries' parts within its bound, each body its own parts in place and
/// each byte string a run of slices. It is one form of the value, written
/// by the codec's source trait as a consumer's own value is
/// (docs/adr/0232).
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecSubbyteParts {
    /// The `priority` field.
    pub priority: u8,
    /// The `channel` field.
    pub channel: u8,
    /// The `direction` field.
    pub direction: u8,
}

impl CodecSubbyteForm for CodecSubbyteParts {
    fn priority(&self) -> u8 {
        self.priority
    }
    fn channel(&self) -> u8 {
        self.channel
    }
    fn direction(&self) -> u8 {
        self.direction
    }
}

#[allow(dead_code)]
impl CodecSubbyteParts {
    /// Encode the parts into the caller-owned sink: the bytes the codec's
    /// `encode` writes for the value they hold, by the form the build gives
    /// the codec.
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), CodecError> where CodecError: From<K::Error> {
        CodecSubbyteWire::encode_form(self, w)
    }
}

impl CodecSubbyteForm for CodecSubbyte {
    fn priority(&self) -> u8 {
        self.priority
    }
    fn channel(&self) -> u8 {
        self.channel
    }
    fn direction(&self) -> u8 {
        self.direction
    }
}

/// The codec `CodecSubbyte` itself: what writes a form of its value (its value,
/// its view or its parts, [`CodecSubbyteParts`]), holding no value and naming no
/// storage profile. A parent and every form write through it, so a
/// profile that cannot hold some field is never asked for here
/// (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecSubbyteWire;

#[allow(dead_code)]
impl CodecSubbyteWire {
    /// Encode the value `src` holds into the caller-owned sink: the bytes
    /// `CodecSubbyte::encode` writes for it. A length, a count or a gate flag is
    /// computed from what
    /// `src` holds, and a value the encoding cannot carry is refused
    /// before the first byte is written.
    pub fn encode_form<S: CodecSubbyteForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), CodecError> where CodecError: From<K::Error> {
        Self::write_printed(src, w)
    }

    /// [`Self::encode_form`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_printed<S: CodecSubbyteForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), CodecError> where CodecError: From<K::Error> {
        if src.priority() > 7 {
            return Err(CodecError::ValueOutOfRange);
        }
        if src.channel() > 7 {
            return Err(CodecError::ValueOutOfRange);
        }
        if src.direction() > 3 {
            return Err(CodecError::ValueOutOfRange);
        }
        w.write_u8(((src.priority() & 0x07) << 5) | ((src.channel() & 0x07) << 2) | (src.direction() & 0x03))?;
        Ok(())
    }

    /// The bytes [`Self::encode_form`] writes for `src`, found without
    /// writing them: the sum of the widths of its fields, each codec it
    /// holds by its own `size_of` (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    pub fn size_of<S: CodecSubbyteForm + ?Sized>(src: &S) -> Result<usize, CodecError> {
        let mut _n: usize = 0;
        if src.priority() > 7 {
            return Err(CodecError::ValueOutOfRange);
        }
        if src.channel() > 7 {
            return Err(CodecError::ValueOutOfRange);
        }
        if src.direction() > 3 {
            return Err(CodecError::ValueOutOfRange);
        }
        _n += 1;
        Ok(_n)
    }
}

impl<S: CodecSubbyteForm + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S> for CodecSubbyteWire {
    type Error<E> = CodecError;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), CodecError> where CodecError: From<K::Error> {
        <S as CodecSubbyteForm>::write_form(src, w)
    }

    #[inline]
    fn size(src: &S) -> Result<usize, Self::Error<::core::convert::Infallible>> {
        Self::size_of(src)
    }
}

#[allow(dead_code)]
impl CodecSubbyteWire {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written, or the refusal that encode would give. The result
    /// writes the frame into a window of exactly that size and cannot fail.
    pub fn measure<S: CodecSubbyteForm + ?Sized>(src: &S) -> Result<::sce_forge_runtime::codec::Measured<'_, Self, S>, CodecError> {
        ::sce_forge_runtime::codec::measure(src)
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: CodecSubbyteForm + ?Sized>(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        <S as CodecSubbyteForm>::write_form(src, &mut sink)?;
        Ok(sink.position())
    }
}
