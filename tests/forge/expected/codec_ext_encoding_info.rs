#![doc = "SCE-MAP: codec_ext_encoding_info:44 :: _forge_body"]
// SCE-MAP: codec_ext_encoding_info:44 :: _forge_body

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
/// The field `schema` of `CodecExtEncodingInfo`, which a storage profile
/// answers for by this type.
#[allow(dead_code)]
pub struct CodecExtEncodingInfoSchemaField;

impl ::sce_forge_runtime::codec::HoldsBytes<CodecExtEncodingInfoSchemaField> for ::sce_forge_runtime::codec::Inline {
    type Bytes = ::sce_forge_runtime::codec::SceBytes<64, ::sce_forge_runtime::portable::Inline>;
}


/// What `CodecExtEncodingInfoIn` and the codecs it holds ask of a storage profile.
#[allow(dead_code)]
pub trait CodecExtEncodingInfoStorage: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsBytes<CodecExtEncodingInfoSchemaField> {}

impl<S: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsBytes<CodecExtEncodingInfoSchemaField>> CodecExtEncodingInfoStorage for S {}

/// What `CodecExtEncodingInfoIn<Lent<'a, D>>` asks of the profile `D`: how it holds
/// the lists of `CodecExtEncodingInfo` and of the codecs it holds, since the lent
/// form borrows every byte string and text from the frame (docs/adr/0077 §7).
#[allow(dead_code)]
pub trait CodecExtEncodingInfoLentStorage: ::core::fmt::Debug + Clone + PartialEq {}

impl<D: ::core::fmt::Debug + Clone + PartialEq> CodecExtEncodingInfoLentStorage for D {}

/// What a decode of a frame of the lifetime `'f` asks of a storage profile
/// beside CodecExtEncodingInfoStorage: how it stores each field of that frame.
/// Where the build reads the value by its table, the profile also states
/// itself (CodecExtEncodingInfoStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecExtEncodingInfoFrom<'f>: CodecExtEncodingInfoStorage + ::sce_forge_runtime::codec::StoresBytes<'f, CodecExtEncodingInfoSchemaField> {
    /// Read a `CodecExtEncodingInfoIn` through `cursor` in the form the build
    /// gives it: by its table, or by its printed body.
    #[doc(hidden)]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecExtEncodingInfoIn<Self>
    where
        Self: Sized;

    /// [`Self::read_by_form`] into `out`, which the read writes over.
    #[doc(hidden)]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecExtEncodingInfoIn<Self>)
    where
        Self: Sized;
}

impl<'f, S: CodecExtEncodingInfoStorage + ::sce_forge_runtime::codec::StoresBytes<'f, CodecExtEncodingInfoSchemaField>> CodecExtEncodingInfoFrom<'f> for S {
    #[inline]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecExtEncodingInfoIn<S> {
        CodecExtEncodingInfoIn::<S>::read(cursor)
    }

    #[inline]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecExtEncodingInfoIn<S>) {
        CodecExtEncodingInfoIn::<S>::read_into(cursor, out);
    }
}

/// What a table of `CodecExtEncodingInfoIn`, or of a codec it holds, asks of a
/// storage profile beside CodecExtEncodingInfoStorage: that the profile and the
/// container of each field state their layouts (docs/adr/0180, D2). The impls
/// that read and write a value by its table ask it, and no public signature
/// does; the profile holds every codec its build keeps printed without it.
#[allow(dead_code)]
pub trait CodecExtEncodingInfoStated: CodecExtEncodingInfoStorage + ::sce_forge_runtime::table::StatedProfile + ::sce_forge_runtime::table::StatesBytes<CodecExtEncodingInfoSchemaField> {}

impl<S: CodecExtEncodingInfoStorage + ::sce_forge_runtime::table::StatedProfile + ::sce_forge_runtime::table::StatesBytes<CodecExtEncodingInfoSchemaField>> CodecExtEncodingInfoStated for S {}

/// What an encode of `CodecExtEncodingInfoIn` asks of a storage profile beside
/// CodecExtEncodingInfoStorage: that each codec it holds is written at the profile
/// too, and where the build writes the value by its table, that the profile
/// states itself (CodecExtEncodingInfoStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecExtEncodingInfoWrite: CodecExtEncodingInfoStorage {
    /// Write `value` into `w` in the form the build gives it: by its table,
    /// or by its printed body, with the flags a parent sets where the codec
    /// has any (docs/adr/0180, D5).
    #[doc(hidden)]
    fn write_by_form<K: SceSink>(value: &CodecExtEncodingInfoIn<Self>, w: &mut K) -> Result<(), K::Error>
    where
        Self: Sized;
}

impl<S: CodecExtEncodingInfoStorage> CodecExtEncodingInfoWrite for S {
    #[inline]
    fn write_by_form<K: SceSink>(value: &CodecExtEncodingInfoIn<S>, w: &mut K) -> Result<(), K::Error> {
        CodecExtEncodingInfoWire::write_printed(value, w)
    }
}
/// The group `CodecExtEncodingInfoCombinedIdHasSchema` as `CodecExtEncodingInfoOwned` holds it, in the storage
/// profile `S`.
#[allow(dead_code)]
pub type CodecExtEncodingInfoCombinedIdHasSchemaOwned<S> = CodecExtEncodingInfoCombinedIdHasSchema<::sce_forge_runtime::codec::Bounded<<S as ::sce_forge_runtime::codec::HoldsBytes<CodecExtEncodingInfoSchemaField>>::Bytes, 64>>;

// `CodecExtEncodingInfoIn<S>` is the one value this codec has, at the storage
// profile `S` (docs/adr/0077 §7). `CodecExtEncodingInfo<'a>` is it on `Lent`, which
// borrows bytes and text from the frame, and `CodecExtEncodingInfoOwned<S>` names it
// at a profile that holds them.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
pub struct CodecExtEncodingInfoIn<S: CodecExtEncodingInfoStorage> {
    pub combined_id: u32,
    pub combined_id_has_schema: CodecExtEncodingInfoCombinedIdHasSchemaOwned<S>,
}

/// The eager form: bytes and text borrowed from the frame, lists held inline.
#[allow(dead_code)]
pub type CodecExtEncodingInfo<'a> = CodecExtEncodingInfoIn<::sce_forge_runtime::codec::Lent<'a>>;

/// The value at a profile that holds its bytes and text.
#[allow(dead_code)]
pub type CodecExtEncodingInfoOwned<S = ::sce_forge_runtime::codec::DefaultStorage> = CodecExtEncodingInfoIn<S>;

impl<S: CodecExtEncodingInfoStorage> Default for CodecExtEncodingInfoIn<S> {
    fn default() -> Self {
        Self {
            combined_id: Default::default(),
            combined_id_has_schema: Default::default(),
        }
    }
}

// `CodecExtEncodingInfo` is not a table of its value's layout (docs/adr/0180, D1):
// a gate decides a group of its fields, which no table states, so every build reads and writes it by its printed body.

#[allow(dead_code)]
impl<S: CodecExtEncodingInfoStorage> CodecExtEncodingInfoIn<S> {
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
    pub fn decode<'f>(cursor: &mut SceCursor<'f>) -> Result<Self, CodecError> where S: CodecExtEncodingInfoFrom<'f> {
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
    pub fn decode_into<'f>(cursor: &mut SceCursor<'f>, _out: &mut Self) -> Result<(), CodecError> where S: CodecExtEncodingInfoFrom<'f> {
        cursor.read_frame(|cursor| Self::read_into(cursor, _out))
    }

    /// Read the frame through `cursor`, the frame's reader, into `_out`: every
    /// read total, each refusal recorded in the reader and the first of them
    /// the frame's verdict, which the reader says once the frame is read
    /// (docs/adr/0128). A codec that embeds or dispatches to this one reads it
    /// through its own reader, so one frame has one verdict, and through this
    /// one function, out of line where the set reads it from two sites or more
    /// so that no site holds a copy (docs/adr/0136, docs/adr/0137).
    pub fn read_into<'f>(cursor: &mut SceReader<'f>, _out: &mut Self) where S: CodecExtEncodingInfoFrom<'f> {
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
        let combined_id = cursor.read_vle_u32();
        let schema_size = {
            let raw = cursor.take_array::<1>();
            raw[0]
        };
        let schema = if (combined_id & 0x00000001u32) != 0 {
            let _len = schema_size;
            if _len > 64 {
                cursor.fail(CodecError::LengthOutOfRange);
            }
            let _n = _len as usize;
            Some(cursor.take_slice(_n))
        } else {
            None
        };
        let schema = cursor.settle(schema.map(|_v| ::sce_forge_runtime::codec::Bounded::new(::sce_forge_runtime::codec::FrameBytes::new(_v)).ok_or(CodecError::LengthOutOfRange)).transpose());
        let schema = cursor.hold(schema.map(|_v| _v.store::<S, CodecExtEncodingInfoSchemaField>()).transpose());
        _out.combined_id = combined_id;
        if cursor.clean() {
            _out.combined_id_has_schema = if (combined_id & 0x00000001u32) != 0 { CodecExtEncodingInfoCombinedIdHasSchema::HasSchema { schema: schema.unwrap_or_default() } } else { CodecExtEncodingInfoCombinedIdHasSchema::NotHasSchema { schema_size } };
        }

    }

    /// [`Self::read_into`] of a value of its own: a list's entry, which the
    /// list then holds.
    pub fn read<'f>(cursor: &mut SceReader<'f>) -> Self where S: CodecExtEncodingInfoFrom<'f> {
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
    pub fn has_schema(&self) -> bool {
        (self.combined_id & 0x00000001) != 0
    }

    pub fn set_has_schema(&mut self, v: bool) {
        if v {
            self.combined_id |= 0x00000001;
        } else {
            self.combined_id &= !0x00000001;
        }
    }

    /// Worst-case encoded byte count for this codec — the upper bound
    /// against which `VecSink::new` reserves capacity in the
    /// `encode_to_vec` facade, and the natural reserve hint for
    /// caller-owned `SliceSink` allocations.
    pub const MAX_ENCODED_BYTES: usize = 71;

    /// Encode `self` into the caller-owned sink. Every value has a frame
    /// (docs/adr/0065), so the only error is the sink's own:
    /// `CodecError::BufferOverflow` from a bounded sink when the destination
    /// has insufficient remaining capacity, and none from a sink that cannot
    /// refuse (`VecSink`, `CountSink`).
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> where S: CodecExtEncodingInfoWrite {
        CodecExtEncodingInfoWire::encode_form(self, w)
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
        pub fn encode_to_vec(&self) -> Vec<u8> where S: CodecExtEncodingInfoWrite {
            let mut _sce_v: Vec<u8> = Vec::with_capacity(Self::MAX_ENCODED_BYTES);
            let Ok(()) = self.encode(&mut VecSink::new(&mut _sce_v));
            _sce_v
        }
    }
}

/// The fields `combined_id.has_schema` decide (docs/adr/0065 §6 R4b, R4c): a value holds the
/// ones of one arm, and `CodecExtEncodingInfo` derives the gates from which.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CodecExtEncodingInfoCombinedIdHasSchema<Schema> {
    /// While `combined_id.has_schema` holds.
    HasSchema {
        /// The `schema` field.
        schema: Schema,
    },
    /// While `combined_id.has_schema` does not hold.
    NotHasSchema {
        /// The `schema_size` field.
        schema_size: u8,
    },
}

impl<Schema: Default> Default for CodecExtEncodingInfoCombinedIdHasSchema<Schema> {
    /// The arm held while `combined_id.has_schema` does not hold, each field at its type's default.
    fn default() -> Self {
        Self::NotHasSchema { schema_size: Default::default(), }
    }
}

// ── Form (docs/adr/0180, D5) ─────────────────────────────────────────
/// The forms of `CodecExtEncodingInfo` its printed body writes, each read through these
/// accessors and written by the form the build gives the codec. A length,
/// a count or the flag a gated field is announced by is not among them;
/// the encode computes those from what is.
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecExtEncodingInfoSource`], by filling the
/// parts ([`CodecExtEncodingInfoParts::of`]).
#[doc(hidden)]
pub trait CodecExtEncodingInfoForm: ::sce_forge_runtime::__private::Form {
    /// The `combined_id` field.
    fn combined_id(&self) -> u32;
    /// The fields `combined_id.has_schema` decides, held together (docs/adr/0065 §6 R4).
    fn combined_id_has_schema(&self) -> CodecExtEncodingInfoCombinedIdHasSchema<::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::ByteRun, 64>>;

    /// Write the value into `w` by the form the build gives the codec: its
    /// printed body, or its table. A parent writes a value it holds
    /// through this, whatever form the value is in.
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error>;
}

impl<T: CodecExtEncodingInfoForm + ?Sized> CodecExtEncodingInfoForm for &T {
    fn combined_id(&self) -> u32 {
        (**self).combined_id()
    }
    fn combined_id_has_schema(&self) -> CodecExtEncodingInfoCombinedIdHasSchema<::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::ByteRun, 64>> {
        (**self).combined_id_has_schema()
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        (**self).write_form(w)
    }
}

// ── Source (ADR 0058) ────────────────────────────────────────────────
/// What a value of `CodecExtEncodingInfo` says: its presented fields, each in the type
/// its parts hold it in.
/// A consumer's type implements it, and its value reaches the encode through
/// the parts it fills ([`CodecExtEncodingInfoParts::of`]), the one way in. A length, a count or
/// the flag a gated field is announced by is not among them; the encode
/// computes those from what is.
pub trait CodecExtEncodingInfoSource {
    /// The `combined_id` field.
    fn combined_id(&self) -> u32;
    /// The fields `combined_id.has_schema` decides, held together (docs/adr/0065 §6 R4).
    fn combined_id_has_schema(&self) -> CodecExtEncodingInfoCombinedIdHasSchemaParts<'_>;
}

/// The group `CodecExtEncodingInfoCombinedIdHasSchema` as `CodecExtEncodingInfoParts` holds it.
#[allow(dead_code)]
pub type CodecExtEncodingInfoCombinedIdHasSchemaParts<'a> = CodecExtEncodingInfoCombinedIdHasSchema<::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameRun<'a>, 64>>;

/// A value of `CodecExtEncodingInfo` held in the types a caller already has, which the
/// encode alone reads (docs/adr/0180, D5): each list a slice of its
/// entries' parts within its bound, each body its own parts in place and
/// each byte string a run of slices. A consumer's value is read into it
/// by [`Self::of`], the one way it reaches the encode.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecExtEncodingInfoParts<'a> {
    /// The `combined_id` field.
    pub combined_id: u32,
    /// The fields `combined_id.has_schema` decides, held together (docs/adr/0065 §6 R4).
    pub combined_id_has_schema: CodecExtEncodingInfoCombinedIdHasSchemaParts<'a>,
}

impl<'a> ::sce_forge_runtime::__private::Form for CodecExtEncodingInfoParts<'a> {}

impl<'a> CodecExtEncodingInfoForm for CodecExtEncodingInfoParts<'a> {
    fn combined_id_has_schema(&self) -> CodecExtEncodingInfoCombinedIdHasSchema<::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::ByteRun, 64>> {
        match &self.combined_id_has_schema {
            CodecExtEncodingInfoCombinedIdHasSchema::HasSchema { schema } => CodecExtEncodingInfoCombinedIdHasSchema::HasSchema { schema: *schema },
            CodecExtEncodingInfoCombinedIdHasSchema::NotHasSchema { schema_size } => CodecExtEncodingInfoCombinedIdHasSchema::NotHasSchema { schema_size: *schema_size },
        }
    }
    fn combined_id(&self) -> u32 {
        self.combined_id
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecExtEncodingInfoWire::write_printed(self, w)
    }
}

#[allow(dead_code)]
impl<'a> CodecExtEncodingInfoParts<'a> {
    /// The parts of what `src` says, each accessor of [`CodecExtEncodingInfoSource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecExtEncodingInfoSource + ?Sized>(src: &'a S) -> Self {
        Self {
            combined_id: src.combined_id(),
            combined_id_has_schema: src.combined_id_has_schema(),
        }
    }

    /// Encode the parts into the caller-owned sink: the bytes the codec's
    /// `encode` writes for the value they hold, by the form the build gives
    /// the codec.
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecExtEncodingInfoWire::encode_form(self, w)
    }
}

impl<S: CodecExtEncodingInfoWrite> ::sce_forge_runtime::__private::Form for CodecExtEncodingInfoOwned<S> {}

impl<S: CodecExtEncodingInfoWrite> CodecExtEncodingInfoForm for CodecExtEncodingInfoOwned<S> {
    fn combined_id_has_schema(&self) -> CodecExtEncodingInfoCombinedIdHasSchema<::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::ByteRun, 64>> {
        match &self.combined_id_has_schema {
            CodecExtEncodingInfoCombinedIdHasSchema::HasSchema { schema } => CodecExtEncodingInfoCombinedIdHasSchema::HasSchema { schema: schema.as_bytes() },
            CodecExtEncodingInfoCombinedIdHasSchema::NotHasSchema { schema_size } => CodecExtEncodingInfoCombinedIdHasSchema::NotHasSchema { schema_size: *schema_size },
        }
    }
    fn combined_id(&self) -> u32 {
        self.combined_id
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecExtEncodingInfoWire::write_printed(self, w)
    }
}

/// The codec `CodecExtEncodingInfo` itself: what writes a form of its value (its value,
/// its view or its parts, [`CodecExtEncodingInfoParts`]), holding no value and naming no
/// storage profile. A parent and every form write through it, so a
/// profile that cannot hold some field is never asked for here
/// (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecExtEncodingInfoWire;

#[allow(dead_code)]
impl CodecExtEncodingInfoWire {
    /// Encode the value `src` holds into the caller-owned sink: the bytes
    /// `CodecExtEncodingInfo::encode` writes for it. A length, a count or a gate flag is
    /// computed from what
    /// `src` holds. Every value `src` can hold has a frame, so the
    /// only error is the sink's (docs/adr/0065).
    pub fn encode_form<S: CodecExtEncodingInfoForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed(src, w)
    }

    /// [`Self::encode_form`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_printed<S: CodecExtEncodingInfoForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        let (_m_schema, _m_schema_size) = match src.combined_id_has_schema() {
            CodecExtEncodingInfoCombinedIdHasSchema::HasSchema { schema } => (Some(schema), None),
            CodecExtEncodingInfoCombinedIdHasSchema::NotHasSchema { schema_size } => (None, Some(schema_size)),
        };
        let _p_combined_id_has_schema_0: bool = _m_schema.is_some();
        let _n_d_schema_size_0: usize = match _m_schema {
            Some(_v) => _v.len(),
            None => 0,
        };
        let _f_d_schema_size: Option<usize> = if _m_schema.is_some() { Some(_n_d_schema_size_0) } else { None };
        let _d_schema_size: u8 = match _f_d_schema_size {
            Some(_n) => _n as u8,
            None => _m_schema_size.unwrap_or_default(),
        };
        let _c_combined_id: u32 = (src.combined_id() & !0x1) | u32::from(_p_combined_id_has_schema_0);
        w.write_vle_u32(_c_combined_id)?;
        w.write_u8(_d_schema_size)?;
        if let Some(_v) = _m_schema {
            _v.write_to(w)?;
        }
        Ok(())
    }

    /// The bytes [`Self::encode_form`] writes for `src`, found without
    /// writing them: the sum of the widths of its fields, each codec it
    /// holds by its own `size_of` (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    pub fn size_of<S: CodecExtEncodingInfoForm + ?Sized>(src: &S) -> usize {
        let mut _n: usize = 0;
        let (_m_schema, _m_schema_size) = match src.combined_id_has_schema() {
            CodecExtEncodingInfoCombinedIdHasSchema::HasSchema { schema } => (Some(schema), None),
            CodecExtEncodingInfoCombinedIdHasSchema::NotHasSchema { schema_size } => (None, Some(schema_size)),
        };
        let _p_combined_id_has_schema_0: bool = _m_schema.is_some();
        let _n_d_schema_size_0: usize = match _m_schema {
            Some(_v) => _v.len(),
            None => 0,
        };
        let _f_d_schema_size: Option<usize> = if _m_schema.is_some() { Some(_n_d_schema_size_0) } else { None };
        let _d_schema_size: u8 = match _f_d_schema_size {
            Some(_n) => _n as u8,
            None => _m_schema_size.unwrap_or_default(),
        };
        let _c_combined_id: u32 = (src.combined_id() & !0x1) | u32::from(_p_combined_id_has_schema_0);
        _n += ::sce_forge_runtime::codec::vle_width(u64::from(_c_combined_id), 32);
        _n += 1;
        if let Some(_v) = _m_schema {
            _n += _v.len();
        }
        _n
    }
}

impl<S: CodecExtEncodingInfoForm + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S> for CodecExtEncodingInfoWire {
    type Error<E> = E;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> where CodecError: From<K::Error> {
        <S as CodecExtEncodingInfoForm>::write_form(src, w)
    }

    #[inline]
    fn size(src: &S) -> Result<usize, Self::Error<::core::convert::Infallible>> {
        Ok(Self::size_of(src))
    }
}

#[allow(dead_code)]
impl CodecExtEncodingInfoWire {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: CodecExtEncodingInfoForm + ?Sized>(src: &S) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: CodecExtEncodingInfoForm + ?Sized>(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        <S as CodecExtEncodingInfoForm>::write_form(src, &mut sink)?;
        Ok(sink.position())
    }
}


// ── Owned projection (storage-parameterised native form) ─────────────
// `CodecExtEncodingInfo<'a>` above is a zero-copy view borrowing the decode
// buffer. Consumers that persist a decoded value beyond the buffer's
// lifetime — including the self-contained bounded-collection that stores
// elements by value — call `.try_into_owned()` for this lifetime-free
// `CodecExtEncodingInfoOwned`. The rkyv-style Archived(borrowed) ↔ native
// (owned) split, both generated from the one SCXML source (SSOT).
//
// The owned form is parameterised by a storage profile rather than fixed at
// build-configuration time: `CodecExtEncodingInfoOwned<Heap>` holds growable
// containers with the declared capacities advisory, `CodecExtEncodingInfoOwned<Inline>`
// holds every field inline at its declared capacity and never allocates, and
// both exist in the same binary. `CodecExtEncodingInfoOwned` alone is the build's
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
// `let v: CodecExtEncodingInfoOwned = CodecExtEncodingInfoOwned { .. };`
// — because the fields reach the profile through its associated container
// types, which cannot be run backwards to recover the profile from a value.
// Naming it once is also what lets each field's container infer, so no call
// site repeats a capacity. A capacity is not in this file at all except as
// what `Inline` holds: a deployment answers for the same tags from its own.

// The lent value at any profile `D` that holds its lists: what a decode of a
// frame gives where bytes and text borrow it, `CodecExtEncodingInfo<'a>` being it
// at `Inline` (docs/adr/0077 §7).
#[allow(dead_code)]
impl<'a, D> CodecExtEncodingInfoIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecExtEncodingInfoLentStorage {
    /// Deep-copy this borrowed zero-copy view into an owned, lifetime-free
    /// [`CodecExtEncodingInfoOwned`] held in the given storage profile. Call at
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
    pub fn try_into_owned_in<S: CodecExtEncodingInfoFrom<'a>>(self) -> Result<CodecExtEncodingInfoOwned<S>, CodecError> {
        Ok(CodecExtEncodingInfoOwned {
            combined_id: self.combined_id,
            combined_id_has_schema: match self.combined_id_has_schema { CodecExtEncodingInfoCombinedIdHasSchema::HasSchema { schema } => CodecExtEncodingInfoCombinedIdHasSchema::HasSchema { schema: schema.store::<S, CodecExtEncodingInfoSchemaField>()? }, CodecExtEncodingInfoCombinedIdHasSchema::NotHasSchema { schema_size } => CodecExtEncodingInfoCombinedIdHasSchema::NotHasSchema { schema_size }, },
        })
    }

    /// The same projection at the build's default storage profile — growable
    /// where an allocator exists, inline on the heap-free tier.
    pub fn try_into_owned(self) -> Result<CodecExtEncodingInfoOwned, CodecError> {
        self.try_into_owned_in()
    }
}

#[allow(dead_code)]
impl<S: CodecExtEncodingInfoStorage> CodecExtEncodingInfoOwned<S> {
    /// Re-borrow this owned value back into the zero-copy borrowed view —
    /// the inverse of `try_into_owned_in`. `encode` lives only on the
    /// borrowed view (the owned form is read-only), so an owned consumer
    /// reaches it via `as_borrowed` then `encode` / `encode_to_vec`.
    /// Each field is projected by reference — a cheap re-borrow, not a copy.
    pub fn as_borrowed(&self) -> CodecExtEncodingInfoIn<::sce_forge_runtime::codec::Lent<'_, S>> {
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
    pub fn as_borrowed_into<'o>(&'o self, _out: &mut CodecExtEncodingInfoIn<::sce_forge_runtime::codec::Lent<'o, S>>) {
        _out.combined_id = self.combined_id;
        match &self.combined_id_has_schema {
            CodecExtEncodingInfoCombinedIdHasSchema::HasSchema { schema } => {
                let mut _o_schema: ::sce_forge_runtime::codec::Bounded<<::sce_forge_runtime::codec::Lent<'o, S> as ::sce_forge_runtime::codec::HoldsBytes<CodecExtEncodingInfoSchemaField>>::Bytes, 64> = Default::default();
                _o_schema = schema.as_bytes();
                _out.combined_id_has_schema = CodecExtEncodingInfoCombinedIdHasSchema::HasSchema { schema: _o_schema };
            }
            CodecExtEncodingInfoCombinedIdHasSchema::NotHasSchema { schema_size } => {
                let mut _o_schema_size: u8 = Default::default();
                _o_schema_size = *schema_size;
                _out.combined_id_has_schema = CodecExtEncodingInfoCombinedIdHasSchema::NotHasSchema { schema_size: _o_schema_size };
            }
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
    pub fn transcode_in<D: for<'x> CodecExtEncodingInfoFrom<'x>>(&self) -> Result<CodecExtEncodingInfoOwned<D>, CodecError> {
        self.as_borrowed().try_into_owned_in::<D>()
    }
}
