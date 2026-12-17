#![doc = "SCE-MAP: codec_origin_envelope:19 :: _forge_body"]
// SCE-MAP: codec_origin_envelope:19 :: _forge_body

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
use super::codec_origin_leaf::CodecOriginLeafOwned;
/// The field `note` of `CodecOriginEnvelope`, which a storage profile
/// answers for by this type.
#[allow(dead_code)]
pub struct CodecOriginEnvelopeNoteField;

impl ::sce_forge_runtime::codec::HoldsStr<CodecOriginEnvelopeNoteField> for ::sce_forge_runtime::codec::Inline {
    type Str = ::sce_forge_runtime::codec::SceString<16, ::sce_forge_runtime::portable::Inline>;
}


/// The field `items` of `CodecOriginEnvelope`, which a storage profile
/// answers for by this type.
#[allow(dead_code)]
pub struct CodecOriginEnvelopeItemsField;

impl ::sce_forge_runtime::codec::HoldsList<CodecOriginEnvelopeItemsField> for ::sce_forge_runtime::codec::Inline {
    type List<T> = ::sce_forge_runtime::codec::BoundedList<T, 3, ::sce_forge_runtime::portable::Inline> where T: Default + ::core::fmt::Debug + Clone + PartialEq;
}


/// What `CodecOriginEnvelopeIn` and the codecs it holds ask of a storage profile.
#[allow(dead_code)]
pub trait CodecOriginEnvelopeStorage: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsStr<CodecOriginEnvelopeNoteField> + ::sce_forge_runtime::codec::HoldsList<CodecOriginEnvelopeItemsField> + super::codec_origin_leaf::CodecOriginLeafStorage {}

impl<S: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsStr<CodecOriginEnvelopeNoteField> + ::sce_forge_runtime::codec::HoldsList<CodecOriginEnvelopeItemsField> + super::codec_origin_leaf::CodecOriginLeafStorage> CodecOriginEnvelopeStorage for S {}

/// What `CodecOriginEnvelopeIn<Lent<'a, D>>` asks of the profile `D`: how it holds
/// the lists of `CodecOriginEnvelope` and of the codecs it holds, since the lent
/// form borrows every byte string and text from the frame (docs/adr/0077 §7).
#[allow(dead_code)]
pub trait CodecOriginEnvelopeLentStorage: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecOriginEnvelopeItemsField> + super::codec_origin_leaf::CodecOriginLeafLentStorage {}

impl<D: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecOriginEnvelopeItemsField> + super::codec_origin_leaf::CodecOriginLeafLentStorage> CodecOriginEnvelopeLentStorage for D {}

/// What a decode of a frame of the lifetime `'f` asks of a storage profile
/// beside CodecOriginEnvelopeStorage: how it stores each field of that frame.
/// Where the build reads the value by its table, the profile also states
/// itself (CodecOriginEnvelopeStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecOriginEnvelopeFrom<'f>: CodecOriginEnvelopeStorage + ::sce_forge_runtime::codec::StoresStr<'f, CodecOriginEnvelopeNoteField> + super::codec_origin_leaf::CodecOriginLeafFrom<'f> {
    /// Read a `CodecOriginEnvelopeIn` through `cursor` in the form the build
    /// gives it: by its table, or by its printed body.
    #[doc(hidden)]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecOriginEnvelopeIn<Self>
    where
        Self: Sized;

    /// [`Self::read_by_form`] into `out`, which the read writes over.
    #[doc(hidden)]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecOriginEnvelopeIn<Self>)
    where
        Self: Sized;
}

impl<'f, S: CodecOriginEnvelopeStorage + ::sce_forge_runtime::codec::StoresStr<'f, CodecOriginEnvelopeNoteField> + super::codec_origin_leaf::CodecOriginLeafFrom<'f>> CodecOriginEnvelopeFrom<'f> for S {
    #[inline]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecOriginEnvelopeIn<S> {
        CodecOriginEnvelopeIn::<S>::read(cursor)
    }

    #[inline]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecOriginEnvelopeIn<S>) {
        CodecOriginEnvelopeIn::<S>::read_into(cursor, out);
    }
}

/// What a table of `CodecOriginEnvelopeIn`, or of a codec it holds, asks of a
/// storage profile beside CodecOriginEnvelopeStorage: that the profile and the
/// container of each field state their layouts (docs/adr/0180, D2). The impls
/// that read and write a value by its table ask it, and no public signature
/// does; the profile holds every codec its build keeps printed without it.
#[allow(dead_code)]
pub trait CodecOriginEnvelopeStated: CodecOriginEnvelopeStorage + ::sce_forge_runtime::table::StatedProfile + ::sce_forge_runtime::table::StatesStr<CodecOriginEnvelopeNoteField> + ::sce_forge_runtime::table::StatesList<CodecOriginEnvelopeItemsField> + super::codec_origin_leaf::CodecOriginLeafStated {}

impl<S: CodecOriginEnvelopeStorage + ::sce_forge_runtime::table::StatedProfile + ::sce_forge_runtime::table::StatesStr<CodecOriginEnvelopeNoteField> + ::sce_forge_runtime::table::StatesList<CodecOriginEnvelopeItemsField> + super::codec_origin_leaf::CodecOriginLeafStated> CodecOriginEnvelopeStated for S {}

/// What an encode of `CodecOriginEnvelopeIn` asks of a storage profile beside
/// CodecOriginEnvelopeStorage: that each codec it holds is written at the profile
/// too, and where the build writes the value by its table, that the profile
/// states itself (CodecOriginEnvelopeStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecOriginEnvelopeWrite: CodecOriginEnvelopeStorage + super::codec_origin_leaf::CodecOriginLeafWrite {
    /// Write `value` into `w` in the form the build gives it: by its table,
    /// or by its printed body, with the flags a parent sets where the codec
    /// has any (docs/adr/0180, D5).
    #[doc(hidden)]
    fn write_by_form<K: SceSink>(value: &CodecOriginEnvelopeIn<Self>, w: &mut K) -> Result<(), K::Error>
    where
        Self: Sized;
}

impl<S: CodecOriginEnvelopeStorage + super::codec_origin_leaf::CodecOriginLeafWrite> CodecOriginEnvelopeWrite for S {
    #[inline]
    fn write_by_form<K: SceSink>(value: &CodecOriginEnvelopeIn<S>, w: &mut K) -> Result<(), K::Error> {
        CodecOriginEnvelopeWire::write_printed(value, w)
    }
}
// `CodecOriginEnvelopeIn<S>` is the one value this codec has, at the storage
// profile `S` (docs/adr/0077 §7). `CodecOriginEnvelope<'a>` is it on `Lent`, which
// borrows bytes and text from the frame, and `CodecOriginEnvelopeOwned<S>` names it
// at a profile that holds them.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
pub struct CodecOriginEnvelopeIn<S: CodecOriginEnvelopeStorage> {
    pub hdr: u8,
    pub note_len: u8,
    pub note: ::sce_forge_runtime::codec::Bounded<<S as ::sce_forge_runtime::codec::HoldsStr<CodecOriginEnvelopeNoteField>>::Str, 16>,
    pub m: u8,
    pub required: CodecOriginLeafOwned<S>,
    pub optional: ::sce_forge_runtime::codec::Maybe<CodecOriginLeafOwned<S>>,
    pub items: ::sce_forge_runtime::codec::Bounded<<S as ::sce_forge_runtime::codec::HoldsList<CodecOriginEnvelopeItemsField>>::List<CodecOriginLeafOwned<S>>, 3>,
}

/// The eager form: bytes and text borrowed from the frame, lists held inline.
#[allow(dead_code)]
pub type CodecOriginEnvelope<'a> = CodecOriginEnvelopeIn<::sce_forge_runtime::codec::Lent<'a>>;

/// The value at a profile that holds its bytes and text.
#[allow(dead_code)]
pub type CodecOriginEnvelopeOwned<S = ::sce_forge_runtime::codec::DefaultStorage> = CodecOriginEnvelopeIn<S>;

impl<S: CodecOriginEnvelopeStorage> Default for CodecOriginEnvelopeIn<S> {
    fn default() -> Self {
        Self {
            hdr: Default::default(),
            note_len: Default::default(),
            note: Default::default(),
            m: Default::default(),
            required: Default::default(),
            optional: Default::default(),
            items: Default::default(),
        }
    }
}

#[allow(dead_code)]
impl<S: CodecOriginEnvelopeStorage> CodecOriginEnvelopeIn<S> {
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
    pub fn decode<'f>(cursor: &mut SceCursor<'f>) -> Result<Self, CodecError> where S: CodecOriginEnvelopeFrom<'f> {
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
    pub fn decode_into<'f>(cursor: &mut SceCursor<'f>, _out: &mut Self) -> Result<(), CodecError> where S: CodecOriginEnvelopeFrom<'f> {
        cursor.read_frame(|cursor| Self::read_into(cursor, _out))
    }

    /// Read the frame through `cursor`, the frame's reader, into `_out`: every
    /// read total, each refusal recorded in the reader and the first of them
    /// the frame's verdict, which the reader says once the frame is read
    /// (docs/adr/0128). A codec that embeds or dispatches to this one reads it
    /// through its own reader, so one frame has one verdict, and through this
    /// one function, out of line where the set reads it from two sites or more
    /// so that no site holds a copy (docs/adr/0136, docs/adr/0137).
    pub fn read_into<'f>(cursor: &mut SceReader<'f>, _out: &mut Self) where S: CodecOriginEnvelopeFrom<'f> {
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
        let hdr = {
            let raw = cursor.take_array::<1>();
            raw[0]
        };
        let note_len = {
            let raw = cursor.take_array::<1>();
            raw[0]
        };
        let note = {
            let _len = note_len;
            if _len > 16 {
                cursor.fail(CodecError::LengthOutOfRange);
            }
            let _n = _len as usize;
            let raw = cursor.take_slice(_n);
            cursor.settle(core::str::from_utf8(raw).map_err(|_| CodecError::InvalidUtf8))
        };
        let note = cursor.settle(::sce_forge_runtime::codec::Bounded::new(::sce_forge_runtime::codec::FrameText::new(note)).ok_or(CodecError::LengthOutOfRange));
        let note = cursor.hold(note.store::<S, CodecOriginEnvelopeNoteField>());
        let m = {
            let raw = cursor.take_array::<1>();
            raw[0]
        };
        CodecOriginLeafOwned::<S>::read_into(cursor, &mut _out.required);
        if (hdr & 0x01u8) != 0 {
            CodecOriginLeafOwned::<S>::read_into(cursor, _out.optional.get_or_insert_with(CodecOriginLeafOwned::<S>::default));
        } else {
            _out.optional = Default::default();
        }
        if m > 3 {
                cursor.fail(CodecError::TooManyElements);
            }
            cursor.hold_with(|cursor| _out.items.refill(|_vec| {
            let mut _full = false;
            for _ in 0..m {
                if cursor.failed() { break; }
                let _entry = CodecOriginLeafOwned::<S>::read(cursor);
                ::sce_forge_runtime::codec::push_keeping::<_, ::sce_forge_runtime::codec::NoKinds>(_vec, _entry, &mut _full);
            }
            if _full {
                return Err(CodecError::CapacityExceeded);
            }
            Ok(())
        }));
        _out.hdr = hdr;
        _out.note_len = note_len;
        _out.note = note;
        _out.m = m;

    }

    /// [`Self::read_into`] of a value of its own: a list's entry, which the
    /// list then holds.
    pub fn read<'f>(cursor: &mut SceReader<'f>) -> Self where S: CodecOriginEnvelopeFrom<'f> {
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
    pub fn has_opt(&self) -> bool {
        (self.hdr & 0x01) != 0
    }

    pub fn set_has_opt(&mut self, v: bool) {
        if v {
            self.hdr |= 0x01;
        } else {
            self.hdr &= !0x01;
        }
    }

    /// The largest frame of this codec: no value encodes to more bytes.
    /// What `encode_to_vec` reserves, and the size of a caller-owned
    /// `SliceSink` that holds every frame.
    pub const MAX_ENCODED_BYTES: usize = 104;

    /// Encode `self` into the caller-owned sink. Every value has a frame
    /// (docs/adr/0065), so the only error is the sink's own:
    /// `CodecError::BufferOverflow` from a bounded sink when the destination
    /// has insufficient remaining capacity, and none from a sink that cannot
    /// refuse (`VecSink`, `CountSink`).
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> where S: CodecOriginEnvelopeWrite {
        CodecOriginEnvelopeWire::encode_form(self, w)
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
        pub fn encode_to_vec(&self) -> Vec<u8> where S: CodecOriginEnvelopeWrite {
            let mut _sce_v: Vec<u8> = Vec::with_capacity(Self::MAX_ENCODED_BYTES);
            let Ok(()) = self.encode(&mut VecSink::new(&mut _sce_v));
            _sce_v
        }
    }
}

// ── Form (docs/adr/0180, D5) ─────────────────────────────────────────
/// The forms of `CodecOriginEnvelope` its printed body writes, each read through these
/// accessors and written by the form the build gives the codec. A length,
/// a count or the flag a gated field is announced by is not among them;
/// the encode computes those from what is.
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecOriginEnvelopeSource`], by filling the
/// parts ([`CodecOriginEnvelopeParts::of`]).
#[doc(hidden)]
pub trait CodecOriginEnvelopeForm: ::sce_forge_runtime::__private::Form {
    /// The `hdr` field.
    fn hdr(&self) -> u8;
    /// The `note` field.
    fn note(&self) -> ::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::TextRun, 16>;
    /// The `required` field.
    fn required(&self) -> &impl super::codec_origin_leaf::CodecOriginLeafForm;
    /// The `optional` field.
    fn optional(&self) -> Option<&impl super::codec_origin_leaf::CodecOriginLeafForm>;
    /// The `items` field.
    fn items(&self) -> ::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_origin_leaf::CodecOriginLeafForm> + Clone, 3>;

    /// Write the value into `w` by the form the build gives the codec: its
    /// printed body, or its table. A parent writes a value it holds
    /// through this, whatever form the value is in.
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error>;
}

impl<T: CodecOriginEnvelopeForm + ?Sized> CodecOriginEnvelopeForm for &T {
    fn hdr(&self) -> u8 {
        (**self).hdr()
    }
    fn note(&self) -> ::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::TextRun, 16> {
        (**self).note()
    }
    fn required(&self) -> &impl super::codec_origin_leaf::CodecOriginLeafForm {
        (**self).required()
    }
    fn optional(&self) -> Option<&impl super::codec_origin_leaf::CodecOriginLeafForm> {
        (**self).optional()
    }
    fn items(&self) -> ::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_origin_leaf::CodecOriginLeafForm> + Clone, 3> {
        (**self).items()
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        (**self).write_form(w)
    }
}

// ── Source (ADR 0058) ────────────────────────────────────────────────
/// What a value of `CodecOriginEnvelope` says: its presented fields, each in the type
/// its parts hold it in.
/// A consumer's type implements it, and its value reaches the encode through
/// the parts it fills ([`CodecOriginEnvelopeParts::of`]), the one way in. A length, a count or
/// the flag a gated field is announced by is not among them; the encode
/// computes those from what is.
pub trait CodecOriginEnvelopeSource {
    /// The `hdr` field.
    fn hdr(&self) -> u8;
    /// The `note` field.
    fn note(&self) -> ::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameTextRun<'_>, 16>;
    /// The `required` field.
    fn required(&self) -> super::codec_origin_leaf::CodecOriginLeafParts<'_>;
    /// The `optional` field.
    fn optional(&self) -> Option<super::codec_origin_leaf::CodecOriginLeafParts<'_>>;
    /// The `items` field.
    fn items(&self) -> ::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameSlice<'_, super::codec_origin_leaf::CodecOriginLeafParts<'_>>, 3>;
}

/// A value of `CodecOriginEnvelope` held in the types a caller already has, which the
/// encode alone reads (docs/adr/0180, D5): each list a slice of its
/// entries' parts within its bound, each body its own parts in place and
/// each byte string a run of slices. A consumer's value is read into it
/// by [`Self::of`], the one way it reaches the encode.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecOriginEnvelopeParts<'a> {
    /// The `hdr` field.
    pub hdr: u8,
    /// The `note` field.
    pub note: ::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameTextRun<'a>, 16>,
    /// The `required` field.
    pub required: super::codec_origin_leaf::CodecOriginLeafParts<'a>,
    /// The `optional` field.
    pub optional: ::sce_forge_runtime::codec::Maybe<super::codec_origin_leaf::CodecOriginLeafParts<'a>>,
    /// The `items` field.
    pub items: ::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameSlice<'a, super::codec_origin_leaf::CodecOriginLeafParts<'a>>, 3>,
}

impl<'a> ::sce_forge_runtime::__private::Form for CodecOriginEnvelopeParts<'a> {}

impl<'a> CodecOriginEnvelopeForm for CodecOriginEnvelopeParts<'a> {
    fn hdr(&self) -> u8 {
        self.hdr
    }
    fn note(&self) -> ::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::TextRun, 16> {
        self.note
    }
    fn required(&self) -> &impl super::codec_origin_leaf::CodecOriginLeafForm {
        &self.required
    }
    fn optional(&self) -> Option<&impl super::codec_origin_leaf::CodecOriginLeafForm> {
        self.optional.as_option()
    }
    fn items(&self) -> ::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_origin_leaf::CodecOriginLeafForm> + Clone, 3> {
        self.items.iter()
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecOriginEnvelopeWire::write_printed(self, w)
    }
}

#[allow(dead_code)]
impl<'a> CodecOriginEnvelopeParts<'a> {
    /// The parts of what `src` says, each accessor of [`CodecOriginEnvelopeSource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecOriginEnvelopeSource + ?Sized>(src: &'a S) -> Self {
        Self {
            hdr: src.hdr(),
            note: src.note(),
            required: src.required(),
            optional: src.optional().into(),
            items: src.items(),
        }
    }

    /// Encode the parts into the caller-owned sink: the bytes the codec's
    /// `encode` writes for the value they hold, by the form the build gives
    /// the codec.
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecOriginEnvelopeWire::encode_form(self, w)
    }
}

#[allow(dead_code)]
impl<'a> CodecOriginEnvelopeParts<'a> {
    /// The least value of `CodecOriginEnvelope`'s parts: every number zero, every
    /// element a gate decides absent, every list, byte string and text
    /// empty, each body its own least value and the arm of the variant
    /// whose body has one (docs/adr/0180, amendment of 2026-12-13). A
    /// constant, which a writer fills a place no read reads with, as a
    /// slot of a list it stages: the build decided each fact a
    /// constructor of it would check.
    pub const VACANT: Self = Self {
        hdr: 0,
        note: <::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameTextRun<'a>, 16>>::empty(),
        required: <super::codec_origin_leaf::CodecOriginLeafParts<'a>>::VACANT,
        optional: ::sce_forge_runtime::codec::Maybe::none(),
        items: <::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameSlice<'a, super::codec_origin_leaf::CodecOriginLeafParts<'a>>, 3>>::empty(),
    };
}

impl<S: CodecOriginEnvelopeWrite> ::sce_forge_runtime::__private::Form for CodecOriginEnvelopeOwned<S> {}

impl<S: CodecOriginEnvelopeWrite> CodecOriginEnvelopeForm for CodecOriginEnvelopeOwned<S> {
    fn hdr(&self) -> u8 {
        self.hdr
    }
    fn note(&self) -> ::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::TextRun, 16> {
        self.note.as_text()
    }
    fn required(&self) -> &impl super::codec_origin_leaf::CodecOriginLeafForm {
        &self.required
    }
    fn optional(&self) -> Option<&impl super::codec_origin_leaf::CodecOriginLeafForm> {
        self.optional.as_option()
    }
    fn items(&self) -> ::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_origin_leaf::CodecOriginLeafForm> + Clone, 3> {
        self.items.list_iter()
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecOriginEnvelopeWire::write_printed(self, w)
    }
}

/// The codec `CodecOriginEnvelope` itself: what writes a form of its value (its value,
/// its view or its parts, [`CodecOriginEnvelopeParts`]), holding no value and naming no
/// storage profile. A parent and every form write through it, so a
/// profile that cannot hold some field is never asked for here
/// (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecOriginEnvelopeWire;

#[allow(dead_code)]
impl CodecOriginEnvelopeWire {
    /// Encode the value `src` holds into the caller-owned sink: the bytes
    /// `CodecOriginEnvelope::encode` writes for it. A length, a count or a gate flag is
    /// computed from what
    /// `src` holds. Every value `src` can hold has a frame, so the
    /// only error is the sink's (docs/adr/0065).
    pub fn encode_form<S: CodecOriginEnvelopeForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed(src, w)
    }

    /// [`Self::encode_form`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_printed<S: CodecOriginEnvelopeForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        let _k_items: usize = src.items().len();
        let _p_hdr_has_opt_0: bool = src.optional().is_some();
        let _n_d_note_len_0: usize = src.note().len();
        let _d_note_len: u8 = _n_d_note_len_0 as u8;
        let _d_m: u8 = _k_items as u8;
        let _c_hdr: u8 = (src.hdr() & !0x1) | u8::from(_p_hdr_has_opt_0);
        w.write_u8(_c_hdr)?;
        w.write_u8(_d_note_len)?;
        src.note().write_to(w)?;
        w.write_u8(_d_m)?;
        super::codec_origin_leaf::CodecOriginLeafForm::write_form(src.required(), w)?;
        if let Some(_v) = src.optional() {
            super::codec_origin_leaf::CodecOriginLeafForm::write_form(_v, w)?;
        }
        for _e in src.items() {
            super::codec_origin_leaf::CodecOriginLeafForm::write_form(&_e, w)?;
        }
        Ok(())
    }

    /// The bytes [`Self::encode_form`] writes for `src`, found without
    /// writing them: the sum of the widths of its fields, each codec it
    /// holds by its own `size_of` (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    pub fn size_of<S: CodecOriginEnvelopeForm + ?Sized>(src: &S) -> usize {
        let mut _n: usize = 0;
        let _k_items: usize = src.items().len();
        let _p_hdr_has_opt_0: bool = src.optional().is_some();
        let _n_d_note_len_0: usize = src.note().len();
        let _d_note_len: u8 = _n_d_note_len_0 as u8;
        let _d_m: u8 = _k_items as u8;
        let _c_hdr: u8 = (src.hdr() & !0x1) | u8::from(_p_hdr_has_opt_0);
        _n += 2;
        _n += src.note().len();
        _n += 1;
        _n += super::codec_origin_leaf::CodecOriginLeafWire::size_of(src.required());
        if let Some(_v) = src.optional() {
            _n += super::codec_origin_leaf::CodecOriginLeafWire::size_of(_v);
        }
        for _e in src.items() {
            _n += super::codec_origin_leaf::CodecOriginLeafWire::size_of(&_e);
        }
        _n
    }
}

impl<S: CodecOriginEnvelopeForm + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S> for CodecOriginEnvelopeWire {
    type Error<E> = E;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> where CodecError: From<K::Error> {
        <S as CodecOriginEnvelopeForm>::write_form(src, w)
    }

    #[inline]
    fn size(src: &S) -> Result<usize, Self::Error<::core::convert::Infallible>> {
        Ok(Self::size_of(src))
    }
}

#[allow(dead_code)]
impl CodecOriginEnvelopeWire {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: CodecOriginEnvelopeForm + ?Sized>(src: &S) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: CodecOriginEnvelopeForm + ?Sized>(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        <S as CodecOriginEnvelopeForm>::write_form(src, &mut sink)?;
        Ok(sink.position())
    }
}


// ── Owned projection (storage-parameterised native form) ─────────────
// `CodecOriginEnvelope<'a>` above is a zero-copy view borrowing the decode
// buffer. Consumers that persist a decoded value beyond the buffer's
// lifetime — including the self-contained bounded-collection that stores
// elements by value — call `.try_into_owned()` for this lifetime-free
// `CodecOriginEnvelopeOwned`. The rkyv-style Archived(borrowed) ↔ native
// (owned) split, both generated from the one SCXML source (SSOT).
//
// The owned form is parameterised by a storage profile rather than fixed at
// build-configuration time: `CodecOriginEnvelopeOwned<Heap>` holds growable
// containers with the declared capacities advisory, `CodecOriginEnvelopeOwned<Inline>`
// holds every field inline at its declared capacity and never allocates, and
// both exist in the same binary. `CodecOriginEnvelopeOwned` alone is the build's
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
// `let v: CodecOriginEnvelopeOwned = CodecOriginEnvelopeOwned { .. };`
// — because the fields reach the profile through its associated container
// types, which cannot be run backwards to recover the profile from a value.
// Naming it once is also what lets each field's container infer, so no call
// site repeats a capacity. A capacity is not in this file at all except as
// what `Inline` holds: a deployment answers for the same tags from its own.

// The lent value at any profile `D` that holds its lists: what a decode of a
// frame gives where bytes and text borrow it, `CodecOriginEnvelope<'a>` being it
// at `Inline` (docs/adr/0077 §7).
#[allow(dead_code)]
impl<'a, D> CodecOriginEnvelopeIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecOriginEnvelopeLentStorage {
    /// Deep-copy this borrowed zero-copy view into an owned, lifetime-free
    /// [`CodecOriginEnvelopeOwned`] held in the given storage profile. Call at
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
    pub fn try_into_owned_in<S: CodecOriginEnvelopeFrom<'a>>(self) -> Result<CodecOriginEnvelopeOwned<S>, CodecError> {
        Ok(CodecOriginEnvelopeOwned {
            hdr: self.hdr,
            note_len: self.note_len,
            note: self.note.store::<S, CodecOriginEnvelopeNoteField>()?,
            m: self.m,
            required: self.required.try_into_owned_in::<S>()?,
            optional: self.optional.into_option().map(|_v| _v.try_into_owned_in::<S>()).transpose()?.into(),
            items: ::sce_forge_runtime::codec::try_collect_bounded(self.items, |_e| _e.try_into_owned_in::<S>())?,
        })
    }

    /// The same projection at the build's default storage profile — growable
    /// where an allocator exists, inline on the heap-free tier.
    pub fn try_into_owned(self) -> Result<CodecOriginEnvelopeOwned, CodecError> {
        self.try_into_owned_in()
    }
}

#[allow(dead_code)]
impl<S: CodecOriginEnvelopeStorage> CodecOriginEnvelopeOwned<S> {
    /// Re-borrow this owned value back into the zero-copy borrowed view —
    /// the inverse of `try_into_owned_in`. `encode` lives only on the
    /// borrowed view (the owned form is read-only), so an owned consumer
    /// reaches it via `try_as_borrowed` then `encode` / `encode_to_vec`.
    /// Each field is projected by reference — a cheap re-borrow, not a copy.
    /// Fallible: a bounded `<sce:repeat>` / `<sce:tlv-chain>` list holding
    /// more than its declared `N` raises `CodecError::TooManyElements` — the
    /// same bound decode enforces. Only a growable profile can hold such a
    /// list; on the inline profile the source is already within bounds.
    pub fn try_as_borrowed(&self) -> Result<CodecOriginEnvelopeIn<::sce_forge_runtime::codec::Lent<'_, S>>, CodecError> {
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
    pub fn try_as_borrowed_into<'o>(&'o self, _out: &mut CodecOriginEnvelopeIn<::sce_forge_runtime::codec::Lent<'o, S>>) -> Result<(), CodecError> {
        _out.hdr = self.hdr;
        _out.note_len = self.note_len;
        _out.note = self.note.as_text();
        _out.m = self.m;
        self.required.as_borrowed_into(&mut _out.required);
        match self.optional.as_option() {
            Some(_v) => _v.as_borrowed_into(_out.optional.insert(Default::default())),
            None => _out.optional = Default::default(),
        }
        _out.items.refill(|_d| ::sce_forge_runtime::codec::try_project_bounded_into(_d, self.items.inner(), |_e| Ok(_e.as_borrowed())))?;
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
    pub fn transcode_in<D: for<'x> CodecOriginEnvelopeFrom<'x>>(&self) -> Result<CodecOriginEnvelopeOwned<D>, CodecError> {
        self.try_as_borrowed()?.try_into_owned_in::<D>()
    }
}

/// What the origin projection of `CodecOriginEnvelope` asks of a storage profile
/// beside CodecOriginEnvelopeStorage: that it is an origin profile, and
/// that each byte string and text of `CodecOriginEnvelope` and of the codecs it
/// holds is built from the origin by the container the profile holds it in.
#[allow(dead_code)]
pub trait CodecOriginEnvelopeOrigin: CodecOriginEnvelopeStorage + ::sce_forge_runtime::codec::OriginStorage + ::sce_forge_runtime::codec::OriginStr<CodecOriginEnvelopeNoteField> + super::codec_origin_leaf::CodecOriginLeafOrigin {}

impl<S: CodecOriginEnvelopeStorage + ::sce_forge_runtime::codec::OriginStorage + ::sce_forge_runtime::codec::OriginStr<CodecOriginEnvelopeNoteField> + super::codec_origin_leaf::CodecOriginLeafOrigin> CodecOriginEnvelopeOrigin for S {}

#[allow(dead_code)]
impl<'a, D> CodecOriginEnvelopeIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecOriginEnvelopeLentStorage {
    /// Project this borrowed view into an owned [`CodecOriginEnvelopeOwned`]
    /// whose byte and text containers are each built from the slice AND
    /// `origin`, the buffer the view was decoded from, by the
    /// container the profile holds that field in. A container that shares
    /// that buffer refers back to it instead of copying out of it; what the
    /// origin is, and what to do with a slice that does not come from it, is
    /// the profile's to say, field by field.
    ///
    /// `try_into_owned_in` stays the copying projection. Every codec this one
    /// embeds, repeats or dispatches to must have been generated with
    /// `--owned-origin` as well.
    pub fn try_into_owned_in_origin<S: CodecOriginEnvelopeOrigin>(self, origin: &<S as ::sce_forge_runtime::codec::OriginStorage>::Origin) -> Result<CodecOriginEnvelopeOwned<S>, CodecError> {
        Ok(CodecOriginEnvelopeOwned {
            hdr: self.hdr,
            note_len: self.note_len,
            note: ::sce_forge_runtime::codec::Bounded::from_built_text(<S as ::sce_forge_runtime::codec::OriginStr<CodecOriginEnvelopeNoteField>>::str_from(origin, self.note.into_inner().as_str()))?,
            m: self.m,
            required: self.required.try_into_owned_in_origin::<S>(origin)?,
            optional: self.optional.into_option().map(|_v| _v.try_into_owned_in_origin::<S>(origin)).transpose()?.into(),
            items: ::sce_forge_runtime::codec::try_collect_bounded(self.items, |_e| _e.try_into_owned_in_origin::<S>(origin))?,
        })
    }
}
