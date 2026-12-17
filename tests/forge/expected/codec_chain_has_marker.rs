#![doc = "SCE-MAP: codec_chain_has_marker:28 :: _forge_body"]
// SCE-MAP: codec_chain_has_marker:28 :: _forge_body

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
use super::codec_zenoh_ext_entry::CodecZenohExtEntryOwned;
use super::codec_chain_has_marker_slice::CodecChainHasMarkerSliceOwned;
/// The field `extensions` of `CodecChainHasMarker`, which a storage profile
/// answers for by this type.
#[allow(dead_code)]
pub struct CodecChainHasMarkerExtensionsField;

impl ::sce_forge_runtime::codec::HoldsList<CodecChainHasMarkerExtensionsField> for ::sce_forge_runtime::codec::Inline {
    type List<T> = ::sce_forge_runtime::codec::BoundedList<T, 4, ::sce_forge_runtime::portable::Inline> where T: Default + ::core::fmt::Debug + Clone + PartialEq;
}


/// The field `payload` of `CodecChainHasMarker`, which a storage profile
/// answers for by this type.
#[allow(dead_code)]
pub struct CodecChainHasMarkerPayloadField;

impl ::sce_forge_runtime::codec::HoldsBytes<CodecChainHasMarkerPayloadField> for ::sce_forge_runtime::codec::Inline {
    type Bytes = ::sce_forge_runtime::codec::SceBytes<256, ::sce_forge_runtime::portable::Inline>;
}


/// The field `slices` of `CodecChainHasMarker`, which a storage profile
/// answers for by this type.
#[allow(dead_code)]
pub struct CodecChainHasMarkerSlicesField;

impl ::sce_forge_runtime::codec::HoldsList<CodecChainHasMarkerSlicesField> for ::sce_forge_runtime::codec::Inline {
    type List<T> = ::sce_forge_runtime::codec::BoundedList<T, 4, ::sce_forge_runtime::portable::Inline> where T: Default + ::core::fmt::Debug + Clone + PartialEq;
}


/// What `CodecChainHasMarkerIn` and the codecs it holds ask of a storage profile.
#[allow(dead_code)]
pub trait CodecChainHasMarkerStorage: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecChainHasMarkerExtensionsField> + ::sce_forge_runtime::codec::HoldsBytes<CodecChainHasMarkerPayloadField> + ::sce_forge_runtime::codec::HoldsList<CodecChainHasMarkerSlicesField> + super::codec_zenoh_ext_entry::CodecZenohExtEntryStorage + super::codec_chain_has_marker_slice::CodecChainHasMarkerSliceStorage {}

impl<S: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecChainHasMarkerExtensionsField> + ::sce_forge_runtime::codec::HoldsBytes<CodecChainHasMarkerPayloadField> + ::sce_forge_runtime::codec::HoldsList<CodecChainHasMarkerSlicesField> + super::codec_zenoh_ext_entry::CodecZenohExtEntryStorage + super::codec_chain_has_marker_slice::CodecChainHasMarkerSliceStorage> CodecChainHasMarkerStorage for S {}

/// What `CodecChainHasMarkerIn<Lent<'a, D>>` asks of the profile `D`: how it holds
/// the lists of `CodecChainHasMarker` and of the codecs it holds, since the lent
/// form borrows every byte string and text from the frame (docs/adr/0077 §7).
#[allow(dead_code)]
pub trait CodecChainHasMarkerLentStorage: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecChainHasMarkerExtensionsField> + ::sce_forge_runtime::codec::HoldsList<CodecChainHasMarkerSlicesField> + super::codec_zenoh_ext_entry::CodecZenohExtEntryLentStorage + super::codec_chain_has_marker_slice::CodecChainHasMarkerSliceLentStorage {}

impl<D: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecChainHasMarkerExtensionsField> + ::sce_forge_runtime::codec::HoldsList<CodecChainHasMarkerSlicesField> + super::codec_zenoh_ext_entry::CodecZenohExtEntryLentStorage + super::codec_chain_has_marker_slice::CodecChainHasMarkerSliceLentStorage> CodecChainHasMarkerLentStorage for D {}

/// What a decode of a frame of the lifetime `'f` asks of a storage profile
/// beside CodecChainHasMarkerStorage: how it stores each field of that frame.
/// Where the build reads the value by its table, the profile also states
/// itself (CodecChainHasMarkerStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecChainHasMarkerFrom<'f>: CodecChainHasMarkerStorage + ::sce_forge_runtime::codec::StoresBytes<'f, CodecChainHasMarkerPayloadField> + super::codec_zenoh_ext_entry::CodecZenohExtEntryFrom<'f> + super::codec_chain_has_marker_slice::CodecChainHasMarkerSliceFrom<'f> {
    /// Read a `CodecChainHasMarkerIn` through `cursor` in the form the build
    /// gives it: by its table, or by its printed body.
    #[doc(hidden)]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecChainHasMarkerIn<Self>
    where
        Self: Sized;

    /// [`Self::read_by_form`] into `out`, which the read writes over.
    #[doc(hidden)]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecChainHasMarkerIn<Self>)
    where
        Self: Sized;
}

impl<'f, S: CodecChainHasMarkerStorage + ::sce_forge_runtime::codec::StoresBytes<'f, CodecChainHasMarkerPayloadField> + super::codec_zenoh_ext_entry::CodecZenohExtEntryFrom<'f> + super::codec_chain_has_marker_slice::CodecChainHasMarkerSliceFrom<'f>> CodecChainHasMarkerFrom<'f> for S {
    #[inline]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecChainHasMarkerIn<S> {
        CodecChainHasMarkerIn::<S>::read(cursor)
    }

    #[inline]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecChainHasMarkerIn<S>) {
        CodecChainHasMarkerIn::<S>::read_into(cursor, out);
    }
}

/// What a table of `CodecChainHasMarkerIn`, or of a codec it holds, asks of a
/// storage profile beside CodecChainHasMarkerStorage: that the profile and the
/// container of each field state their layouts (docs/adr/0180, D2). The impls
/// that read and write a value by its table ask it, and no public signature
/// does; the profile holds every codec its build keeps printed without it.
#[allow(dead_code)]
pub trait CodecChainHasMarkerStated: CodecChainHasMarkerStorage + ::sce_forge_runtime::table::StatedProfile + ::sce_forge_runtime::table::StatesList<CodecChainHasMarkerExtensionsField> + ::sce_forge_runtime::table::StatesBytes<CodecChainHasMarkerPayloadField> + ::sce_forge_runtime::table::StatesList<CodecChainHasMarkerSlicesField> + super::codec_zenoh_ext_entry::CodecZenohExtEntryStated + super::codec_chain_has_marker_slice::CodecChainHasMarkerSliceStated {}

impl<S: CodecChainHasMarkerStorage + ::sce_forge_runtime::table::StatedProfile + ::sce_forge_runtime::table::StatesList<CodecChainHasMarkerExtensionsField> + ::sce_forge_runtime::table::StatesBytes<CodecChainHasMarkerPayloadField> + ::sce_forge_runtime::table::StatesList<CodecChainHasMarkerSlicesField> + super::codec_zenoh_ext_entry::CodecZenohExtEntryStated + super::codec_chain_has_marker_slice::CodecChainHasMarkerSliceStated> CodecChainHasMarkerStated for S {}

/// What an encode of `CodecChainHasMarkerIn` asks of a storage profile beside
/// CodecChainHasMarkerStorage: that each codec it holds is written at the profile
/// too, and where the build writes the value by its table, that the profile
/// states itself (CodecChainHasMarkerStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecChainHasMarkerWrite: CodecChainHasMarkerStorage + super::codec_zenoh_ext_entry::CodecZenohExtEntryWrite + super::codec_chain_has_marker_slice::CodecChainHasMarkerSliceWrite {
    /// Write `value` into `w` in the form the build gives it: by its table,
    /// or by its printed body, with the flags a parent sets where the codec
    /// has any (docs/adr/0180, D5).
    #[doc(hidden)]
    fn write_by_form<K: SceSink>(value: &CodecChainHasMarkerIn<Self>, w: &mut K) -> Result<(), K::Error>
    where
        Self: Sized;
}

impl<S: CodecChainHasMarkerStorage + super::codec_zenoh_ext_entry::CodecZenohExtEntryWrite + super::codec_chain_has_marker_slice::CodecChainHasMarkerSliceWrite> CodecChainHasMarkerWrite for S {
    #[inline]
    fn write_by_form<K: SceSink>(value: &CodecChainHasMarkerIn<S>, w: &mut K) -> Result<(), K::Error> {
        CodecChainHasMarkerWire::write_printed(value, w)
    }
}
/// The group `CodecChainHasMarkerExtensionsHas0x12` as `CodecChainHasMarkerOwned` holds it, in the storage
/// profile `S`.
#[allow(dead_code)]
pub type CodecChainHasMarkerExtensionsHas0x12Owned<S> = CodecChainHasMarkerExtensionsHas0x12<<S as ::sce_forge_runtime::codec::HoldsList<CodecChainHasMarkerExtensionsField>>::List<CodecZenohExtEntryOwned<S>>, ::sce_forge_runtime::codec::Bounded<<S as ::sce_forge_runtime::codec::HoldsList<CodecChainHasMarkerSlicesField>>::List<CodecChainHasMarkerSliceOwned<S>>, 4>, ::sce_forge_runtime::codec::Bounded<<S as ::sce_forge_runtime::codec::HoldsBytes<CodecChainHasMarkerPayloadField>>::Bytes, 256>>;

// `CodecChainHasMarkerIn<S>` is the one value this codec has, at the storage
// profile `S` (docs/adr/0077 §7). `CodecChainHasMarker<'a>` is it on `Lent`, which
// borrows bytes and text from the frame, and `CodecChainHasMarkerOwned<S>` names it
// at a profile that holds them.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
pub struct CodecChainHasMarkerIn<S: CodecChainHasMarkerStorage> {
    pub header: u8,
    pub extensions_has_0x12: CodecChainHasMarkerExtensionsHas0x12Owned<S>,
    pub payload_len: ::sce_forge_runtime::codec::Maybe<u64>,
    pub slice_count: ::sce_forge_runtime::codec::Maybe<u32>,
}

/// The eager form: bytes and text borrowed from the frame, lists held inline.
#[allow(dead_code)]
pub type CodecChainHasMarker<'a> = CodecChainHasMarkerIn<::sce_forge_runtime::codec::Lent<'a>>;

/// The value at a profile that holds its bytes and text.
#[allow(dead_code)]
pub type CodecChainHasMarkerOwned<S = ::sce_forge_runtime::codec::DefaultStorage> = CodecChainHasMarkerIn<S>;

impl<S: CodecChainHasMarkerStorage> Default for CodecChainHasMarkerIn<S> {
    fn default() -> Self {
        Self {
            header: Default::default(),
            extensions_has_0x12: Default::default(),
            payload_len: Default::default(),
            slice_count: Default::default(),
        }
    }
}

// `CodecChainHasMarker` is not a table of its value's layout (docs/adr/0180, D1):
// a gate decides a group of its fields, which no table states, so every build reads and writes it by its printed body.

/// How the chain `extensions` is read (docs/adr/0136): where it ends, and
/// how each entry is read, what it carries to the next and the kinds the
/// gates ask of it, each a part of this type, so the runtime's read of the
/// chain calls each by name.
#[allow(dead_code)]
pub struct CodecChainHasMarkerExtensionsChain;

impl ::sce_forge_runtime::codec::ChainEnds for CodecChainHasMarkerExtensionsChain {
    const END: ::sce_forge_runtime::codec::ChainEnd = ::sce_forge_runtime::codec::ChainEnd::Flag;
    const DEPTH: Option<u32> = Some(4);
}

impl<'f, S: CodecChainHasMarkerFrom<'f>> ::sce_forge_runtime::codec::ChainRule<'f, CodecZenohExtEntryOwned<S>, 0> for CodecChainHasMarkerExtensionsChain {
    type Kinds = Self;

    #[inline]
    fn read(_r: &mut SceReader<'f>, _a: &[u8; 0]) -> CodecZenohExtEntryOwned<S> {
        CodecZenohExtEntryOwned::<S>::read(_r)
    }

    fn follows(_e: &CodecZenohExtEntryOwned<S>) -> bool {
        _e.z()
    }
}

impl<S: CodecChainHasMarkerStorage> ::sce_forge_runtime::codec::EntryKinds<CodecZenohExtEntryOwned<S>> for CodecChainHasMarkerExtensionsChain {
    const COUNT: usize = 1;

    fn is(_e: &CodecZenohExtEntryOwned<S>, kind: usize) -> bool {
        match kind {
            0 => (u64::from(_e.header) & 127u64) == 18u64,
            _ => false,
        }
    }
}

#[allow(dead_code)]
impl<S: CodecChainHasMarkerStorage> CodecChainHasMarkerIn<S> {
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
    pub fn decode<'f>(cursor: &mut SceCursor<'f>) -> Result<Self, CodecError> where S: CodecChainHasMarkerFrom<'f> {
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
    pub fn decode_into<'f>(cursor: &mut SceCursor<'f>, _out: &mut Self) -> Result<(), CodecError> where S: CodecChainHasMarkerFrom<'f> {
        cursor.read_frame(|cursor| Self::read_into(cursor, _out))
    }

    /// Read the frame through `cursor`, the frame's reader, into `_out`: every
    /// read total, each refusal recorded in the reader and the first of them
    /// the frame's verdict, which the reader says once the frame is read
    /// (docs/adr/0128). A codec that embeds or dispatches to this one reads it
    /// through its own reader, so one frame has one verdict, and through this
    /// one function, out of line where the set reads it from two sites or more
    /// so that no site holds a copy (docs/adr/0136, docs/adr/0137).
    pub fn read_into<'f>(cursor: &mut SceReader<'f>, _out: &mut Self) where S: CodecChainHasMarkerFrom<'f> {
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
        // The arm is installed before its chain is read, and the chain read
        // where the arm holds it; a chain of other kinds is read again into
        // the arm they name. Past what the profile holds the chain keeps an
        // entry of each kind it read while it has room for one of each, and
        // the decode reads on (docs/adr/0077 §7).
        let _extensions_at = cursor.mark();
        let mut _has_extensions_18 = false;
        let mut _extensions_first = true;
        loop {
            let mut _found_extensions = [false; 1];
            let mut _extensions_fill = |_vec: &mut <S as ::sce_forge_runtime::codec::HoldsList<CodecChainHasMarkerExtensionsField>>::List<CodecZenohExtEntryOwned<S>>| -> Result<(), CodecError> {
                ::sce_forge_runtime::codec::read_chain_into::<CodecChainHasMarkerExtensionsChain, _, 0>(cursor, _vec, [], &mut _found_extensions)
            };
            let (_extensions_settled, _extensions_full) = if (header & 0x80u8) != 0 {
                if _has_extensions_18 { { let _read = ::sce_forge_runtime::codec::decode_placed_in(&mut _out.extensions_has_0x12, |_c| CodecChainHasMarkerExtensionsHas0x12::Has0x12 { extensions: _c, slices: Default::default() }, |_g| match _g { CodecChainHasMarkerExtensionsHas0x12::Has0x12 { extensions: _c, .. } => Some(_c), _ => None }, &mut _extensions_fill); cursor.settle(_read) } } else { { let _read = ::sce_forge_runtime::codec::decode_chain_in(&mut _out.extensions_has_0x12, |_c| CodecChainHasMarkerExtensionsHas0x12::NotHas0x12 { extensions: Some(_c), payload: Default::default() }, |_g| match _g { CodecChainHasMarkerExtensionsHas0x12::NotHas0x12 { extensions: Some(_c), .. } => Some(_c), _ => None }, &mut _extensions_fill); cursor.settle(_read) } }
            } else {
                if _has_extensions_18 { cursor.fail(CodecError::PresentIfMismatch) } else { _out.extensions_has_0x12 = CodecChainHasMarkerExtensionsHas0x12::NotHas0x12 { extensions: None, payload: Default::default() } }
                (true, false)
            };
            _has_extensions_18 = _found_extensions[0];
            if _extensions_settled || cursor.failed() {
                if _extensions_full {
                    cursor.note_capacity();
                }
                break;
            }
            if !_extensions_first {
                // Read again into the arm its kinds name, the chain holds them
                // all unless it had no room for one of each: the value cannot
                // hold the arm the frame names.
                if _extensions_full {
                    cursor.fail(CodecError::CapacityExceeded);
                    break;
                }
                cursor.fail(CodecError::PresentIfMismatch);
                break;
            }
            _extensions_first = false;
            cursor.rewind(_extensions_at);
        }
        let payload_len = if !_has_extensions_18 {
            let _v = cursor.read_vle_u64();
            Some(_v)
        } else {
            None
        };
        let payload = if let Some(_len) = payload_len {
            if _len > 256 {
                cursor.fail(CodecError::LengthOutOfRange);
            }
            let _n = _len as usize;
            Some(cursor.take_slice(_n))
        } else {
            None
        };
        let payload = cursor.settle(payload.map(|_v| ::sce_forge_runtime::codec::Bounded::new(::sce_forge_runtime::codec::FrameBytes::new(_v)).ok_or(CodecError::LengthOutOfRange)).transpose());
        let payload = cursor.hold(payload.map(|_v| _v.store::<S, CodecChainHasMarkerPayloadField>()).transpose());
        let slice_count = if _has_extensions_18 {
            let _v = cursor.read_vle_u32();
            Some(_v)
        } else {
            None
        };
        if let CodecChainHasMarkerExtensionsHas0x12::Has0x12 { slices: _p, .. } = &mut _out.extensions_has_0x12 {
            if let Some(_n) = slice_count {
            if _n > 4 {
                cursor.fail(CodecError::TooManyElements);
            }
            cursor.hold_with(|cursor| _p.refill(|_vec| {
                let mut _full = false;
                for _ in 0.._n {
                    if cursor.failed() { break; }
                    let _entry = CodecChainHasMarkerSliceOwned::<S>::read(cursor);
                    ::sce_forge_runtime::codec::push_keeping::<_, ::sce_forge_runtime::codec::NoKinds>(_vec, _entry, &mut _full);
                }
                if _full {
                    return Err(CodecError::CapacityExceeded);
                }
                Ok(())
            }));
        } else {
            cursor.fail(CodecError::PresentIfMismatch);
        }
        }
        _out.header = header;
        if let CodecChainHasMarkerExtensionsHas0x12::NotHas0x12 { payload: _p_payload, .. } = &mut _out.extensions_has_0x12 {
            *_p_payload = payload.unwrap_or_default();
        }
        _out.payload_len = payload_len.into();
        _out.slice_count = slice_count.into();

    }

    /// [`Self::read_into`] of a value of its own: a list's entry, which the
    /// list then holds.
    pub fn read<'f>(cursor: &mut SceReader<'f>) -> Self where S: CodecChainHasMarkerFrom<'f> {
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
    pub fn kind(&self) -> u8 {
        self.header & 0x1F
    }

    pub fn set_kind(&mut self, v: u8) {
        self.header = (self.header & !0x1F) | (v & 0x1F);
    }

    pub fn e(&self) -> bool {
        (self.header & 0x80) != 0
    }

    pub fn set_e(&mut self, v: bool) {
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
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> where S: CodecChainHasMarkerWrite {
        CodecChainHasMarkerWire::encode_form(self, w)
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
        pub fn encode_to_vec(&self) -> Vec<u8> where S: CodecChainHasMarkerWrite {
            let mut _sce_v: Vec<u8> = Vec::new();
            let Ok(()) = self.encode(&mut VecSink::new(&mut _sce_v));
            _sce_v
        }
    }
}

/// The fields `extensions.has(0x12)` decide (docs/adr/0065 §6 R4b, R4c): a value holds the
/// ones of one arm, and `CodecChainHasMarker` derives the gates from which.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CodecChainHasMarkerExtensionsHas0x12<Extensions, Slices, Payload> {
    /// While `extensions.has(0x12)` holds.
    Has0x12 {
        /// The `extensions` field.
        extensions: ::sce_forge_runtime::codec::Placed<Extensions, CodecChainHasMarkerExtensionsHas0x12Key, 4>,
        /// The `slices` field.
        slices: Slices,
    },
    /// While `extensions.has(0x12)` does not hold.
    NotHas0x12 {
        /// The `extensions` field.
        extensions: Option<::sce_forge_runtime::codec::Chain<Extensions, (), (CodecChainHasMarkerExtensionsHas0x12Key,), 4, 1>>,
        /// The `payload` field.
        payload: Payload,
    },
}

impl<Extensions: Default, Slices: Default, Payload: Default> Default for CodecChainHasMarkerExtensionsHas0x12<Extensions, Slices, Payload> {
    /// The arm held while `extensions.has(0x12)` does not hold, each field at its type's default.
    fn default() -> Self {
        Self::NotHas0x12 { extensions: Default::default(), payload: Default::default(), }
    }
}

/// The kind of entry `extensions.has(0x12)` names: an entry whose identifier is
/// 0x12, which is all of its value (docs/adr/0065 §6 R6a).
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecChainHasMarkerExtensionsHas0x12Key;

impl<E: super::codec_zenoh_ext_entry::CodecZenohExtEntryForm> ::sce_forge_runtime::codec::Key<E> for CodecChainHasMarkerExtensionsHas0x12Key {
    fn matches(entry: &E) -> bool {
        (u64::from(super::codec_zenoh_ext_entry::CodecZenohExtEntryEnvelopeForm::header(entry)) & 0x7F) == 18u64
    }
}

impl ::sce_forge_runtime::codec::NotedKey for CodecChainHasMarkerExtensionsHas0x12Key {
    const AT: usize = 0;
}

#[allow(dead_code)]
impl CodecChainHasMarkerExtensionsHas0x12Key {
    /// The entry of the kind: its identifier, and nothing else to say.
    pub fn named() -> super::codec_zenoh_ext_entry::CodecZenohExtEntry<'static> {
        super::codec_zenoh_ext_entry::CodecZenohExtEntry { header: 0x12, body: super::codec_zenoh_ext_entry::CodecZenohExtEntryVariant::CodecZenohExtUnit(Default::default()) }
    }
}

// ── Form (docs/adr/0180, D5) ─────────────────────────────────────────
/// The forms of `CodecChainHasMarker` its printed body writes, each read through these
/// accessors and written by the form the build gives the codec. A length,
/// a count or the flag a gated field is announced by is not among them;
/// the encode computes those from what is.
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecChainHasMarkerSource`], by filling the
/// parts ([`CodecChainHasMarkerParts::of`]).
#[doc(hidden)]
pub trait CodecChainHasMarkerForm: ::sce_forge_runtime::__private::Form {
    /// The `header` field.
    fn header(&self) -> u8;
    /// The fields `extensions.has(0x12)` decides, held together (docs/adr/0065 §6 R4).
    fn extensions_has_0x12(&self) -> CodecChainHasMarkerExtensionsHas0x12<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_zenoh_ext_entry::CodecZenohExtEntryForm> + Clone, 4>, ::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_chain_has_marker_slice::CodecChainHasMarkerSliceForm> + Clone, 4>, ::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::ByteRun, 256>>;

    /// Write the value into `w` by the form the build gives the codec: its
    /// printed body, or its table. A parent writes a value it holds
    /// through this, whatever form the value is in.
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error>;
}

impl<T: CodecChainHasMarkerForm + ?Sized> CodecChainHasMarkerForm for &T {
    fn header(&self) -> u8 {
        (**self).header()
    }
    fn extensions_has_0x12(&self) -> CodecChainHasMarkerExtensionsHas0x12<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_zenoh_ext_entry::CodecZenohExtEntryForm> + Clone, 4>, ::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_chain_has_marker_slice::CodecChainHasMarkerSliceForm> + Clone, 4>, ::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::ByteRun, 256>> {
        (**self).extensions_has_0x12()
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        (**self).write_form(w)
    }
}

// ── Source (ADR 0058) ────────────────────────────────────────────────
/// What a value of `CodecChainHasMarker` says: its presented fields, each in the type
/// its parts hold it in.
/// A consumer's type implements it, and its value reaches the encode through
/// the parts it fills ([`CodecChainHasMarkerParts::of`]), the one way in. A length, a count or
/// the flag a gated field is announced by is not among them; the encode
/// computes those from what is.
pub trait CodecChainHasMarkerSource {
    /// The `header` field.
    fn header(&self) -> u8;
    /// The fields `extensions.has(0x12)` decides, held together (docs/adr/0065 §6 R4).
    fn extensions_has_0x12(&self) -> CodecChainHasMarkerExtensionsHas0x12Parts<'_>;
}

/// The group `CodecChainHasMarkerExtensionsHas0x12` as `CodecChainHasMarkerParts` holds it.
#[allow(dead_code)]
pub type CodecChainHasMarkerExtensionsHas0x12Parts<'a> = CodecChainHasMarkerExtensionsHas0x12<&'a [super::codec_zenoh_ext_entry::CodecZenohExtEntryParts<'a>], ::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameSlice<'a, super::codec_chain_has_marker_slice::CodecChainHasMarkerSliceParts<'a>>, 4>, ::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameRun<'a>, 256>>;

/// A value of `CodecChainHasMarker` held in the types a caller already has, which the
/// encode alone reads (docs/adr/0180, D5): each list a slice of its
/// entries' parts within its bound, each body its own parts in place and
/// each byte string a run of slices. A consumer's value is read into it
/// by [`Self::of`], the one way it reaches the encode.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecChainHasMarkerParts<'a> {
    /// The `header` field.
    pub header: u8,
    /// The fields `extensions.has(0x12)` decides, held together (docs/adr/0065 §6 R4).
    pub extensions_has_0x12: CodecChainHasMarkerExtensionsHas0x12Parts<'a>,
}

impl<'a> ::sce_forge_runtime::__private::Form for CodecChainHasMarkerParts<'a> {}

impl<'a> CodecChainHasMarkerForm for CodecChainHasMarkerParts<'a> {
    fn extensions_has_0x12(&self) -> CodecChainHasMarkerExtensionsHas0x12<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_zenoh_ext_entry::CodecZenohExtEntryForm> + Clone, 4>, ::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_chain_has_marker_slice::CodecChainHasMarkerSliceForm> + Clone, 4>, ::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::ByteRun, 256>> {
        match &self.extensions_has_0x12 {
            CodecChainHasMarkerExtensionsHas0x12::Has0x12 { extensions, slices } => CodecChainHasMarkerExtensionsHas0x12::Has0x12 { extensions: extensions.iter(), slices: slices.iter() },
            CodecChainHasMarkerExtensionsHas0x12::NotHas0x12 { extensions, payload } => CodecChainHasMarkerExtensionsHas0x12::NotHas0x12 { extensions: extensions.as_ref().map(|_e| _e.iter()), payload: *payload },
        }
    }
    fn header(&self) -> u8 {
        self.header
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecChainHasMarkerWire::write_printed(self, w)
    }
}

#[allow(dead_code)]
impl<'a> CodecChainHasMarkerParts<'a> {
    /// The parts of what `src` says, each accessor of [`CodecChainHasMarkerSource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecChainHasMarkerSource + ?Sized>(src: &'a S) -> Self {
        Self {
            header: src.header(),
            extensions_has_0x12: src.extensions_has_0x12(),
        }
    }

    /// Encode the parts into the caller-owned sink: the bytes the codec's
    /// `encode` writes for the value they hold, by the form the build gives
    /// the codec.
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecChainHasMarkerWire::encode_form(self, w)
    }
}

impl<S: CodecChainHasMarkerWrite> ::sce_forge_runtime::__private::Form for CodecChainHasMarkerOwned<S> {}

impl<S: CodecChainHasMarkerWrite> CodecChainHasMarkerForm for CodecChainHasMarkerOwned<S> {
    fn extensions_has_0x12(&self) -> CodecChainHasMarkerExtensionsHas0x12<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_zenoh_ext_entry::CodecZenohExtEntryForm> + Clone, 4>, ::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_chain_has_marker_slice::CodecChainHasMarkerSliceForm> + Clone, 4>, ::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::ByteRun, 256>> {
        match &self.extensions_has_0x12 {
            CodecChainHasMarkerExtensionsHas0x12::Has0x12 { extensions, slices } => CodecChainHasMarkerExtensionsHas0x12::Has0x12 { extensions: extensions.list_iter(), slices: slices.list_iter() },
            CodecChainHasMarkerExtensionsHas0x12::NotHas0x12 { extensions, payload } => CodecChainHasMarkerExtensionsHas0x12::NotHas0x12 { extensions: extensions.as_ref().map(|_e| _e.list_iter()), payload: payload.as_bytes() },
        }
    }
    fn header(&self) -> u8 {
        self.header
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecChainHasMarkerWire::write_printed(self, w)
    }
}

/// The codec `CodecChainHasMarker` itself: what writes a form of its value (its value,
/// its view or its parts, [`CodecChainHasMarkerParts`]), holding no value and naming no
/// storage profile. A parent and every form write through it, so a
/// profile that cannot hold some field is never asked for here
/// (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecChainHasMarkerWire;

#[allow(dead_code)]
impl CodecChainHasMarkerWire {
    /// Encode the value `src` holds into the caller-owned sink: the bytes
    /// `CodecChainHasMarker::encode` writes for it. A length, a count or a gate flag is
    /// computed from what
    /// `src` holds. Every value `src` can hold has a frame, so the
    /// only error is the sink's (docs/adr/0065).
    pub fn encode_form<S: CodecChainHasMarkerForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed(src, w)
    }

    /// [`Self::encode_form`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_printed<S: CodecChainHasMarkerForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        let (_m_extensions, _m_slices, _m_payload) = match src.extensions_has_0x12() {
            CodecChainHasMarkerExtensionsHas0x12::Has0x12 { extensions, slices } => (Some(extensions.slots()), Some(slices), None),
            CodecChainHasMarkerExtensionsHas0x12::NotHas0x12 { extensions, payload } => (extensions.map(|_e| _e.slots()), None, Some(payload)),
        };
        let _k_extensions: usize = _m_extensions.clone().map_or(0, |_l| _l.len());
        let _k_slices: usize = _m_slices.clone().map_or(0, |_l| _l.len());
        let _p_header_e_0: bool = _m_extensions.clone().is_some();
        let _n_d_payload_len_0: usize = match _m_payload {
            Some(_v) => _v.len(),
            None => 0,
        };
        let _f_d_payload_len: Option<usize> = if _m_payload.is_some() { Some(_n_d_payload_len_0) } else { None };
        let _d_payload_len: u64 = ::sce_forge_runtime::codec::widen_usize(_f_d_payload_len.unwrap_or(0));
        let _f_d_slice_count: Option<usize> = if _m_slices.clone().is_some() { Some(_k_slices) } else { None };
        let _d_slice_count: u32 = _f_d_slice_count.unwrap_or(0) as u32;
        let _c_header: u8 = (src.header() & !0x80) | (u8::from(_p_header_e_0) << 7);
        w.write_u8(_c_header)?;
        if let Some(_v) = _m_extensions.clone() {
            for (_i, _s) in _v.enumerate() {
                match _s {
                    ::sce_forge_runtime::codec::Slot::Entry(_e) => {
                        super::codec_zenoh_ext_entry::CodecZenohExtEntryForm::write_form_in(&_e, w, &super::codec_zenoh_ext_entry::CodecZenohExtEntryOverrides::header_z(_i + 1 < _k_extensions))?;
                    }
                    ::sce_forge_runtime::codec::Slot::Named => {
                        super::codec_zenoh_ext_entry::CodecZenohExtEntryForm::write_form_in(&CodecChainHasMarkerExtensionsHas0x12Key::named(), w, &super::codec_zenoh_ext_entry::CodecZenohExtEntryOverrides::header_z(_i + 1 < _k_extensions))?;
                    }
                }
            }
        }
        if !matches!(src.extensions_has_0x12(), CodecChainHasMarkerExtensionsHas0x12::Has0x12 { .. }) {
            w.write_vle_u64(_d_payload_len)?;
        }
        if let Some(_v) = _m_payload {
            _v.write_to(w)?;
        }
        if matches!(src.extensions_has_0x12(), CodecChainHasMarkerExtensionsHas0x12::Has0x12 { .. }) {
            w.write_vle_u32(_d_slice_count)?;
        }
        if let Some(_v) = _m_slices.clone() {
            for _e in _v {
                super::codec_chain_has_marker_slice::CodecChainHasMarkerSliceForm::write_form(&_e, w)?;
            }
        }
        Ok(())
    }

    /// The bytes [`Self::encode_form`] writes for `src`, found without
    /// writing them: the sum of the widths of its fields, each codec it
    /// holds by its own `size_of` (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    pub fn size_of<S: CodecChainHasMarkerForm + ?Sized>(src: &S) -> usize {
        let mut _n: usize = 0;
        let (_m_extensions, _m_slices, _m_payload) = match src.extensions_has_0x12() {
            CodecChainHasMarkerExtensionsHas0x12::Has0x12 { extensions, slices } => (Some(extensions.slots()), Some(slices), None),
            CodecChainHasMarkerExtensionsHas0x12::NotHas0x12 { extensions, payload } => (extensions.map(|_e| _e.slots()), None, Some(payload)),
        };
        let _k_extensions: usize = _m_extensions.clone().map_or(0, |_l| _l.len());
        let _k_slices: usize = _m_slices.clone().map_or(0, |_l| _l.len());
        let _p_header_e_0: bool = _m_extensions.clone().is_some();
        let _n_d_payload_len_0: usize = match _m_payload {
            Some(_v) => _v.len(),
            None => 0,
        };
        let _f_d_payload_len: Option<usize> = if _m_payload.is_some() { Some(_n_d_payload_len_0) } else { None };
        let _d_payload_len: u64 = ::sce_forge_runtime::codec::widen_usize(_f_d_payload_len.unwrap_or(0));
        let _f_d_slice_count: Option<usize> = if _m_slices.clone().is_some() { Some(_k_slices) } else { None };
        let _d_slice_count: u32 = _f_d_slice_count.unwrap_or(0) as u32;
        let _c_header: u8 = (src.header() & !0x80) | (u8::from(_p_header_e_0) << 7);
        _n += 1;
        if let Some(_v) = _m_extensions.clone() {
            for (_i, _s) in _v.enumerate() {
                match _s {
                    ::sce_forge_runtime::codec::Slot::Entry(_e) => {
                        _n += super::codec_zenoh_ext_entry::CodecZenohExtEntryWire::size_of_in(&_e, &super::codec_zenoh_ext_entry::CodecZenohExtEntryOverrides::header_z(_i + 1 < _k_extensions));
                    }
                    ::sce_forge_runtime::codec::Slot::Named => {
                        _n += super::codec_zenoh_ext_entry::CodecZenohExtEntryWire::size_of_in(&CodecChainHasMarkerExtensionsHas0x12Key::named(), &super::codec_zenoh_ext_entry::CodecZenohExtEntryOverrides::header_z(_i + 1 < _k_extensions));
                    }
                }
            }
        }
        if !matches!(src.extensions_has_0x12(), CodecChainHasMarkerExtensionsHas0x12::Has0x12 { .. }) {
            _n += ::sce_forge_runtime::codec::vle_width(_d_payload_len, 64);
        }
        if let Some(_v) = _m_payload {
            _n += _v.len();
        }
        if matches!(src.extensions_has_0x12(), CodecChainHasMarkerExtensionsHas0x12::Has0x12 { .. }) {
            _n += ::sce_forge_runtime::codec::vle_width(u64::from(_d_slice_count), 32);
        }
        if let Some(_v) = _m_slices.clone() {
            for _e in _v {
                _n += super::codec_chain_has_marker_slice::CodecChainHasMarkerSliceWire::size_of(&_e);
            }
        }
        _n
    }
}

impl<S: CodecChainHasMarkerForm + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S> for CodecChainHasMarkerWire {
    type Error<E> = E;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> where CodecError: From<K::Error> {
        <S as CodecChainHasMarkerForm>::write_form(src, w)
    }

    #[inline]
    fn size(src: &S) -> Result<usize, Self::Error<::core::convert::Infallible>> {
        Ok(Self::size_of(src))
    }
}

#[allow(dead_code)]
impl CodecChainHasMarkerWire {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: CodecChainHasMarkerForm + ?Sized>(src: &S) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: CodecChainHasMarkerForm + ?Sized>(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        <S as CodecChainHasMarkerForm>::write_form(src, &mut sink)?;
        Ok(sink.position())
    }
}


// ── Owned projection (storage-parameterised native form) ─────────────
// `CodecChainHasMarker<'a>` above is a zero-copy view borrowing the decode
// buffer. Consumers that persist a decoded value beyond the buffer's
// lifetime — including the self-contained bounded-collection that stores
// elements by value — call `.try_into_owned()` for this lifetime-free
// `CodecChainHasMarkerOwned`. The rkyv-style Archived(borrowed) ↔ native
// (owned) split, both generated from the one SCXML source (SSOT).
//
// The owned form is parameterised by a storage profile rather than fixed at
// build-configuration time: `CodecChainHasMarkerOwned<Heap>` holds growable
// containers with the declared capacities advisory, `CodecChainHasMarkerOwned<Inline>`
// holds every field inline at its declared capacity and never allocates, and
// both exist in the same binary. `CodecChainHasMarkerOwned` alone is the build's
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
// `let v: CodecChainHasMarkerOwned = CodecChainHasMarkerOwned { .. };`
// — because the fields reach the profile through its associated container
// types, which cannot be run backwards to recover the profile from a value.
// Naming it once is also what lets each field's container infer, so no call
// site repeats a capacity. A capacity is not in this file at all except as
// what `Inline` holds: a deployment answers for the same tags from its own.

// The lent value at any profile `D` that holds its lists: what a decode of a
// frame gives where bytes and text borrow it, `CodecChainHasMarker<'a>` being it
// at `Inline` (docs/adr/0077 §7).
#[allow(dead_code)]
impl<'a, D> CodecChainHasMarkerIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecChainHasMarkerLentStorage {
    /// Deep-copy this borrowed zero-copy view into an owned, lifetime-free
    /// [`CodecChainHasMarkerOwned`] held in the given storage profile. Call at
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
    pub fn try_into_owned_in<S: CodecChainHasMarkerFrom<'a>>(self) -> Result<CodecChainHasMarkerOwned<S>, CodecError> {
        Ok(CodecChainHasMarkerOwned {
            header: self.header,
            extensions_has_0x12: match self.extensions_has_0x12 { CodecChainHasMarkerExtensionsHas0x12::Has0x12 { extensions, slices } => CodecChainHasMarkerExtensionsHas0x12::Has0x12 { extensions: ::sce_forge_runtime::codec::try_collect_held(extensions, |_e| _e.try_into_owned_in::<S>())?, slices: ::sce_forge_runtime::codec::try_collect_bounded(slices, |_e| _e.try_into_owned_in::<S>())? }, CodecChainHasMarkerExtensionsHas0x12::NotHas0x12 { extensions, payload } => CodecChainHasMarkerExtensionsHas0x12::NotHas0x12 { extensions: ::sce_forge_runtime::codec::try_collect_optional(extensions, |_e| _e.try_into_owned_in::<S>())?, payload: payload.store::<S, CodecChainHasMarkerPayloadField>()? }, },
            payload_len: self.payload_len,
            slice_count: self.slice_count,
        })
    }

    /// The same projection at the build's default storage profile — growable
    /// where an allocator exists, inline on the heap-free tier.
    pub fn try_into_owned(self) -> Result<CodecChainHasMarkerOwned, CodecError> {
        self.try_into_owned_in()
    }
}

#[allow(dead_code)]
impl<S: CodecChainHasMarkerStorage> CodecChainHasMarkerOwned<S> {
    /// Re-borrow this owned value back into the zero-copy borrowed view —
    /// the inverse of `try_into_owned_in`. `encode` lives only on the
    /// borrowed view (the owned form is read-only), so an owned consumer
    /// reaches it via `try_as_borrowed` then `encode` / `encode_to_vec`.
    /// Each field is projected by reference — a cheap re-borrow, not a copy.
    /// Fallible: a bounded `<sce:repeat>` / `<sce:tlv-chain>` list holding
    /// more than its declared `N` raises `CodecError::TooManyElements` — the
    /// same bound decode enforces. Only a growable profile can hold such a
    /// list; on the inline profile the source is already within bounds.
    pub fn try_as_borrowed(&self) -> Result<CodecChainHasMarkerIn<::sce_forge_runtime::codec::Lent<'_, S>>, CodecError> {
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
    pub fn try_as_borrowed_into<'o>(&'o self, _out: &mut CodecChainHasMarkerIn<::sce_forge_runtime::codec::Lent<'o, S>>) -> Result<(), CodecError> {
        _out.header = self.header;
        match &self.extensions_has_0x12 {
            CodecChainHasMarkerExtensionsHas0x12::Has0x12 { extensions, slices } => {
                let _o_extensions = ::sce_forge_runtime::codec::Placed::new({ let mut _v: <::sce_forge_runtime::codec::Lent<'o, S> as ::sce_forge_runtime::codec::HoldsList<CodecChainHasMarkerExtensionsField>>::List<CodecZenohExtEntryOwned<::sce_forge_runtime::codec::Lent<'o, S>>> = ::sce_forge_runtime::codec::SceList::empty(); ::sce_forge_runtime::codec::try_project_bounded_into(&mut _v, extensions.rest(), |_e| Ok(_e.as_borrowed()))?; _v }, extensions.place()).expect("the projection keeps each entry's identifier");
                let mut _o_slices: ::sce_forge_runtime::codec::Bounded<<::sce_forge_runtime::codec::Lent<'o, S> as ::sce_forge_runtime::codec::HoldsList<CodecChainHasMarkerSlicesField>>::List<CodecChainHasMarkerSliceOwned<::sce_forge_runtime::codec::Lent<'o, S>>>, 4> = Default::default();
                _o_slices.refill(|_d| ::sce_forge_runtime::codec::try_project_bounded_into(_d, slices.inner(), |_e| Ok(_e.as_borrowed())))?;
                _out.extensions_has_0x12 = CodecChainHasMarkerExtensionsHas0x12::Has0x12 { extensions: _o_extensions, slices: _o_slices };
            }
            CodecChainHasMarkerExtensionsHas0x12::NotHas0x12 { extensions, payload } => {
                let _o_extensions = match extensions { Some(_l) => Some(::sce_forge_runtime::codec::Chain::new({ let mut _v: <::sce_forge_runtime::codec::Lent<'o, S> as ::sce_forge_runtime::codec::HoldsList<CodecChainHasMarkerExtensionsField>>::List<CodecZenohExtEntryOwned<::sce_forge_runtime::codec::Lent<'o, S>>> = ::sce_forge_runtime::codec::SceList::empty(); ::sce_forge_runtime::codec::try_project_bounded_into(&mut _v, _l.inner(), |_e| Ok(_e.as_borrowed()))?; _v }).expect("the projection keeps each entry's identifier")), None => None };
                let mut _o_payload: ::sce_forge_runtime::codec::Bounded<<::sce_forge_runtime::codec::Lent<'o, S> as ::sce_forge_runtime::codec::HoldsBytes<CodecChainHasMarkerPayloadField>>::Bytes, 256> = Default::default();
                _o_payload = payload.as_bytes();
                _out.extensions_has_0x12 = CodecChainHasMarkerExtensionsHas0x12::NotHas0x12 { extensions: _o_extensions, payload: _o_payload };
            }
        }
        _out.payload_len = self.payload_len.clone();
        _out.slice_count = self.slice_count.clone();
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
    pub fn transcode_in<D: for<'x> CodecChainHasMarkerFrom<'x>>(&self) -> Result<CodecChainHasMarkerOwned<D>, CodecError> {
        self.try_as_borrowed()?.try_into_owned_in::<D>()
    }
}
