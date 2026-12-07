#![doc = "SCE-MAP: codec_chain_flag_entry:15 :: _forge_body"]
// SCE-MAP: codec_chain_flag_entry:15 :: _forge_body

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
pub struct CodecChainFlagEntry {
    pub header: u8,
    pub wide: CodecChainFlagEntryWide,
}

// `CodecChainFlagEntry` is not a table of its value's layout (docs/adr/0180, D1):
// its caller hands it flag inputs, which no table reads, so every build reads and writes it by its printed body.

#[allow(dead_code)]
impl CodecChainFlagEntry {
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
    pub fn decode(cursor: &mut SceCursor<'_>, wide: u8) -> Result<Self, CodecError> {
        let mut _out = Self::default();
        Self::decode_into(cursor, &mut _out, wide)?;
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
    pub fn decode_into(cursor: &mut SceCursor<'_>, _out: &mut Self, wide: u8) -> Result<(), CodecError> {
        cursor.read_frame(|cursor| Self::read_into(cursor, _out, wide))
    }

    /// Read the frame through `cursor`, the frame's reader, into `_out`: every
    /// read total, each refusal recorded in the reader and the first of them
    /// the frame's verdict, which the reader says once the frame is read
    /// (docs/adr/0128). A codec that embeds or dispatches to this one reads it
    /// through its own reader, so one frame has one verdict, and through this
    /// one function, out of line where the set reads it from two sites or more
    /// so that no site holds a copy (docs/adr/0136, docs/adr/0137).
    #[inline(never)]
    pub fn read_into(cursor: &mut SceReader<'_>, _out: &mut Self, wide: u8) {
        // Declared-but-unconsumed flag inputs: defensive suppress per declared
        // `<sce:flag-input>` so codecs that haven't (yet) consumed an
        // input via `present-if` compile cleanly. The validator enforces
        // declaration; consumption is a per-codec design choice.
        let _ = wide;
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
        let header = {
            let raw = cursor.take_array::<1>();
            raw[0]
        };
        let short_value = if (wide & 0x01u8) == 0 {
            let raw = cursor.take_array::<1>();
            Some(raw[0])
        } else {
            None
        };
        let long_value = if (wide & 0x01u8) != 0 {
            let raw = cursor.take_array::<2>();
            Some(((raw[0] as u16) << 8) | raw[1] as u16)
        } else {
            None
        };
        _out.header = header;
        if cursor.clean() {
            _out.wide = if (wide & 0x01u8) != 0 { CodecChainFlagEntryWide::Wide { long_value: long_value.unwrap_or_default() } } else { CodecChainFlagEntryWide::NotWide { short_value: short_value.unwrap_or_default() } };
        }

    }

    /// [`Self::read_into`] of a value of its own: a list's entry, which the
    /// list then holds.
    pub fn read(cursor: &mut SceReader<'_>, wide: u8) -> Self {
        let mut _out = Self::default();
        Self::read_into(cursor, &mut _out, wide);
        _out
    }

    // RFC §synth-5-B flags primitive: per-bit-range accessors over
    // the carrier field. Single-bit (width=1) reads as bool; multi-bit
    // (width>=2) reads as the smallest unsigned integer that fits the
    // range. Setters mask + shift on the way in so out-of-range
    // callers can't corrupt sibling bits. Wire layout is unchanged —
    // the carrier still occupies its declared bytes.
    pub fn kind(&self) -> u8 {
        self.header & 0x0F
    }

    pub fn set_kind(&mut self, v: u8) {
        self.header = (self.header & !0x0F) | (v & 0x0F);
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

    /// Worst-case encoded byte count for this codec — the upper bound
    /// against which `VecSink::new` reserves capacity in the
    /// `encode_to_vec` facade, and the natural reserve hint for
    /// caller-owned `SliceSink` allocations.
    pub const MAX_ENCODED_BYTES: usize = 4;

    /// Encode `self` into the caller-owned sink. Every value has a frame
    /// (docs/adr/0065), so the only error is the sink's own:
    /// `CodecError::BufferOverflow` from a bounded sink when the destination
    /// has insufficient remaining capacity, and none from a sink that cannot
    /// refuse (`VecSink`, `CountSink`).
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecChainFlagEntryWire::encode_form(self, w)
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

/// The fields `wide` decide (docs/adr/0065 §6 R4b, R4c): a value holds the
/// ones of one arm, and `CodecChainFlagEntry` derives the gates from which.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CodecChainFlagEntryWide {
    /// While `wide` holds.
    Wide {
        /// The `long_value` field.
        long_value: u16,
    },
    /// While `wide` does not hold.
    NotWide {
        /// The `short_value` field.
        short_value: u8,
    },
}

impl Default for CodecChainFlagEntryWide {
    /// The arm held while `wide` does not hold, each field at its type's default.
    fn default() -> Self {
        Self::NotWide { short_value: Default::default(), }
    }
}

/// Flags of `CodecChainFlagEntry` a parent sets in place of the ones a value presents:
/// the end flag of a chain whose entries are `CodecChainFlagEntry`, which the chain
/// derives from where an entry stands.
#[doc(hidden)]
#[derive(Debug, Default, Clone, Copy)]
pub struct CodecChainFlagEntryOverrides {
    /// The `Z` flag of `header`, when a parent sets it.
    pub header_z: Option<bool>,
}

#[allow(dead_code)]
impl CodecChainFlagEntryOverrides {
    /// Sets `Z` of `header` and nothing else.
    #[allow(clippy::needless_update)]
    pub fn header_z(value: bool) -> Self {
        Self { header_z: Some(value), ..Self::default() }
    }
}

// ── Form (docs/adr/0180, D5) ─────────────────────────────────────────
/// The forms of `CodecChainFlagEntry` its printed body writes, each read through these
/// accessors and written by the form the build gives the codec. A length,
/// a count or the flag a gated field is announced by is not among them;
/// the encode computes those from what is.
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecChainFlagEntrySource`], by filling the
/// parts ([`CodecChainFlagEntryParts::of`]).
#[doc(hidden)]
pub trait CodecChainFlagEntryForm: ::sce_forge_runtime::__private::Form {
    /// The `header` field.
    fn header(&self) -> u8;
    /// The fields `wide` decides, held together (docs/adr/0065 §6 R4).
    fn wide(&self) -> CodecChainFlagEntryWide;

    /// [`Self::write_form`] with the flags a parent sets in place of the
    /// ones the value holds.
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecChainFlagEntryOverrides) -> Result<(), K::Error>;

    /// Write the value into `w` by the form the build gives the codec: its
    /// printed body, or its table. A parent writes a value it holds
    /// through this, whatever form the value is in.
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        self.write_form_in(w, &CodecChainFlagEntryOverrides::default())
    }
}

impl<T: CodecChainFlagEntryForm + ?Sized> CodecChainFlagEntryForm for &T {
    fn header(&self) -> u8 {
        (**self).header()
    }
    fn wide(&self) -> CodecChainFlagEntryWide {
        (**self).wide()
    }
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecChainFlagEntryOverrides) -> Result<(), K::Error> {
        (**self).write_form_in(w, over)
    }
}

// ── Source (ADR 0058) ────────────────────────────────────────────────
/// What a value of `CodecChainFlagEntry` says: its presented fields, each in the type
/// its parts hold it in.
/// A consumer's type implements it, and its value reaches the encode through
/// the parts it fills ([`CodecChainFlagEntryParts::of`]), the one way in. A length, a count or
/// the flag a gated field is announced by is not among them; the encode
/// computes those from what is.
pub trait CodecChainFlagEntrySource {
    /// The `header` field.
    fn header(&self) -> u8;
    /// The fields `wide` decides, held together (docs/adr/0065 §6 R4).
    fn wide(&self) -> CodecChainFlagEntryWide;
}

/// A value of `CodecChainFlagEntry` held in the types a caller already has, which the
/// encode alone reads (docs/adr/0180, D5): each list a slice of its
/// entries' parts within its bound, each body its own parts in place and
/// each byte string a run of slices. A consumer's value is read into it
/// by [`Self::of`], the one way it reaches the encode.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecChainFlagEntryParts {
    /// The `header` field.
    pub header: u8,
    /// The fields `wide` decides, held together (docs/adr/0065 §6 R4).
    pub wide: CodecChainFlagEntryWide,
}

impl ::sce_forge_runtime::__private::Form for CodecChainFlagEntryParts {}

impl CodecChainFlagEntryForm for CodecChainFlagEntryParts {
    fn wide(&self) -> CodecChainFlagEntryWide {
        self.wide
    }
    fn header(&self) -> u8 {
        self.header
    }
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecChainFlagEntryOverrides) -> Result<(), K::Error> {
        CodecChainFlagEntryWire::write_printed_in(self, w, over)
    }
}

#[allow(dead_code)]
impl CodecChainFlagEntryParts {
    /// The parts of what `src` says, each accessor of [`CodecChainFlagEntrySource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecChainFlagEntrySource + ?Sized>(src: &S) -> Self {
        Self {
            header: src.header(),
            wide: src.wide(),
        }
    }

    /// Encode the parts into the caller-owned sink: the bytes the codec's
    /// `encode` writes for the value they hold, by the form the build gives
    /// the codec.
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecChainFlagEntryWire::encode_form(self, w)
    }
}

impl ::sce_forge_runtime::__private::Form for CodecChainFlagEntry {}

impl CodecChainFlagEntryForm for CodecChainFlagEntry {
    fn wide(&self) -> CodecChainFlagEntryWide {
        self.wide
    }
    fn header(&self) -> u8 {
        self.header
    }
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecChainFlagEntryOverrides) -> Result<(), K::Error> {
        CodecChainFlagEntryWire::write_printed_in(self, w, over)
    }
}

/// The codec `CodecChainFlagEntry` itself: what writes a form of its value (its value,
/// its view or its parts, [`CodecChainFlagEntryParts`]), holding no value and naming no
/// storage profile. A parent and every form write through it, so a
/// profile that cannot hold some field is never asked for here
/// (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecChainFlagEntryWire;

#[allow(dead_code)]
impl CodecChainFlagEntryWire {
    /// Encode the value `src` holds into the caller-owned sink: the bytes
    /// `CodecChainFlagEntry::encode` writes for it. A length, a count or a gate flag is
    /// computed from what
    /// `src` holds. Every value `src` can hold has a frame, so the
    /// only error is the sink's (docs/adr/0065).
    pub fn encode_form<S: CodecChainFlagEntryForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed(src, w)
    }

    /// The flag-input `wide` that `src` says: set exactly when the value holds the side of `wide` present while it holds.
    /// A parent hands the decode this bit and derives it from here for the
    /// encode.
    pub fn input_wide<S: CodecChainFlagEntryForm + ?Sized>(src: &S) -> bool {
        matches!(CodecChainFlagEntryForm::wide(src), CodecChainFlagEntryWide::Wide { .. })
    }

    /// [`Self::encode_form`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_printed<S: CodecChainFlagEntryForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed_in(src, w, &CodecChainFlagEntryOverrides::default())
    }

    /// [`Self::write_printed`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_printed_in<S: CodecChainFlagEntryForm + ?Sized, K: SceSink>(src: &S, w: &mut K, over: &CodecChainFlagEntryOverrides) -> Result<(), K::Error> {
        let (_m_long_value, _m_short_value) = match src.wide() {
            CodecChainFlagEntryWide::Wide { long_value } => (Some(long_value), None),
            CodecChainFlagEntryWide::NotWide { short_value } => (None, Some(short_value)),
        };
        let mut _c_header: u8 = src.header();
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        w.write_u8(_c_header)?;
        if let Some(_v) = _m_short_value {
            w.write_u8(_v)?;
        }
        if let Some(_v) = _m_long_value {
            w.write_u8((_v >> 8 & 0xFF) as u8)?;
            w.write_u8((_v & 0xFF) as u8)?;
        }
        Ok(())
    }

    /// The bytes [`Self::encode_form`] writes for `src`, found without
    /// writing them: the sum of the widths of its fields, each codec it
    /// holds by its own `size_of` (docs/adr/0200).
    #[inline]
    pub fn size_of<S: CodecChainFlagEntryForm + ?Sized>(src: &S) -> usize {
        Self::size_of_in(src, &CodecChainFlagEntryOverrides::default())
    }

    /// [`Self::size_of`] with the flags a parent sets in place of the
    /// ones `src` holds, the size of `write_printed_in`.
    #[allow(unused_variables, unused_assignments)]
    pub fn size_of_in<S: CodecChainFlagEntryForm + ?Sized>(src: &S, over: &CodecChainFlagEntryOverrides) -> usize {
        let mut _n: usize = 0;
        let (_m_long_value, _m_short_value) = match src.wide() {
            CodecChainFlagEntryWide::Wide { long_value } => (Some(long_value), None),
            CodecChainFlagEntryWide::NotWide { short_value } => (None, Some(short_value)),
        };
        let mut _c_header: u8 = src.header();
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        _n += 1;
        if let Some(_v) = _m_short_value {
            _n += 1;
        }
        if let Some(_v) = _m_long_value {
            _n += 2;
        }
        _n
    }
}

impl<S: CodecChainFlagEntryForm + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S> for CodecChainFlagEntryWire {
    type Error<E> = E;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> where CodecError: From<K::Error> {
        <S as CodecChainFlagEntryForm>::write_form(src, w)
    }

    #[inline]
    fn size(src: &S) -> Result<usize, Self::Error<::core::convert::Infallible>> {
        Ok(Self::size_of(src))
    }
}

#[allow(dead_code)]
impl CodecChainFlagEntryWire {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: CodecChainFlagEntryForm + ?Sized>(src: &S) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: CodecChainFlagEntryForm + ?Sized>(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        <S as CodecChainFlagEntryForm>::write_form(src, &mut sink)?;
        Ok(sink.position())
    }
}
