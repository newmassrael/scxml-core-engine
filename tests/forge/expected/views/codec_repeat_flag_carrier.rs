#![doc = "SCE-MAP: codec_repeat_flag_carrier:15 :: _forge_body"]
// SCE-MAP: codec_repeat_flag_carrier:15 :: _forge_body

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

use super::codec_chain_flag_entry::CodecChainFlagEntry;

use sce_forge_runtime::codec::{Bounded, ListView};
use super::codec_chain_flag_entry::CodecChainFlagEntryView;

// pub API: codecs are intended for cross-crate consumption (SCE_FORGE.md
// §6 codec). The kind-agnostic conformance harness only references a
// subset of fixtures, so unused-but-pub fields/methods would otherwise
// trigger dead_code on every codec build.
/// The field `entries` of `CodecRepeatFlagCarrier`, which a storage profile
/// answers for by this type.
#[allow(dead_code)]
pub struct CodecRepeatFlagCarrierEntriesField;

impl ::sce_forge_runtime::codec::HoldsList<CodecRepeatFlagCarrierEntriesField> for ::sce_forge_runtime::codec::Inline {
    type List<T> = ::sce_forge_runtime::codec::BoundedList<T, 4, ::sce_forge_runtime::portable::Inline> where T: Default + ::core::fmt::Debug + Clone + PartialEq;
}


/// What `CodecRepeatFlagCarrierIn` and the codecs it holds ask of a storage profile.
#[allow(dead_code)]
pub trait CodecRepeatFlagCarrierStorage: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecRepeatFlagCarrierEntriesField> {}

impl<S: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecRepeatFlagCarrierEntriesField>> CodecRepeatFlagCarrierStorage for S {}

/// What `CodecRepeatFlagCarrierIn<Lent<'a, D>>` asks of the profile `D`: how it holds
/// the lists of `CodecRepeatFlagCarrier` and of the codecs it holds, since the lent
/// form borrows every byte string and text from the frame (docs/adr/0077 §7).
#[allow(dead_code)]
pub trait CodecRepeatFlagCarrierLentStorage: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecRepeatFlagCarrierEntriesField> {}

impl<D: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecRepeatFlagCarrierEntriesField>> CodecRepeatFlagCarrierLentStorage for D {}

/// What a decode of a frame of the lifetime `'f` asks of a storage profile
/// beside CodecRepeatFlagCarrierStorage: how it stores each field of that frame.
/// Where the build reads the value by its table, the profile also states
/// itself (CodecRepeatFlagCarrierStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecRepeatFlagCarrierFrom<'f>: CodecRepeatFlagCarrierStorage {
    /// Read a `CodecRepeatFlagCarrierIn` through `cursor` in the form the build
    /// gives it: by its table, or by its printed body.
    #[doc(hidden)]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecRepeatFlagCarrierIn<Self>
    where
        Self: Sized;

    /// [`Self::read_by_form`] into `out`, which the read writes over.
    #[doc(hidden)]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecRepeatFlagCarrierIn<Self>)
    where
        Self: Sized;
}

impl<'f, S: CodecRepeatFlagCarrierStorage> CodecRepeatFlagCarrierFrom<'f> for S {
    #[inline]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecRepeatFlagCarrierIn<S> {
        CodecRepeatFlagCarrierIn::<S>::read(cursor)
    }

    #[inline]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecRepeatFlagCarrierIn<S>) {
        CodecRepeatFlagCarrierIn::<S>::read_into(cursor, out);
    }
}

/// What a table of `CodecRepeatFlagCarrierIn`, or of a codec it holds, asks of a
/// storage profile beside CodecRepeatFlagCarrierStorage: that the profile and the
/// container of each field state their layouts (docs/adr/0180, D2). The impls
/// that read and write a value by its table ask it, and no public signature
/// does; the profile holds every codec its build keeps printed without it.
#[allow(dead_code)]
pub trait CodecRepeatFlagCarrierStated: CodecRepeatFlagCarrierStorage + ::sce_forge_runtime::table::StatedProfile + ::sce_forge_runtime::table::StatesList<CodecRepeatFlagCarrierEntriesField> {}

impl<S: CodecRepeatFlagCarrierStorage + ::sce_forge_runtime::table::StatedProfile + ::sce_forge_runtime::table::StatesList<CodecRepeatFlagCarrierEntriesField>> CodecRepeatFlagCarrierStated for S {}

/// What an encode of `CodecRepeatFlagCarrierIn` asks of a storage profile beside
/// CodecRepeatFlagCarrierStorage: that each codec it holds is written at the profile
/// too, and where the build writes the value by its table, that the profile
/// states itself (CodecRepeatFlagCarrierStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecRepeatFlagCarrierWrite: CodecRepeatFlagCarrierStorage {
    /// Write `value` into `w` in the form the build gives it: by its table,
    /// or by its printed body, with the flags a parent sets where the codec
    /// has any (docs/adr/0180, D5).
    #[doc(hidden)]
    fn write_by_form<K: SceSink>(value: &CodecRepeatFlagCarrierIn<Self>, w: &mut K) -> Result<(), K::Error>
    where
        Self: Sized;
}

impl<S: CodecRepeatFlagCarrierStorage> CodecRepeatFlagCarrierWrite for S {
    #[inline]
    fn write_by_form<K: SceSink>(value: &CodecRepeatFlagCarrierIn<S>, w: &mut K) -> Result<(), K::Error> {
        CodecRepeatFlagCarrierWire::write_printed(value, w)
    }
}
// `CodecRepeatFlagCarrierIn<S>` is the one value this codec has, at the storage
// profile `S` (docs/adr/0077 §7). `CodecRepeatFlagCarrier<'a>` is it on `Lent`, which
// borrows bytes and text from the frame, and `CodecRepeatFlagCarrierOwned<S>` names it
// at a profile that holds them.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
pub struct CodecRepeatFlagCarrierIn<S: CodecRepeatFlagCarrierStorage> {
    pub head: u8,
    pub count: u8,
    pub entries: CodecRepeatFlagCarrierEntriesList<S>,
}

/// The eager form: bytes and text borrowed from the frame, lists held inline.
#[allow(dead_code)]
pub type CodecRepeatFlagCarrier<'a> = CodecRepeatFlagCarrierIn<::sce_forge_runtime::codec::Lent<'a>>;

/// The value at a profile that holds its bytes and text.
#[allow(dead_code)]
pub type CodecRepeatFlagCarrierOwned<S = ::sce_forge_runtime::codec::DefaultStorage> = CodecRepeatFlagCarrierIn<S>;

impl<S: CodecRepeatFlagCarrierStorage> Default for CodecRepeatFlagCarrierIn<S> {
    fn default() -> Self {
        Self {
            head: Default::default(),
            count: Default::default(),
            entries: Default::default(),
        }
    }
}

// `CodecRepeatFlagCarrier` is not a table of its value's layout (docs/adr/0180, D1):
// the list `entries` holds its entries to a law, which no table states, so every build reads and writes it by its printed body.

#[allow(dead_code)]
impl<S: CodecRepeatFlagCarrierStorage> CodecRepeatFlagCarrierIn<S> {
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
    pub fn decode<'f>(cursor: &mut SceCursor<'f>) -> Result<Self, CodecError> where S: CodecRepeatFlagCarrierFrom<'f> {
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
    pub fn decode_into<'f>(cursor: &mut SceCursor<'f>, _out: &mut Self) -> Result<(), CodecError> where S: CodecRepeatFlagCarrierFrom<'f> {
        cursor.read_frame(|cursor| Self::read_into(cursor, _out))
    }

    /// Read the frame through `cursor`, the frame's reader, into `_out`: every
    /// read total, each refusal recorded in the reader and the first of them
    /// the frame's verdict, which the reader says once the frame is read
    /// (docs/adr/0128). A codec that embeds or dispatches to this one reads it
    /// through its own reader, so one frame has one verdict, and through this
    /// one function, out of line where the set reads it from two sites or more
    /// so that no site holds a copy (docs/adr/0136, docs/adr/0137).
    pub fn read_into<'f>(cursor: &mut SceReader<'f>, _out: &mut Self) where S: CodecRepeatFlagCarrierFrom<'f> {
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
        let head = {
            let raw = cursor.take_array::<1>();
            raw[0]
        };
        let count = {
            let raw = cursor.take_array::<1>();
            raw[0]
        };
        if count > 4 {
                cursor.fail(CodecError::TooManyElements);
            }
            cursor.hold_with(|cursor| _out.entries.refill_from((head & 0x1) != 0, |_vec| {
            let mut _full = false;
            for _ in 0..count {
                if cursor.failed() { break; }
                let _entry = CodecChainFlagEntry::read(cursor, head & 0x1);
                ::sce_forge_runtime::codec::push_keeping::<_, ::sce_forge_runtime::codec::NoKinds>(_vec, _entry, &mut _full);
            }
            if _full {
                return Err(CodecError::CapacityExceeded);
            }
            Ok(())
        }));
        _out.head = head;
        _out.count = count;

    }

    /// [`Self::read_into`] of a value of its own: a list's entry, which the
    /// list then holds.
    pub fn read<'f>(cursor: &mut SceReader<'f>) -> Self where S: CodecRepeatFlagCarrierFrom<'f> {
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
    pub fn w(&self) -> bool {
        (self.head & 0x01) != 0
    }

    pub fn set_w(&mut self, v: bool) {
        if v {
            self.head |= 0x01;
        } else {
            self.head &= !0x01;
        }
    }

    /// The largest frame of this codec: no value encodes to more bytes.
    /// What `encode_to_vec` reserves, and the size of a caller-owned
    /// `SliceSink` that holds every frame.
    pub const MAX_ENCODED_BYTES: usize = 18;

    /// Encode `self` into the caller-owned sink. Every value has a frame
    /// (docs/adr/0065), so the only error is the sink's own:
    /// `CodecError::BufferOverflow` from a bounded sink when the destination
    /// has insufficient remaining capacity, and none from a sink that cannot
    /// refuse (`VecSink`, `CountSink`).
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> where S: CodecRepeatFlagCarrierWrite {
        CodecRepeatFlagCarrierWire::encode_form(self, w)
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
        pub fn encode_to_vec(&self) -> Vec<u8> where S: CodecRepeatFlagCarrierWrite {
            let mut _sce_v: Vec<u8> = Vec::with_capacity(Self::MAX_ENCODED_BYTES);
            let Ok(()) = self.encode(&mut VecSink::new(&mut _sce_v));
            _sce_v
        }
    }
}

/// The law the entries of `entries` follow in the inputs they say, which
/// the list holds them to (docs/adr/0065 §6 R8).
#[allow(dead_code)]
pub type CodecRepeatFlagCarrierEntriesLaw = ::sce_forge_runtime::codec::Uniform<CodecRepeatFlagCarrierEntriesWide>;

/// The list `entries` at the storage profile `S`, held to its law
/// (docs/adr/0065 §6 R8).
#[allow(dead_code)]
pub type CodecRepeatFlagCarrierEntriesList<S> = ::sce_forge_runtime::codec::Lawful<::sce_forge_runtime::codec::Bounded<<S as ::sce_forge_runtime::codec::HoldsList<CodecRepeatFlagCarrierEntriesField>>::List<CodecChainFlagEntry>, 4>, CodecRepeatFlagCarrierEntriesLaw>;

/// The input `wide` each entry of `entries` says, which the list hands
/// every entry as `head.W` and holds to its law (docs/adr/0065 §6 R8).
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecRepeatFlagCarrierEntriesWide;

impl<E: super::codec_chain_flag_entry::CodecChainFlagEntryForm + ?Sized> ::sce_forge_runtime::codec::Says<E> for CodecRepeatFlagCarrierEntriesWide {
    fn says(entry: &E) -> Option<bool> {
        Some(super::codec_chain_flag_entry::CodecChainFlagEntryWire::input_wide(entry))
    }
}

// ── Form (docs/adr/0180, D5) ─────────────────────────────────────────
/// The forms of `CodecRepeatFlagCarrier` its printed body writes, each read through these
/// accessors and written by the form the build gives the codec. A length,
/// a count or the flag a gated field is announced by is not among them;
/// the encode computes those from what is.
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecRepeatFlagCarrierSource`], by filling the
/// parts ([`CodecRepeatFlagCarrierParts::of`]).
#[doc(hidden)]
pub trait CodecRepeatFlagCarrierForm: ::sce_forge_runtime::__private::Form {
    /// The `head` field.
    fn head(&self) -> u8;
    /// The `entries` field.
    fn entries(&self) -> ::sce_forge_runtime::codec::Lawful<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_chain_flag_entry::CodecChainFlagEntryForm> + Clone, 4>, CodecRepeatFlagCarrierEntriesLaw>;

    /// Write the value into `w` by the form the build gives the codec: its
    /// printed body, or its table. A parent writes a value it holds
    /// through this, whatever form the value is in.
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error>;
}

impl<T: CodecRepeatFlagCarrierForm + ?Sized> CodecRepeatFlagCarrierForm for &T {
    fn head(&self) -> u8 {
        (**self).head()
    }
    fn entries(&self) -> ::sce_forge_runtime::codec::Lawful<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_chain_flag_entry::CodecChainFlagEntryForm> + Clone, 4>, CodecRepeatFlagCarrierEntriesLaw> {
        (**self).entries()
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        (**self).write_form(w)
    }
}

// ── Source (ADR 0058) ────────────────────────────────────────────────
/// What a value of `CodecRepeatFlagCarrier` says: its presented fields, each in the type
/// its parts hold it in.
/// A consumer's type implements it, and its value reaches the encode through
/// the parts it fills ([`CodecRepeatFlagCarrierParts::of`]), the one way in. A length, a count or
/// the flag a gated field is announced by is not among them; the encode
/// computes those from what is.
pub trait CodecRepeatFlagCarrierSource {
    /// The `head` field.
    fn head(&self) -> u8;
    /// The `entries` field.
    fn entries(&self) -> ::sce_forge_runtime::codec::Lawful<::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameSlice<'_, super::codec_chain_flag_entry::CodecChainFlagEntryParts>, 4>, CodecRepeatFlagCarrierEntriesLaw>;
}

/// A value of `CodecRepeatFlagCarrier` held in the types a caller already has, which the
/// encode alone reads (docs/adr/0180, D5): each list a slice of its
/// entries' parts within its bound, each body its own parts in place and
/// each byte string a run of slices. A consumer's value is read into it
/// by [`Self::of`], the one way it reaches the encode.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecRepeatFlagCarrierParts<'a> {
    /// The `head` field.
    pub head: u8,
    /// The `entries` field.
    pub entries: ::sce_forge_runtime::codec::Lawful<::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameSlice<'a, super::codec_chain_flag_entry::CodecChainFlagEntryParts>, 4>, CodecRepeatFlagCarrierEntriesLaw>,
}

impl<'a> ::sce_forge_runtime::__private::Form for CodecRepeatFlagCarrierParts<'a> {}

impl<'a> CodecRepeatFlagCarrierForm for CodecRepeatFlagCarrierParts<'a> {
    fn head(&self) -> u8 {
        self.head
    }
    fn entries(&self) -> ::sce_forge_runtime::codec::Lawful<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_chain_flag_entry::CodecChainFlagEntryForm> + Clone, 4>, CodecRepeatFlagCarrierEntriesLaw> {
        self.entries.walk()
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecRepeatFlagCarrierWire::write_printed(self, w)
    }
}

#[allow(dead_code)]
impl<'a> CodecRepeatFlagCarrierParts<'a> {
    /// The parts of what `src` says, each accessor of [`CodecRepeatFlagCarrierSource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecRepeatFlagCarrierSource + ?Sized>(src: &'a S) -> Self {
        Self {
            head: src.head(),
            entries: src.entries(),
        }
    }

    /// Encode the parts into the caller-owned sink: the bytes the codec's
    /// `encode` writes for the value they hold, by the form the build gives
    /// the codec.
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecRepeatFlagCarrierWire::encode_form(self, w)
    }
}

impl<S: CodecRepeatFlagCarrierWrite> ::sce_forge_runtime::__private::Form for CodecRepeatFlagCarrierOwned<S> {}

impl<S: CodecRepeatFlagCarrierWrite> CodecRepeatFlagCarrierForm for CodecRepeatFlagCarrierOwned<S> {
    fn head(&self) -> u8 {
        self.head
    }
    fn entries(&self) -> ::sce_forge_runtime::codec::Lawful<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_chain_flag_entry::CodecChainFlagEntryForm> + Clone, 4>, CodecRepeatFlagCarrierEntriesLaw> {
        self.entries.list_walk()
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecRepeatFlagCarrierWire::write_printed(self, w)
    }
}

impl<'a> ::sce_forge_runtime::__private::Form for CodecRepeatFlagCarrierView<'a> {}

impl<'a> CodecRepeatFlagCarrierForm for CodecRepeatFlagCarrierView<'a> {
    fn head(&self) -> u8 {
        self.head
    }
    fn entries(&self) -> ::sce_forge_runtime::codec::Lawful<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_chain_flag_entry::CodecChainFlagEntryForm> + Clone, 4>, CodecRepeatFlagCarrierEntriesLaw> {
        self.entries.walk()
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecRepeatFlagCarrierWire::write_printed(self, w)
    }
}

/// The codec `CodecRepeatFlagCarrier` itself: what writes a form of its value (its value,
/// its view or its parts, [`CodecRepeatFlagCarrierParts`]), holding no value and naming no
/// storage profile. A parent and every form write through it, so a
/// profile that cannot hold some field is never asked for here
/// (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecRepeatFlagCarrierWire;

#[allow(dead_code)]
impl CodecRepeatFlagCarrierWire {
    /// Encode the value `src` holds into the caller-owned sink: the bytes
    /// `CodecRepeatFlagCarrier::encode` writes for it. A length, a count or a gate flag is
    /// computed from what
    /// `src` holds. Every value `src` can hold has a frame, so the
    /// only error is the sink's (docs/adr/0065).
    pub fn encode_form<S: CodecRepeatFlagCarrierForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed(src, w)
    }

    /// [`Self::encode_form`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_printed<S: CodecRepeatFlagCarrierForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        let _k_entries: usize = src.entries().len();
        let _n_d_head_w_0: usize = usize::from(src.entries().start());
        let _d_count: u8 = _k_entries as u8;
        let _v_head_w: u8 = _n_d_head_w_0 as u8;
        let _c_head: u8 = (src.head() & !0x1) | _v_head_w;
        w.write_u8(_c_head)?;
        w.write_u8(_d_count)?;
        for _e in src.entries() {
            super::codec_chain_flag_entry::CodecChainFlagEntryForm::write_form(&_e, w)?;
        }
        Ok(())
    }

    /// The bytes [`Self::encode_form`] writes for `src`, found without
    /// writing them: the sum of the widths of its fields, each codec it
    /// holds by its own `size_of` (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    pub fn size_of<S: CodecRepeatFlagCarrierForm + ?Sized>(src: &S) -> usize {
        let mut _n: usize = 0;
        let _k_entries: usize = src.entries().len();
        let _n_d_head_w_0: usize = usize::from(src.entries().start());
        let _d_count: u8 = _k_entries as u8;
        let _v_head_w: u8 = _n_d_head_w_0 as u8;
        let _c_head: u8 = (src.head() & !0x1) | _v_head_w;
        _n += 2;
        for _e in src.entries() {
            _n += super::codec_chain_flag_entry::CodecChainFlagEntryWire::size_of(&_e);
        }
        _n
    }
}

impl<S: CodecRepeatFlagCarrierForm + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S> for CodecRepeatFlagCarrierWire {
    type Error<E> = E;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> where CodecError: From<K::Error> {
        <S as CodecRepeatFlagCarrierForm>::write_form(src, w)
    }

    #[inline]
    fn size(src: &S) -> Result<usize, Self::Error<::core::convert::Infallible>> {
        Ok(Self::size_of(src))
    }
}

#[allow(dead_code)]
impl CodecRepeatFlagCarrierWire {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: CodecRepeatFlagCarrierForm + ?Sized>(src: &S) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: CodecRepeatFlagCarrierForm + ?Sized>(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        <S as CodecRepeatFlagCarrierForm>::write_form(src, &mut sink)?;
        Ok(sink.position())
    }
}


// ── View (ADR 0049) ──────────────────────────────────────────────────
/// What a read of `CodecRepeatFlagCarrierView` asks of the hook it shows each chain entry to
/// (docs/adr/0171): a `ChainHook` of the entry of every chain the read reaches, this
/// codec's and those of every codec it reads. Every type that is all of them is one,
/// `()` among them. The view's table shows each entry it reads to the `ChainHook` of
/// the entry's type, which the trait answers (docs/adr/0180, D4).
#[allow(dead_code)]
pub trait CodecRepeatFlagCarrierHook<'f>: super::codec_chain_flag_entry::CodecChainFlagEntryHook<'f> {
    /// Whether the `ChainHook` of the type of `entry`, an entry the view's table
    /// reads, judges the entries of a chain by what it admits; `None` for an entry
    /// of a type no chain the read reaches holds.
    #[doc(hidden)]
    fn table_admits(&self, entry: &'static ::sce_forge_runtime::table::TableKey) -> Option<bool> {
        if let Some(admits) = <Self as super::codec_chain_flag_entry::CodecChainFlagEntryHook<'f>>::table_admits(self, entry) {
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
        if let Some(shown) = <Self as super::codec_chain_flag_entry::CodecChainFlagEntryHook<'f>>::show_table_entry(self, site, bytes, entry) {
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
        if let Some(set) = <Self as super::codec_chain_flag_entry::CodecChainFlagEntryHook<'f>>::table_admission(self, entry, site) {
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
        <Self as super::codec_chain_flag_entry::CodecChainFlagEntryHook<'f>>::table_refused(self, entry, site, refused)
    }
}

impl<'f, H: ?Sized> CodecRepeatFlagCarrierHook<'f> for H where H: super::codec_chain_flag_entry::CodecChainFlagEntryHook<'f> {}

/// A `CodecRepeatFlagCarrierHook` as the hook the table of `CodecRepeatFlagCarrierView` shows each chain entry to
/// (docs/adr/0180, D4): each entry is shown to the `ChainHook` of its type, as the
/// printed read shows it, and judged by what its chain admits where that hook reads
/// as a participant.
#[allow(dead_code)]
pub struct CodecRepeatFlagCarrierTableHook<'h, H: ?Sized>(pub &'h mut H);

impl<'f, H: ?Sized + CodecRepeatFlagCarrierHook<'f>> ::sce_forge_runtime::table::TableHook<'f> for CodecRepeatFlagCarrierTableHook<'_, H> {
    fn admits(&self, entry: &'static ::sce_forge_runtime::table::TableKey) -> bool {
        <H as CodecRepeatFlagCarrierHook<'f>>::table_admits(self.0, entry).unwrap_or(true)
    }

    fn entry(
        &mut self,
        site: ::sce_forge_runtime::codec::ChainSite,
        bytes: &'f [u8],
        entry: ::sce_forge_runtime::table::ShownEntry<'_, 'f>,
    ) -> Result<(), ::sce_forge_runtime::codec::EntryRefused> {
        <H as CodecRepeatFlagCarrierHook<'f>>::show_table_entry(self.0, site, bytes, entry).unwrap_or(Ok(()))
    }

    fn admission(
        &self,
        entry: &'static ::sce_forge_runtime::table::TableKey,
        site: ::sce_forge_runtime::codec::ChainSite,
    ) -> &'static ::sce_forge_runtime::codec::AdmissionSet {
        <H as CodecRepeatFlagCarrierHook<'f>>::table_admission(self.0, entry, site)
            .unwrap_or(&::sce_forge_runtime::codec::AdmissionSet::DOCUMENT)
    }

    fn refused(
        &mut self,
        entry: &'static ::sce_forge_runtime::table::TableKey,
        site: ::sce_forge_runtime::codec::ChainSite,
        refused: ::sce_forge_runtime::codec::RefusedEntry,
    ) {
        <H as CodecRepeatFlagCarrierHook<'f>>::table_refused(self.0, entry, site, refused);
    }
}

/// How a list of `CodecRepeatFlagCarrier` reads its entries when it carries nothing from one
/// entry to the next: one walk for every such list of every codec.
#[allow(dead_code)]
pub struct CodecRepeatFlagCarrierWalk;

impl ::sce_forge_runtime::codec::ListWalk<0> for CodecRepeatFlagCarrierWalk {
    type Entry<'b> = CodecRepeatFlagCarrierView<'b>;

    #[inline(always)]
    fn read<'b>(_r: &mut SceReader<'b>, _a: &[u8; 0]) -> Self::Entry<'b> {
        CodecRepeatFlagCarrierView::read_with(_r, &mut ())
    }

    fn advance(_e: &Self::Entry<'_>, _s: &mut [u8; 0]) {  }
}

impl<'f, H: CodecRepeatFlagCarrierHook<'f>> ::sce_forge_runtime::codec::ListWalkWith<'f, H, 0> for CodecRepeatFlagCarrierWalk {
    #[inline(always)]
    fn read_with(_r: &mut SceReader<'f>, _a: &[u8; 0], _h: &mut H) -> Self::Entry<'f> {
        CodecRepeatFlagCarrierView::read_with(_r, _h)
    }
}

/// The number each carrier of `CodecRepeatFlagCarrier` holds, by its place among its
/// fields: what the scan of a chain of it reads its rule's ranges off
/// (docs/adr/0173).
impl<'a> ::sce_forge_runtime::codec::EntryCarriers for CodecRepeatFlagCarrierView<'a> {
    #[inline]
    fn carrier(&self, field: u8) -> u64 {
        match field {
            0 => u64::from(self.head),
            _ => 0,
        }
    }
}
// `CodecRepeatFlagCarrierView` is what a decode of `CodecRepeatFlagCarrier` learned, not a
// copy of what the wire repeated: a scalar, a string or a bytes field is held
// as `CodecRepeatFlagCarrier` holds it, an embedded body or a variant arm as its
// own view, and a bounded list as the frame it was read from, how many entries
// it holds and what a walk needs to read them again (`ListView`). Its size
// depends on the number of fields and not on any `sce:max-count`, so moving
// one copies a few words however long its lists may be. `decode` refuses the
// frames `CodecRepeatFlagCarrier::decode` refuses, with the same error: the entries
// are decoded once to check them, and a walk afterwards cannot fail.
/// How `entries` reads its entries: the walk of every list of `CodecChainFlagEntryView` that
/// carries nothing from one entry to the next.
#[allow(dead_code)]
pub type CodecRepeatFlagCarrierEntriesWalk = super::codec_chain_flag_entry::CodecChainFlagEntryWalk;

#[allow(dead_code)]
#[repr(C)]
#[derive(Default, Debug, Clone, PartialEq)]
pub struct CodecRepeatFlagCarrierView<'a> {
    pub head: u8,
    pub count: u8,
    pub entries: ::sce_forge_runtime::codec::Lawful<Bounded<ListView<'a, super::codec_chain_flag_entry::CodecChainFlagEntryWalk, 1>, 4>, CodecRepeatFlagCarrierEntriesLaw>,
}

#[allow(dead_code)]
impl<'a> CodecRepeatFlagCarrierView<'a> {
    /// A view with every field at its own type's [`Default`]: the destination
    /// [`Self::decode_into`] fills.
    pub fn new() -> Self {
        Self::default()
    }

    /// Decode the next frame from `cursor`: the bytes, the bounds and the
    /// errors of [`CodecRepeatFlagCarrierIn::decode`], held as a view. On success the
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
    pub fn read(cursor: &mut SceReader<'a>) -> Self {
        let _hook = &mut ();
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
        let head = {
            let raw = cursor.take_array::<1>();
            raw[0]
        };
        let count = {
            let raw = cursor.take_array::<1>();
            raw[0]
        };
        #[allow(clippy::needless_late_init)]
        let entries: ::sce_forge_runtime::codec::Lawful<Bounded<ListView<'a, super::codec_chain_flag_entry::CodecChainFlagEntryWalk, 1>, 4>, CodecRepeatFlagCarrierEntriesLaw>;
        {
            if count > 4 {
                cursor.fail(CodecError::TooManyElements);
            }
            let _rest = cursor.rest();
            let mut _count: u32 = 0;
            let mut _law = ::sce_forge_runtime::codec::Judging::<CodecRepeatFlagCarrierEntriesLaw, _>::new((head & 0x1) != 0);
            for _ in 0..count {
                if cursor.failed() {
                    break;
                }
                if _count == 4 {
                    cursor.fail(CodecError::TooManyElements);
                }
                let _e = CodecChainFlagEntryView::read_with(cursor, head & 0x1, _hook);
                if !cursor.failed() {
                    _law.step(&_e);
                }
                _count += u32::from(!cursor.failed());
            }
            entries = cursor.settle(Bounded::new(ListView::new(_rest, _count, [head & 0x1])).ok_or(CodecError::TooManyElements).and_then(|_l| _law.lawful(_l).ok_or(CodecError::PresentIfMismatch)));
        }
        Self {
            head,
            count,
            entries,
        }

    }

    /// [`Self::read`], under the name every view reads with a chain hook
    /// (docs/adr/0130): no read of this view reaches a chain, so `_hook` is
    /// shown nothing and the read is one body whatever the hook
    /// (docs/adr/0195).
    #[inline(always)]
    pub fn read_with<H: CodecRepeatFlagCarrierHook<'a>>(cursor: &mut SceReader<'a>, _hook: &mut H) -> Self {
        Self::read(cursor)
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
    pub fn read_into(cursor: &mut SceReader<'a>, _out: &mut Self) {
        let _hook = &mut ();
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
        let head = {
            let raw = cursor.take_array::<1>();
            raw[0]
        };
        let count = {
            let raw = cursor.take_array::<1>();
            raw[0]
        };
        #[allow(clippy::needless_late_init)]
        let entries: ::sce_forge_runtime::codec::Lawful<Bounded<ListView<'a, super::codec_chain_flag_entry::CodecChainFlagEntryWalk, 1>, 4>, CodecRepeatFlagCarrierEntriesLaw>;
        {
            if count > 4 {
                cursor.fail(CodecError::TooManyElements);
            }
            let _rest = cursor.rest();
            let mut _count: u32 = 0;
            let mut _law = ::sce_forge_runtime::codec::Judging::<CodecRepeatFlagCarrierEntriesLaw, _>::new((head & 0x1) != 0);
            for _ in 0..count {
                if cursor.failed() {
                    break;
                }
                if _count == 4 {
                    cursor.fail(CodecError::TooManyElements);
                }
                let _e = CodecChainFlagEntryView::read_with(cursor, head & 0x1, _hook);
                if !cursor.failed() {
                    _law.step(&_e);
                }
                _count += u32::from(!cursor.failed());
            }
            entries = cursor.settle(Bounded::new(ListView::new(_rest, _count, [head & 0x1])).ok_or(CodecError::TooManyElements).and_then(|_l| _law.lawful(_l).ok_or(CodecError::PresentIfMismatch)));
        }
        _out.head = head;
        _out.count = count;
        _out.entries = entries;

    }

    /// [`Self::read_into`], under the name every view reads into its place
    /// with a chain hook: no read of this view reaches a chain, so `_hook` is
    /// shown nothing and the read is one body whatever the hook
    /// (docs/adr/0195, docs/adr/0227).
    #[inline(always)]
    pub fn read_into_with<H: CodecRepeatFlagCarrierHook<'a>>(cursor: &mut SceReader<'a>, _out: &mut Self, _hook: &mut H) {
        Self::read_into(cursor, _out);
    }

    /// [`Self::decode_into`] with each chain entry shown to `hook`
    /// ([`Self::read_into_with`]), read where `_out` stands
    /// (docs/adr/0227); the frame's verdict is the first refusal, the hook's
    /// among them.
    pub fn decode_with<H: CodecRepeatFlagCarrierHook<'a>>(cursor: &mut SceCursor<'a>, _out: &mut Self, hook: &mut H) -> Result<(), CodecError> {
        cursor.read_frame(|cursor| Self::read_into_with(cursor, _out, hook))
    }

    /// Fill `_out`, the builder form [`CodecRepeatFlagCarrierIn`] a sender fills and
    /// encodes, with what this view says: every field, each embedded body, the
    /// variant arm, and each list entry as the walk yields it, built in the
    /// destination where it will live. Fails only where the destination cannot
    /// hold it, which a destination of the same declared bounds does.
    // The name every view's method has (ADR 0049), which borrows because a
    // view is read, not consumed. Clippy leaves an exported method's name
    // alone; a crate that includes this module privately is asked to rename
    // it, and the one name is what lets a codec reach every view it holds.
    #[allow(clippy::wrong_self_convention)]
    pub fn into_builder<D>(&self, _out: &mut CodecRepeatFlagCarrierIn<::sce_forge_runtime::codec::Lent<'a, D>>) -> Result<(), CodecError> where D: CodecRepeatFlagCarrierLentStorage {
        _out.head = self.head;
        _out.count = self.count;
        _out.entries.refill_from(self.entries.start(), |_vec| {
            for _e in self.entries.iter() {
                ::sce_forge_runtime::codec::SceList::try_push(_vec, Default::default())?;
                if let Some(_slot) = ::sce_forge_runtime::codec::SceList::last_mut(_vec) {
                    _e.into_builder(_slot)?;
                }
            }
            Ok(())
        })?;
        Ok(())
    }

    /// Worst-case encoded byte count for this codec, as
    /// [`CodecRepeatFlagCarrierIn::MAX_ENCODED_BYTES`].
    pub const MAX_ENCODED_BYTES: usize = 18;

    /// Encode what this view says into the caller-owned sink: the bytes
    /// [`CodecRepeatFlagCarrierIn::encode`] writes for the value [`Self::into_builder`]
    /// fills, written straight from the view, walking each list, without the
    /// builder. It writes the canonical wire, not the frame the view was decoded
    /// from, so a frame `decode` accepted in a form that is not canonical is
    /// not passed on as it came.
    pub fn encode<S: SceSink>(&self, w: &mut S) -> Result<(), S::Error> {
        CodecRepeatFlagCarrierWire::encode_form(self, w)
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

    pub fn w(&self) -> bool {
        (self.head & 0x01) != 0
    }

}

// ── Owned projection (storage-parameterised native form) ─────────────
// `CodecRepeatFlagCarrier<'a>` above is a zero-copy view borrowing the decode
// buffer. Consumers that persist a decoded value beyond the buffer's
// lifetime — including the self-contained bounded-collection that stores
// elements by value — call `.try_into_owned()` for this lifetime-free
// `CodecRepeatFlagCarrierOwned`. The rkyv-style Archived(borrowed) ↔ native
// (owned) split, both generated from the one SCXML source (SSOT).
//
// The owned form is parameterised by a storage profile rather than fixed at
// build-configuration time: `CodecRepeatFlagCarrierOwned<Heap>` holds growable
// containers with the declared capacities advisory, `CodecRepeatFlagCarrierOwned<Inline>`
// holds every field inline at its declared capacity and never allocates, and
// both exist in the same binary. `CodecRepeatFlagCarrierOwned` alone is the build's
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
// `let v: CodecRepeatFlagCarrierOwned = CodecRepeatFlagCarrierOwned { .. };`
// — because the fields reach the profile through its associated container
// types, which cannot be run backwards to recover the profile from a value.
// Naming it once is also what lets each field's container infer, so no call
// site repeats a capacity. A capacity is not in this file at all except as
// what `Inline` holds: a deployment answers for the same tags from its own.

// The lent value at any profile `D` that holds its lists: what a decode of a
// frame gives where bytes and text borrow it, `CodecRepeatFlagCarrier<'a>` being it
// at `Inline` (docs/adr/0077 §7).
#[allow(dead_code)]
impl<'a, D> CodecRepeatFlagCarrierIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecRepeatFlagCarrierLentStorage {
    /// Deep-copy this borrowed zero-copy view into an owned, lifetime-free
    /// [`CodecRepeatFlagCarrierOwned`] held in the given storage profile. Call at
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
    pub fn try_into_owned_in<S: CodecRepeatFlagCarrierFrom<'a>>(self) -> Result<CodecRepeatFlagCarrierOwned<S>, CodecError> {
        Ok(CodecRepeatFlagCarrierOwned {
            head: self.head,
            count: self.count,
            entries: ::sce_forge_runtime::codec::try_collect_lawful(self.entries, Ok)?,
        })
    }

    /// The same projection at the build's default storage profile — growable
    /// where an allocator exists, inline on the heap-free tier.
    pub fn try_into_owned(self) -> Result<CodecRepeatFlagCarrierOwned, CodecError> {
        self.try_into_owned_in()
    }
}

#[allow(dead_code)]
impl<S: CodecRepeatFlagCarrierStorage> CodecRepeatFlagCarrierOwned<S> {
    /// Re-borrow this owned value back into the zero-copy borrowed view —
    /// the inverse of `try_into_owned_in`. `encode` lives only on the
    /// borrowed view (the owned form is read-only), so an owned consumer
    /// reaches it via `try_as_borrowed` then `encode` / `encode_to_vec`.
    /// Each field is projected by reference — a cheap re-borrow, not a copy.
    /// Fallible: a bounded `<sce:repeat>` / `<sce:tlv-chain>` list holding
    /// more than its declared `N` raises `CodecError::TooManyElements` — the
    /// same bound decode enforces. Only a growable profile can hold such a
    /// list; on the inline profile the source is already within bounds.
    pub fn try_as_borrowed(&self) -> Result<CodecRepeatFlagCarrierIn<::sce_forge_runtime::codec::Lent<'_, S>>, CodecError> {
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
    pub fn try_as_borrowed_into<'o>(&'o self, _out: &mut CodecRepeatFlagCarrierIn<::sce_forge_runtime::codec::Lent<'o, S>>) -> Result<(), CodecError> {
        _out.head = self.head;
        _out.count = self.count;
        _out.entries.refill_from(self.entries.start(), |_d| ::sce_forge_runtime::codec::try_project_bounded_into(_d, self.entries.inner(), |_e| Ok(_e.clone())))?;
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
    pub fn transcode_in<D: for<'x> CodecRepeatFlagCarrierFrom<'x>>(&self) -> Result<CodecRepeatFlagCarrierOwned<D>, CodecError> {
        self.try_as_borrowed()?.try_into_owned_in::<D>()
    }
}
