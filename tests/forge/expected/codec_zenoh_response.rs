#![doc = "SCE-MAP: codec_zenoh_response:76 :: _forge_body"]
// SCE-MAP: codec_zenoh_response:76 :: _forge_body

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
use super::codec_zenoh_reply::CodecZenohReplyView;
use super::codec_zenoh_err::CodecZenohErrView;

/// A tag `CodecZenohResponse` names no arm for, which its default arm holds: a
/// value inside the 5 bits the tag is read from and outside
/// every arm's tag (docs/adr/0065 §6 R3). A default arm is written with the tag
/// it holds and read back as the default arm, so no tag it holds is refused.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct CodecZenohResponseUnknownTag(u8);

#[allow(dead_code)]
impl CodecZenohResponseUnknownTag {
    /// `tag` as a tag no arm names, or `None` when it is past the tag's bits or
    /// is an arm's.
    pub const fn new(tag: u8) -> Option<Self> {
        match tag {
            4..=5 => None,
            _ if tag > 31 => None,
            _ => Some(Self(tag)),
        }
    }

    /// The tag.
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl ::sce_forge_runtime::codec::UnknownTag for CodecZenohResponseUnknownTag {
    const SPACE: ::sce_forge_runtime::codec::TagSpace =
        ::sce_forge_runtime::codec::TagSpace::new(31, &[(4, 5)]);

    fn widened(self) -> u64 {
        u64::from(self.0)
    }

    fn from_admitted(tag: u64, _proof: ::sce_forge_runtime::codec::Admitted) -> Self {
        Self(tag as u8)
    }
}

// pub API: codecs are intended for cross-crate consumption (SCE_FORGE.md
// §6 codec). The kind-agnostic conformance harness only references a
// subset of fixtures, so unused-but-pub fields/methods would otherwise
// trigger dead_code on every codec build.
use super::codec_zenoh_ext_entry::CodecZenohExtEntryOwned;
use super::codec_zenoh_reply::CodecZenohReplyOwned;
use super::codec_zenoh_err::CodecZenohErrOwned;
/// The field `suffix` of `CodecZenohResponse`, which a storage profile
/// answers for by this type.
#[allow(dead_code)]
pub struct CodecZenohResponseSuffixField;

impl ::sce_forge_runtime::codec::HoldsStr<CodecZenohResponseSuffixField> for ::sce_forge_runtime::codec::Inline {
    type Str = ::sce_forge_runtime::codec::SceString<65535, ::sce_forge_runtime::portable::Inline>;
}


/// The field `extensions` of `CodecZenohResponse`, which a storage profile
/// answers for by this type.
#[allow(dead_code)]
pub struct CodecZenohResponseExtensionsField;

// `Inline` does not answer for `extensions`: the protocol states no bound of
// it, so it is held only by a profile whose container grows, or by a deployment
// that gives it a capacity (docs/adr/0077 §7).

/// What `CodecZenohResponseIn` and the codecs it holds ask of a storage profile.
#[allow(dead_code)]
pub trait CodecZenohResponseStorage: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsStr<CodecZenohResponseSuffixField> + ::sce_forge_runtime::codec::HoldsList<CodecZenohResponseExtensionsField> + super::codec_zenoh_ext_entry::CodecZenohExtEntryStorage + super::codec_zenoh_reply::CodecZenohReplyStorage + super::codec_zenoh_err::CodecZenohErrStorage {}

impl<S: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsStr<CodecZenohResponseSuffixField> + ::sce_forge_runtime::codec::HoldsList<CodecZenohResponseExtensionsField> + super::codec_zenoh_ext_entry::CodecZenohExtEntryStorage + super::codec_zenoh_reply::CodecZenohReplyStorage + super::codec_zenoh_err::CodecZenohErrStorage> CodecZenohResponseStorage for S {}

/// What `CodecZenohResponseIn<Lent<'a, D>>` asks of the profile `D`: how it holds
/// the lists of `CodecZenohResponse` and of the codecs it holds, since the lent
/// form borrows every byte string and text from the frame (docs/adr/0077 §7).
#[allow(dead_code)]
pub trait CodecZenohResponseLentStorage: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecZenohResponseExtensionsField> + super::codec_zenoh_ext_entry::CodecZenohExtEntryLentStorage + super::codec_zenoh_reply::CodecZenohReplyLentStorage + super::codec_zenoh_err::CodecZenohErrLentStorage {}

impl<D: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecZenohResponseExtensionsField> + super::codec_zenoh_ext_entry::CodecZenohExtEntryLentStorage + super::codec_zenoh_reply::CodecZenohReplyLentStorage + super::codec_zenoh_err::CodecZenohErrLentStorage> CodecZenohResponseLentStorage for D {}

/// What a decode of a frame of the lifetime `'f` asks of a storage profile
/// beside CodecZenohResponseStorage: how it stores each field of that frame.
/// Where the build reads the value by its table, the profile also states
/// itself (CodecZenohResponseStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecZenohResponseFrom<'f>: CodecZenohResponseStorage + ::sce_forge_runtime::codec::StoresStr<'f, CodecZenohResponseSuffixField> + super::codec_zenoh_ext_entry::CodecZenohExtEntryFrom<'f> + super::codec_zenoh_reply::CodecZenohReplyFrom<'f> + super::codec_zenoh_err::CodecZenohErrFrom<'f> {
    /// Read a `CodecZenohResponseIn` through `cursor` in the form the build
    /// gives it: by its table, or by its printed body.
    #[doc(hidden)]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecZenohResponseIn<Self>
    where
        Self: Sized;

    /// [`Self::read_by_form`] into `out`, which the read writes over.
    #[doc(hidden)]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecZenohResponseIn<Self>)
    where
        Self: Sized;
}

impl<'f, S: CodecZenohResponseStorage + ::sce_forge_runtime::codec::StoresStr<'f, CodecZenohResponseSuffixField> + super::codec_zenoh_ext_entry::CodecZenohExtEntryFrom<'f> + super::codec_zenoh_reply::CodecZenohReplyFrom<'f> + super::codec_zenoh_err::CodecZenohErrFrom<'f>> CodecZenohResponseFrom<'f> for S {
    #[inline]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecZenohResponseIn<S> {
        CodecZenohResponseIn::<S>::read(cursor)
    }

    #[inline]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecZenohResponseIn<S>) {
        CodecZenohResponseIn::<S>::read_into(cursor, out);
    }
}

/// What a table of `CodecZenohResponseIn`, or of a codec it holds, asks of a
/// storage profile beside CodecZenohResponseStorage: that the profile and the
/// container of each field state their layouts (docs/adr/0180, D2). The impls
/// that read and write a value by its table ask it, and no public signature
/// does; the profile holds every codec its build keeps printed without it.
#[allow(dead_code)]
pub trait CodecZenohResponseStated: CodecZenohResponseStorage + ::sce_forge_runtime::table::StatedProfile + ::sce_forge_runtime::table::StatesStr<CodecZenohResponseSuffixField> + ::sce_forge_runtime::table::StatesList<CodecZenohResponseExtensionsField> + super::codec_zenoh_ext_entry::CodecZenohExtEntryStated + super::codec_zenoh_reply::CodecZenohReplyStated + super::codec_zenoh_err::CodecZenohErrStated {}

impl<S: CodecZenohResponseStorage + ::sce_forge_runtime::table::StatedProfile + ::sce_forge_runtime::table::StatesStr<CodecZenohResponseSuffixField> + ::sce_forge_runtime::table::StatesList<CodecZenohResponseExtensionsField> + super::codec_zenoh_ext_entry::CodecZenohExtEntryStated + super::codec_zenoh_reply::CodecZenohReplyStated + super::codec_zenoh_err::CodecZenohErrStated> CodecZenohResponseStated for S {}

/// What an encode of `CodecZenohResponseIn` asks of a storage profile beside
/// CodecZenohResponseStorage: that each codec it holds is written at the profile
/// too, and where the build writes the value by its table, that the profile
/// states itself (CodecZenohResponseStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecZenohResponseWrite: CodecZenohResponseStorage + super::codec_zenoh_ext_entry::CodecZenohExtEntryWrite + super::codec_zenoh_reply::CodecZenohReplyWrite + super::codec_zenoh_err::CodecZenohErrWrite {
    /// Write `value` into `w` in the form the build gives it: by its table,
    /// or by its printed body, with the flags a parent sets where the codec
    /// has any (docs/adr/0180, D5).
    #[doc(hidden)]
    fn write_by_form<K: SceSink>(value: &CodecZenohResponseIn<Self>, w: &mut K, over: &CodecZenohResponseOverrides) -> Result<(), K::Error>
    where
        Self: Sized;
}

impl<S: CodecZenohResponseStorage + super::codec_zenoh_ext_entry::CodecZenohExtEntryWrite + super::codec_zenoh_reply::CodecZenohReplyWrite + super::codec_zenoh_err::CodecZenohErrWrite> CodecZenohResponseWrite for S {
    #[inline]
    fn write_by_form<K: SceSink>(value: &CodecZenohResponseIn<S>, w: &mut K, over: &CodecZenohResponseOverrides) -> Result<(), K::Error> {
        CodecZenohResponseWire::write_printed_in(value, w, over)
    }
}
// `CodecZenohResponseIn<S>` is the one value this codec has, at the storage
// profile `S` (docs/adr/0077 §7). `CodecZenohResponse<'a>` is it on `Lent`, which
// borrows bytes and text from the frame, and `CodecZenohResponseOwned<S>` names it
// at a profile that holds them.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
pub struct CodecZenohResponseIn<S: CodecZenohResponseStorage> {
    pub header: u8,
    pub request_id: u64,
    pub key_id: u32,
    pub suffix_len: ::sce_forge_runtime::codec::Maybe<u64>,
    pub suffix: ::sce_forge_runtime::codec::Maybe<::sce_forge_runtime::codec::Bounded<<S as ::sce_forge_runtime::codec::HoldsStr<CodecZenohResponseSuffixField>>::Str, 65535>>,
    pub extensions: ::sce_forge_runtime::codec::Maybe<::sce_forge_runtime::codec::Bounded<<S as ::sce_forge_runtime::codec::HoldsList<CodecZenohResponseExtensionsField>>::List<CodecZenohExtEntryOwned<S>>, { usize::MAX }, 1>>,
    pub body: CodecZenohResponseVariantIn<S>,
}

// No eager form at the default profile: `Lent<'a>` holds each list as `Inline`
// does, and `Inline` holds no list whose protocol states no bound
// (docs/adr/0077 §7). Name the eager form at a profile that holds its lists,
// `CodecZenohResponseIn<Lent<'a, D>>`.

/// The value at a profile that holds its bytes and text, named
/// with the profile: the build's default on the heap-free tier is `Inline`, which
/// holds no field whose protocol states no bound (docs/adr/0077 §7).
#[allow(dead_code)]
pub type CodecZenohResponseOwned<S> = CodecZenohResponseIn<S>;

impl<S: CodecZenohResponseStorage> Default for CodecZenohResponseIn<S> {
    fn default() -> Self {
        Self {
            header: 0x1bu8,
            request_id: Default::default(),
            key_id: Default::default(),
            suffix_len: Default::default(),
            suffix: Default::default(),
            extensions: Default::default(),
            body: Default::default(),
        }
    }
}

// RFC §synth-5-B variant primitive: discriminated-union body for the
// codec's tag-field suffix. Each arm wraps an imported codec's decoded
// value; the optional Default arm preserves the runtime tag value
// alongside its catch-all body.
//
// Variant arms wrap distinct body codecs whose stored forms differ in
// field count and size, so the tagged union is inherently size-disparate.
// The lint's only remedy is boxing the large arm, which adds an
// indirection (and allocation) the generated decode path does not need —
// and which the non-allocating storage profile could not take at all.
// The size spread is the deliberate tagged-union trade-off.
#[allow(clippy::large_enum_variant)]
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq)]
pub enum CodecZenohResponseVariantIn<S: CodecZenohResponseStorage> {
    CodecZenohReply(CodecZenohReplyOwned<S>),
    CodecZenohErr(CodecZenohErrOwned<S>),
    Default {
        tag: CodecZenohResponseUnknownTag,
        body: CodecZenohReplyOwned<S>,
    },
}


#[allow(dead_code)]
pub type CodecZenohResponseOwnedVariant<S> = CodecZenohResponseVariantIn<S>;

impl<S: CodecZenohResponseStorage> Default for CodecZenohResponseVariantIn<S> {
    fn default() -> Self {
        // RFC variant-default-uniformity: pick the declared default
        // arm (`<sce:arm default="true"/>`) so a freshly-constructed
        // envelope round-trips byte-exactly through `encode() ->
        // decode()` — pairs with the inner codec's `<sce:flag value=>`
        // -baked `Default::default()` to close the dispatch loop.
        Self::CodecZenohReply(CodecZenohReplyOwned::<S>::default())
    }
}

// `CodecZenohResponse` is not a table of its value's layout (docs/adr/0180, D1):
// the count of `suffix` is read off `suffix_len`, which is not a field always read before it, so every build reads and writes it by its printed body.

/// How the chain `extensions` is read (docs/adr/0136): where it ends, and
/// how each entry is read, what it carries to the next and the kinds the
/// gates ask of it, each a part of this type, so the runtime's read of the
/// chain calls each by name.
#[allow(dead_code)]
pub struct CodecZenohResponseExtensionsChain;

impl ::sce_forge_runtime::codec::ChainEnds for CodecZenohResponseExtensionsChain {
    const END: ::sce_forge_runtime::codec::ChainEnd = ::sce_forge_runtime::codec::ChainEnd::Flag;
    const DEPTH: Option<u32> = None;
}

impl<'f, S: CodecZenohResponseFrom<'f>> ::sce_forge_runtime::codec::ChainRule<'f, CodecZenohExtEntryOwned<S>, 0> for CodecZenohResponseExtensionsChain {
    type Kinds = ::sce_forge_runtime::codec::NoKinds;

    #[inline]
    fn read(_r: &mut SceReader<'f>, _a: &[u8; 0]) -> CodecZenohExtEntryOwned<S> {
        CodecZenohExtEntryOwned::<S>::read(_r)
    }

    fn follows(_e: &CodecZenohExtEntryOwned<S>) -> bool {
        _e.z()
    }
}

#[allow(dead_code)]
impl<S: CodecZenohResponseStorage> CodecZenohResponseIn<S> {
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
    pub fn decode<'f>(cursor: &mut SceCursor<'f>) -> Result<Self, CodecError> where S: CodecZenohResponseFrom<'f> {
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
    pub fn decode_into<'f>(cursor: &mut SceCursor<'f>, _out: &mut Self) -> Result<(), CodecError> where S: CodecZenohResponseFrom<'f> {
        cursor.read_frame(|cursor| Self::read_into(cursor, _out))
    }

    /// Read the frame through `cursor`, the frame's reader, into `_out`: every
    /// read total, each refusal recorded in the reader and the first of them
    /// the frame's verdict, which the reader says once the frame is read
    /// (docs/adr/0128). A codec that embeds or dispatches to this one reads it
    /// through its own reader, so one frame has one verdict, and through this
    /// one function, out of line where the set reads it from two sites or more
    /// so that no site holds a copy (docs/adr/0136, docs/adr/0137).
    pub fn read_into<'f>(cursor: &mut SceReader<'f>, _out: &mut Self) where S: CodecZenohResponseFrom<'f> {
        // RFC §synth-5-B peek-byte / streaming-prefix:
        // streaming prefix decode (variable-length fields supported via
        // per-field present_if/tlv-chain/embed/repeat helpers). Peek-byte
        // mode additionally peeks the cursor's next byte for the variant
        // tag without advancing — the arm body decoder reads the peeked
        // byte as its own header byte (Zenoh response/request body MID
        // dispatch shape per network.c:347-364 + 220-235).
        let header = {
            let raw = cursor.take_array::<1>();
            raw[0]
        };
        let request_id = cursor.read_vle_u64();
        let key_id = cursor.read_vle_u32();
        let suffix_len = if (header & 0x20u8) != 0 {
            let _v = cursor.read_vle_u64();
            Some(_v)
        } else {
            None
        };
        let suffix = if let Some(_len) = suffix_len {
            if _len > 65535 {
                cursor.fail(CodecError::LengthOutOfRange);
            }
            let _n = _len as usize;
            let raw = cursor.take_slice(_n);
            Some(cursor.settle(core::str::from_utf8(raw).map_err(|_| CodecError::InvalidUtf8)))
        } else {
            None
        };
        let suffix = cursor.settle(suffix.map(|_v| ::sce_forge_runtime::codec::Bounded::new(::sce_forge_runtime::codec::FrameText::new(_v)).ok_or(CodecError::LengthOutOfRange)).transpose());
        let suffix = cursor.hold(suffix.map(|_v| _v.store::<S, CodecZenohResponseSuffixField>()).transpose());
        if (header & 0x80u8) != 0 {
            cursor.hold_with(|cursor| _out.extensions.get_or_insert_with(::sce_forge_runtime::codec::Unfilled::unfilled).refill(|_vec| {
                ::sce_forge_runtime::codec::read_chain_into::<CodecZenohResponseExtensionsChain, _, 0>(cursor, _vec, [], &mut [])
            }));
        } else {
            _out.extensions = Default::default();
        }
        let _peek = cursor.peek_u8();
        // Dispatch on the tag field; each arm reads its body codec from the
        // reader where `_out.body` holds it, so no arm body is returned up
        // through the variant wrapper (docs/adr/0049). An arm is installed,
        // holding its body's default, only where `_out.body` holds another
        // arm: a destination that holds the arm already, as one a caller
        // reads frame after frame into does, is read into as it is, every
        // field of the body written by its read (docs/adr/0128). The default
        // arm (when declared) carries the runtime tag value so encode can
        // round-trip it back onto the wire.
        match _peek & 0x1F {
            4u8 => {
                if !matches!(_out.body, CodecZenohResponseVariantIn::CodecZenohReply(_)) {
                    _out.body = CodecZenohResponseVariantIn::CodecZenohReply(CodecZenohReplyOwned::<S>::default());
                }
                if let CodecZenohResponseVariantIn::CodecZenohReply(_b) = &mut _out.body {
                    CodecZenohReplyOwned::<S>::read_into(cursor, _b);
                }
            }
            5u8 => {
                if !matches!(_out.body, CodecZenohResponseVariantIn::CodecZenohErr(_)) {
                    _out.body = CodecZenohResponseVariantIn::CodecZenohErr(CodecZenohErrOwned::<S>::default());
                }
                if let CodecZenohResponseVariantIn::CodecZenohErr(_b) = &mut _out.body {
                    CodecZenohErrOwned::<S>::read_into(cursor, _b);
                }
            }
            other => {
                if let CodecZenohResponseVariantIn::Default { tag, .. } = &mut _out.body {
                    *tag = CodecZenohResponseUnknownTag(other);
                } else {
                    _out.body = CodecZenohResponseVariantIn::Default {
                        tag: CodecZenohResponseUnknownTag(other),
                        body: CodecZenohReplyOwned::<S>::default(),
                    };
                }
                if let CodecZenohResponseVariantIn::Default { body: _b, .. } = &mut _out.body {
                    CodecZenohReplyOwned::<S>::read_into(cursor, _b);
                }
            }
        }
        _out.header = header;
        _out.request_id = request_id;
        _out.key_id = key_id;
        _out.suffix_len = suffix_len.into();
        _out.suffix = suffix.into();

    }

    /// [`Self::read_into`] of a value of its own: a list's entry, which the
    /// list then holds.
    pub fn read<'f>(cursor: &mut SceReader<'f>) -> Self where S: CodecZenohResponseFrom<'f> {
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
    pub fn mid(&self) -> u8 {
        self.header & 0x1F
    }

    pub fn set_mid(&mut self, v: u8) {
        self.header = (self.header & !0x1F) | (v & 0x1F);
    }

    pub fn n(&self) -> bool {
        (self.header & 0x20) != 0
    }

    pub fn set_n(&mut self, v: bool) {
        if v {
            self.header |= 0x20;
        } else {
            self.header &= !0x20;
        }
    }

    pub fn m(&self) -> bool {
        (self.header & 0x40) != 0
    }

    pub fn set_m(&mut self, v: bool) {
        if v {
            self.header |= 0x40;
        } else {
            self.header &= !0x40;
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


    /// Encode `self` into the caller-owned sink. Every value has a frame
    /// (docs/adr/0065), so the only error is the sink's own:
    /// `CodecError::BufferOverflow` from a bounded sink when the destination
    /// has insufficient remaining capacity, and none from a sink that cannot
    /// refuse (`VecSink`, `CountSink`).
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> where S: CodecZenohResponseWrite {
        CodecZenohResponseWire::encode_form(self, w)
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
        pub fn encode_to_vec(&self) -> Vec<u8> where S: CodecZenohResponseWrite {
            let mut _sce_v: Vec<u8> = Vec::new();
            let Ok(()) = self.encode(&mut VecSink::new(&mut _sce_v));
            _sce_v
        }
    }
}

/// The arm of `CodecZenohResponse`'s variant a value holds, each arm's body as the
/// source it says. The tag is not among them: `CodecZenohResponse` derives it from
/// the arm, as it derives a length, and a default arm presents the tag
/// it could not name.
// A default arm's tag is read by the codec that embeds this one and
// derives its own carrier bits from the arm, which not every build uses.
#[allow(dead_code)]
pub enum CodecZenohResponseVariantForm<'s, A0: ?Sized, A1: ?Sized, D: ?Sized> {
    CodecZenohReply(&'s A0),
    CodecZenohErr(&'s A1),
    Default { tag: CodecZenohResponseUnknownTag, body: &'s D },
}

impl<'s, A0: ?Sized, A1: ?Sized, D: ?Sized> CodecZenohResponseVariantForm<'s, A0, A1, D> {
    /// The tag of the arm this is: the value the document gives a known
    /// arm, and the tag a default arm holds. It is the tag the encode
    /// writes, or the one a caller hands the decode for a variant whose
    /// wire form carries none.
    pub fn tag(&self) -> u8 {
        match self {
            Self::CodecZenohReply(_) => 4,
            Self::CodecZenohErr(_) => 5,
            Self::Default { tag, .. } => tag.get(),
        }
    }
}

/// Flags of `CodecZenohResponse` a parent sets in place of the ones a value presents:
/// the end flag of a chain whose entries are `CodecZenohResponse`, which the chain
/// derives from where an entry stands.
#[doc(hidden)]
#[derive(Debug, Default, Clone, Copy)]
pub struct CodecZenohResponseOverrides {
    /// The `M` flag of `header`, when a parent sets it.
    pub header_m: Option<bool>,
}

#[allow(dead_code)]
impl CodecZenohResponseOverrides {
    /// Sets `M` of `header` and nothing else.
    #[allow(clippy::needless_update)]
    pub fn header_m(value: bool) -> Self {
        Self { header_m: Some(value), ..Self::default() }
    }
}

// ── Form (docs/adr/0180, D5) ─────────────────────────────────────────
/// What a form of `CodecZenohResponse` says beside the arm of its variant: its presented
/// fields, which the entry of an arm (`CodecZenohResponseWire::encode_{arm}`) reads
/// apart from the arm's body (docs/adr/0171).
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecZenohResponseSource`], by filling the
/// parts ([`CodecZenohResponseParts::of`]).
#[doc(hidden)]
pub trait CodecZenohResponseEnvelopeForm: ::sce_forge_runtime::__private::Form {
    /// The `header` field.
    fn header(&self) -> u8;
    /// The `request_id` field.
    fn request_id(&self) -> u64;
    /// The `key_id` field.
    fn key_id(&self) -> u32;
    /// The `suffix` field.
    fn suffix(&self) -> Option<::sce_forge_runtime::codec::Text<'_, 65535>>;
    /// The `extensions` field.
    fn extensions(&self) -> Option<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_zenoh_ext_entry::CodecZenohExtEntryForm> + Clone, { usize::MAX }, 1>>;
}

/// The forms of `CodecZenohResponse` its printed body writes: their fields
/// ([`CodecZenohResponseEnvelopeForm`]) and the arm of the variant each holds, written by the
/// form the build gives the codec.
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecZenohResponseSource`], by filling the
/// parts ([`CodecZenohResponseParts::of`]).
#[doc(hidden)]
pub trait CodecZenohResponseForm: CodecZenohResponseEnvelopeForm {
    /// The arm of the variant this value holds.
    fn body(&self) -> CodecZenohResponseVariantForm<'_, impl super::codec_zenoh_reply::CodecZenohReplyForm, impl super::codec_zenoh_err::CodecZenohErrForm, impl super::codec_zenoh_reply::CodecZenohReplyForm>;

    /// [`Self::write_form`] with the flags a parent sets in place of the
    /// ones the value holds.
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecZenohResponseOverrides) -> Result<(), K::Error>;

    /// Write the value into `w` by the form the build gives the codec: its
    /// printed body, or its table. A parent writes a value it holds
    /// through this, whatever form the value is in.
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        self.write_form_in(w, &CodecZenohResponseOverrides::default())
    }
}

impl<T: CodecZenohResponseEnvelopeForm + ?Sized> CodecZenohResponseEnvelopeForm for &T {
    fn header(&self) -> u8 {
        (**self).header()
    }
    fn request_id(&self) -> u64 {
        (**self).request_id()
    }
    fn key_id(&self) -> u32 {
        (**self).key_id()
    }
    fn suffix(&self) -> Option<::sce_forge_runtime::codec::Text<'_, 65535>> {
        (**self).suffix()
    }
    fn extensions(&self) -> Option<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_zenoh_ext_entry::CodecZenohExtEntryForm> + Clone, { usize::MAX }, 1>> {
        (**self).extensions()
    }
}

impl<T: CodecZenohResponseForm + ?Sized> CodecZenohResponseForm for &T {
    fn body(&self) -> CodecZenohResponseVariantForm<'_, impl super::codec_zenoh_reply::CodecZenohReplyForm, impl super::codec_zenoh_err::CodecZenohErrForm, impl super::codec_zenoh_reply::CodecZenohReplyForm> {
        (**self).body()
    }
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecZenohResponseOverrides) -> Result<(), K::Error> {
        (**self).write_form_in(w, over)
    }
}

// ── Source (ADR 0058) ────────────────────────────────────────────────
/// What a value of `CodecZenohResponse` says beside the arm of its variant: its presented
/// fields, each in the type its parts hold it in.
/// A consumer's type implements it, and its value reaches the encode through
/// the parts it fills ([`CodecZenohResponseParts::of`]), the one way in. A length, a count or
/// the flag a gated field is announced by is not among them; the encode
/// computes those from what is.
pub trait CodecZenohResponseEnvelopeSource {
    /// The `header` field.
    fn header(&self) -> u8;
    /// The `request_id` field.
    fn request_id(&self) -> u64;
    /// The `key_id` field.
    fn key_id(&self) -> u32;
    /// The `suffix` field.
    fn suffix(&self) -> Option<::sce_forge_runtime::codec::Text<'_, 65535>>;
    /// The `extensions` field.
    fn extensions(&self) -> Option<::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameSlice<'_, super::codec_zenoh_ext_entry::CodecZenohExtEntryParts<'_>>, { usize::MAX }, 1>>;
}

/// What a value of `CodecZenohResponse` says: its presented fields ([`CodecZenohResponseEnvelopeSource`]) and
/// the arm of its variant it holds, as its parts hold it.
pub trait CodecZenohResponseSource: CodecZenohResponseEnvelopeSource {
    /// The arm of the variant this value holds.
    fn body(&self) -> CodecZenohResponsePartsBody<'_>;
}

/// The arm of `CodecZenohResponse`'s variant that [`CodecZenohResponseParts`] holds, its body in place.
// The arms hold bodies of different sizes in place, as the value's enum
// does, which a table reads by its layout.
#[allow(dead_code, clippy::large_enum_variant)]
#[repr(C, u8)]
#[derive(Debug, Clone)]
pub enum CodecZenohResponsePartsBody<'a> {
    CodecZenohReply(super::codec_zenoh_reply::CodecZenohReplyParts<'a>) = 0,
    CodecZenohErr(super::codec_zenoh_err::CodecZenohErrParts<'a>) = 1,
    /// The tag the grammar could not name, and the body it holds.
    Default { tag: CodecZenohResponseUnknownTag, body: super::codec_zenoh_reply::CodecZenohReplyParts<'a> } = 2,
}

/// A value of `CodecZenohResponse` held in the types a caller already has, which the
/// encode alone reads (docs/adr/0180, D5): each list a slice of its
/// entries' parts within its bound, each body its own parts in place and
/// each byte string a run of slices. A consumer's value is read into it
/// by [`Self::of`], the one way it reaches the encode.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecZenohResponseParts<'a> {
    /// The `header` field.
    pub header: u8,
    /// The `request_id` field.
    pub request_id: u64,
    /// The `key_id` field.
    pub key_id: u32,
    /// The `suffix` field.
    pub suffix: ::sce_forge_runtime::codec::Maybe<::sce_forge_runtime::codec::Text<'a, 65535>>,
    /// The `extensions` field.
    pub extensions: ::sce_forge_runtime::codec::Maybe<::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameSlice<'a, super::codec_zenoh_ext_entry::CodecZenohExtEntryParts<'a>>, { usize::MAX }, 1>>,
    /// The arm of the variant this value holds.
    pub body: CodecZenohResponsePartsBody<'a>,
}

/// The fields of [`CodecZenohResponseParts`] beside the arm of the variant, in the same
/// types: what the entry of an arm is handed with that arm's body
/// (docs/adr/0171).
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecZenohResponseEnvelopeParts<'a> {
    /// The `header` field.
    pub header: u8,
    /// The `request_id` field.
    pub request_id: u64,
    /// The `key_id` field.
    pub key_id: u32,
    /// The `suffix` field.
    pub suffix: ::sce_forge_runtime::codec::Maybe<::sce_forge_runtime::codec::Text<'a, 65535>>,
    /// The `extensions` field.
    pub extensions: ::sce_forge_runtime::codec::Maybe<::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameSlice<'a, super::codec_zenoh_ext_entry::CodecZenohExtEntryParts<'a>>, { usize::MAX }, 1>>,
}

impl<'a> ::sce_forge_runtime::__private::Form for CodecZenohResponseParts<'a> {}

impl<'a> ::sce_forge_runtime::__private::Form for CodecZenohResponseEnvelopeParts<'a> {}

impl<'a> CodecZenohResponseEnvelopeForm for CodecZenohResponseParts<'a> {
    fn header(&self) -> u8 {
        self.header
    }
    fn request_id(&self) -> u64 {
        self.request_id
    }
    fn key_id(&self) -> u32 {
        self.key_id
    }
    fn suffix(&self) -> Option<::sce_forge_runtime::codec::Text<'_, 65535>> {
        self.suffix.as_option().copied()
    }
    fn extensions(&self) -> Option<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_zenoh_ext_entry::CodecZenohExtEntryForm> + Clone, { usize::MAX }, 1>> {
        self.extensions.as_option().map(|_l| _l.iter())
    }
}

impl<'a> CodecZenohResponseForm for CodecZenohResponseParts<'a> {
    fn body(&self) -> CodecZenohResponseVariantForm<'_, impl super::codec_zenoh_reply::CodecZenohReplyForm, impl super::codec_zenoh_err::CodecZenohErrForm, impl super::codec_zenoh_reply::CodecZenohReplyForm> {
        match &self.body {
            CodecZenohResponsePartsBody::CodecZenohReply(_b) => CodecZenohResponseVariantForm::CodecZenohReply(_b),
            CodecZenohResponsePartsBody::CodecZenohErr(_b) => CodecZenohResponseVariantForm::CodecZenohErr(_b),
            CodecZenohResponsePartsBody::Default { tag, body } => CodecZenohResponseVariantForm::Default { tag: *tag, body },
        }
    }
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecZenohResponseOverrides) -> Result<(), K::Error> {
        CodecZenohResponseWire::write_printed_in(self, w, over)
    }
}

impl<'a> CodecZenohResponseEnvelopeForm for CodecZenohResponseEnvelopeParts<'a> {
    fn header(&self) -> u8 {
        self.header
    }
    fn request_id(&self) -> u64 {
        self.request_id
    }
    fn key_id(&self) -> u32 {
        self.key_id
    }
    fn suffix(&self) -> Option<::sce_forge_runtime::codec::Text<'_, 65535>> {
        self.suffix.as_option().copied()
    }
    fn extensions(&self) -> Option<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_zenoh_ext_entry::CodecZenohExtEntryForm> + Clone, { usize::MAX }, 1>> {
        self.extensions.as_option().map(|_l| _l.iter())
    }
}

#[allow(dead_code)]
impl<'a> CodecZenohResponseParts<'a> {
    /// The parts of what `src` says, each accessor of [`CodecZenohResponseSource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecZenohResponseSource + ?Sized>(src: &'a S) -> Self {
        Self {
            header: src.header(),
            request_id: src.request_id(),
            key_id: src.key_id(),
            suffix: src.suffix().into(),
            extensions: src.extensions().into(),
            body: src.body(),
        }
    }

    /// Encode the parts into the caller-owned sink: the bytes the codec's
    /// `encode` writes for the value they hold, by the form the build gives
    /// the codec.
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecZenohResponseWire::encode_form(self, w)
    }
}

#[allow(dead_code)]
impl<'a> CodecZenohResponseEnvelopeParts<'a> {
    /// The parts of what `src` says, each accessor of [`CodecZenohResponseEnvelopeSource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecZenohResponseEnvelopeSource + ?Sized>(src: &'a S) -> Self {
        Self {
            header: src.header(),
            request_id: src.request_id(),
            key_id: src.key_id(),
            suffix: src.suffix().into(),
            extensions: src.extensions().into(),
        }
    }
}

impl<S: CodecZenohResponseWrite> ::sce_forge_runtime::__private::Form for CodecZenohResponseOwned<S> {}

impl<S: CodecZenohResponseWrite> CodecZenohResponseEnvelopeForm for CodecZenohResponseOwned<S> {
    fn header(&self) -> u8 {
        self.header
    }
    fn request_id(&self) -> u64 {
        self.request_id
    }
    fn key_id(&self) -> u32 {
        self.key_id
    }
    fn suffix(&self) -> Option<::sce_forge_runtime::codec::Text<'_, 65535>> {
        self.suffix.as_option().map(::sce_forge_runtime::codec::Bounded::as_text)
    }
    fn extensions(&self) -> Option<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_zenoh_ext_entry::CodecZenohExtEntryForm> + Clone, { usize::MAX }, 1>> {
        self.extensions.as_option().map(|_l| _l.list_iter())
    }
}

impl<S: CodecZenohResponseWrite> CodecZenohResponseForm for CodecZenohResponseOwned<S> {
    fn body(&self) -> CodecZenohResponseVariantForm<'_, impl super::codec_zenoh_reply::CodecZenohReplyForm, impl super::codec_zenoh_err::CodecZenohErrForm, impl super::codec_zenoh_reply::CodecZenohReplyForm> {
        match &self.body {
            CodecZenohResponseOwnedVariant::CodecZenohReply(_b) => CodecZenohResponseVariantForm::CodecZenohReply(_b),
            CodecZenohResponseOwnedVariant::CodecZenohErr(_b) => CodecZenohResponseVariantForm::CodecZenohErr(_b),
            CodecZenohResponseOwnedVariant::Default { tag, body } => CodecZenohResponseVariantForm::Default { tag: *tag, body },
        }
    }
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecZenohResponseOverrides) -> Result<(), K::Error> {
        CodecZenohResponseWire::write_printed_in(self, w, over)
    }
}

impl<'a> ::sce_forge_runtime::__private::Form for CodecZenohResponseView<'a> {}

impl<'a> CodecZenohResponseEnvelopeForm for CodecZenohResponseView<'a> {
    fn header(&self) -> u8 {
        self.header
    }
    fn request_id(&self) -> u64 {
        self.request_id
    }
    fn key_id(&self) -> u32 {
        self.key_id
    }
    fn suffix(&self) -> Option<::sce_forge_runtime::codec::Text<'_, 65535>> {
        self.suffix.as_option().copied()
    }
    fn extensions(&self) -> Option<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_zenoh_ext_entry::CodecZenohExtEntryForm> + Clone, { usize::MAX }, 1>> {
        self.extensions.as_option().map(|_l| _l.iter())
    }
}

impl<'a> CodecZenohResponseForm for CodecZenohResponseView<'a> {
    fn body(&self) -> CodecZenohResponseVariantForm<'_, impl super::codec_zenoh_reply::CodecZenohReplyForm, impl super::codec_zenoh_err::CodecZenohErrForm, impl super::codec_zenoh_reply::CodecZenohReplyForm> {
        match &self.body {
            CodecZenohResponseViewVariant::CodecZenohReply(_b) => CodecZenohResponseVariantForm::CodecZenohReply(_b),
            CodecZenohResponseViewVariant::CodecZenohErr(_b) => CodecZenohResponseVariantForm::CodecZenohErr(_b),
            CodecZenohResponseViewVariant::Default { tag, body } => CodecZenohResponseVariantForm::Default { tag: *tag, body },
        }
    }
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecZenohResponseOverrides) -> Result<(), K::Error> {
        CodecZenohResponseWire::write_printed_in(self, w, over)
    }
}

/// The codec `CodecZenohResponse` itself: what writes a form of its value (its value,
/// its view or its parts, [`CodecZenohResponseParts`]), holding no value and naming no
/// storage profile. A parent and every form write through it, so a
/// profile that cannot hold some field is never asked for here
/// (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecZenohResponseWire;

#[allow(dead_code)]
impl CodecZenohResponseWire {
    /// Encode the value `src` holds into the caller-owned sink: the bytes
    /// `CodecZenohResponse::encode` writes for it. A length, a count or a gate flag is
    /// computed from what
    /// `src` holds. Every value `src` can hold has a frame, so the
    /// only error is the sink's (docs/adr/0065).
    pub fn encode_form<S: CodecZenohResponseForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed(src, w)
    }

    /// The tag of the arm `src` holds ([`CodecZenohResponseVariantForm::tag`]).
    pub fn tag_of<S: CodecZenohResponseForm + ?Sized>(src: &S) -> u8 {
        src.body().tag()
    }

    /// [`Self::encode_form`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_printed<S: CodecZenohResponseForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed_in(src, w, &CodecZenohResponseOverrides::default())
    }

    /// [`Self::write_printed`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_printed_in<S: CodecZenohResponseForm + ?Sized, K: SceSink>(src: &S, w: &mut K, over: &CodecZenohResponseOverrides) -> Result<(), K::Error> {
        Self::write_envelope(src.header(), src.request_id(), src.key_id(), src.suffix(), src.extensions(), w, over)?;
        match src.body() {
            CodecZenohResponseVariantForm::CodecZenohReply(_b) => super::codec_zenoh_reply::CodecZenohReplyForm::write_form(_b, w)?,
            CodecZenohResponseVariantForm::CodecZenohErr(_b) => super::codec_zenoh_err::CodecZenohErrForm::write_form(_b, w)?,
            CodecZenohResponseVariantForm::Default { body: _b, .. } => super::codec_zenoh_reply::CodecZenohReplyForm::write_form(_b, w)?,
        }
        Ok(())
    }

    /// The writes [`Self::write_printed_in`] makes before the body of the arm
    /// `src` holds, over the fields they read, each handed in as `src`
    /// returned it: one copy for the values whose fields have these types,
    /// whatever arm each holds (docs/adr/0126).
    #[inline(never)]
    fn write_envelope<K: SceSink>(_s_header: u8, _s_request_id: u64, _s_key_id: u32, _s_suffix: Option<::sce_forge_runtime::codec::Text<'_, 65535>>, _s_extensions: Option<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_zenoh_ext_entry::CodecZenohExtEntryForm> + Clone, { usize::MAX }, 1>>, w: &mut K, over: &CodecZenohResponseOverrides) -> Result<(), K::Error> {
        let _k_extensions: usize = _s_extensions.clone().map_or(0, |_l| _l.len());
        let _p_header_n_0: bool = _s_suffix.is_some();
        let _p_header_z_0: bool = _s_extensions.clone().is_some();
        let _n_d_suffix_len_0: usize = match _s_suffix {
            Some(_v) => _v.len(),
            None => 0,
        };
        let _f_d_suffix_len: Option<usize> = if _s_suffix.is_some() { Some(_n_d_suffix_len_0) } else { None };
        let _d_suffix_len: u64 = ::sce_forge_runtime::codec::widen_usize(_f_d_suffix_len.unwrap_or(0));
        let mut _c_header: u8 = (((_s_header & !0x20) | (u8::from(_p_header_n_0) << 5)) & !0x80) | (u8::from(_p_header_z_0) << 7);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x40) | (u8::from(_o) << 6);
        }
        w.write_u8(_c_header)?;
        w.write_vle_u64(_s_request_id)?;
        w.write_vle_u32(_s_key_id)?;
        if (_c_header & 0x20) != 0 {
            w.write_vle_u64(_d_suffix_len)?;
        }
        if let Some(_v) = _s_suffix {
            w.write_bytes(_v.into_inner().as_bytes())?;
        }
        if let Some(_v) = _s_extensions.clone() {
            for (_i, _e) in _v.enumerate() {
                super::codec_zenoh_ext_entry::CodecZenohExtEntryForm::write_form_in(&_e, w, &super::codec_zenoh_ext_entry::CodecZenohExtEntryOverrides::header_z(_i + 1 < _k_extensions))?;
            }
        }
        Ok(())
    }

    /// The bytes [`Self::encode_form`] writes for `src`, found without
    /// writing them: the sum of the widths of its fields, each codec it
    /// holds by its own `size_of` (docs/adr/0200).
    #[inline]
    pub fn size_of<S: CodecZenohResponseForm + ?Sized>(src: &S) -> usize {
        Self::size_of_in(src, &CodecZenohResponseOverrides::default())
    }

    /// [`Self::size_of`] with the flags a parent sets in place of the
    /// ones `src` holds, the size of `write_printed_in`.
    #[allow(unused_variables, unused_assignments)]
    pub fn size_of_in<S: CodecZenohResponseForm + ?Sized>(src: &S, over: &CodecZenohResponseOverrides) -> usize {
        let mut _n: usize = 0;
        let _k_extensions: usize = src.extensions().map_or(0, |_l| _l.len());
        let _p_header_n_0: bool = src.suffix().is_some();
        let _p_header_z_0: bool = src.extensions().is_some();
        let _n_d_suffix_len_0: usize = match src.suffix() {
            Some(_v) => _v.len(),
            None => 0,
        };
        let _f_d_suffix_len: Option<usize> = if src.suffix().is_some() { Some(_n_d_suffix_len_0) } else { None };
        let _d_suffix_len: u64 = ::sce_forge_runtime::codec::widen_usize(_f_d_suffix_len.unwrap_or(0));
        let mut _c_header: u8 = (((src.header() & !0x20) | (u8::from(_p_header_n_0) << 5)) & !0x80) | (u8::from(_p_header_z_0) << 7);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x40) | (u8::from(_o) << 6);
        }
        _n += 1;
        _n += ::sce_forge_runtime::codec::vle_width(src.request_id(), 64);
        _n += ::sce_forge_runtime::codec::vle_width(u64::from(src.key_id()), 32);
        if (_c_header & 0x20) != 0 {
            _n += ::sce_forge_runtime::codec::vle_width(_d_suffix_len, 64);
        }
        if let Some(_v) = src.suffix() {
            _n += _v.into_inner().len();
        }
        if let Some(_v) = src.extensions() {
            for (_i, _e) in _v.enumerate() {
                _n += super::codec_zenoh_ext_entry::CodecZenohExtEntryWire::size_of_in(&_e, &super::codec_zenoh_ext_entry::CodecZenohExtEntryOverrides::header_z(_i + 1 < _k_extensions));
            }
        }
        _n += match src.body() {
            CodecZenohResponseVariantForm::CodecZenohReply(_b) => super::codec_zenoh_reply::CodecZenohReplyWire::size_of(_b),
            CodecZenohResponseVariantForm::CodecZenohErr(_b) => super::codec_zenoh_err::CodecZenohErrWire::size_of(_b),
            CodecZenohResponseVariantForm::Default { body: _b, .. } => super::codec_zenoh_reply::CodecZenohReplyWire::size_of(_b),
        };
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecZenohResponsePartsBody::CodecZenohReply`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_reply<K: SceSink>(src: &CodecZenohResponseEnvelopeParts<'_>, body: &super::codec_zenoh_reply::CodecZenohReplyParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_reply(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_reply`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_reply<K: SceSink>(src: &CodecZenohResponseEnvelopeParts<'_>, body: &super::codec_zenoh_reply::CodecZenohReplyParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_reply_in(src, body, w, &CodecZenohResponseOverrides::default())
    }

    /// [`Self::write_codec_zenoh_reply`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_zenoh_reply_in<K: SceSink>(src: &CodecZenohResponseEnvelopeParts<'_>, body: &super::codec_zenoh_reply::CodecZenohReplyParts<'_>, w: &mut K, over: &CodecZenohResponseOverrides) -> Result<(), K::Error> {
        Self::write_envelope(src.header(), src.request_id(), src.key_id(), src.suffix(), src.extensions(), w, over)?;
        super::codec_zenoh_reply::CodecZenohReplyForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_reply`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_reply(src: &CodecZenohResponseEnvelopeParts<'_>, body: &super::codec_zenoh_reply::CodecZenohReplyParts<'_>) -> usize {
        let over = &CodecZenohResponseOverrides::default();
        let mut _n: usize = 0;
        let _k_extensions: usize = src.extensions().map_or(0, |_l| _l.len());
        let _p_header_n_0: bool = src.suffix().is_some();
        let _p_header_z_0: bool = src.extensions().is_some();
        let _n_d_suffix_len_0: usize = match src.suffix() {
            Some(_v) => _v.len(),
            None => 0,
        };
        let _f_d_suffix_len: Option<usize> = if src.suffix().is_some() { Some(_n_d_suffix_len_0) } else { None };
        let _d_suffix_len: u64 = ::sce_forge_runtime::codec::widen_usize(_f_d_suffix_len.unwrap_or(0));
        let mut _c_header: u8 = (((src.header() & !0x20) | (u8::from(_p_header_n_0) << 5)) & !0x80) | (u8::from(_p_header_z_0) << 7);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x40) | (u8::from(_o) << 6);
        }
        _n += 1;
        _n += ::sce_forge_runtime::codec::vle_width(src.request_id(), 64);
        _n += ::sce_forge_runtime::codec::vle_width(u64::from(src.key_id()), 32);
        if (_c_header & 0x20) != 0 {
            _n += ::sce_forge_runtime::codec::vle_width(_d_suffix_len, 64);
        }
        if let Some(_v) = src.suffix() {
            _n += _v.into_inner().len();
        }
        if let Some(_v) = src.extensions() {
            for (_i, _e) in _v.enumerate() {
                _n += super::codec_zenoh_ext_entry::CodecZenohExtEntryWire::size_of_in(&_e, &super::codec_zenoh_ext_entry::CodecZenohExtEntryOverrides::header_z(_i + 1 < _k_extensions));
            }
        }
        _n += super::codec_zenoh_reply::CodecZenohReplyWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecZenohResponsePartsBody::CodecZenohErr`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_err<K: SceSink>(src: &CodecZenohResponseEnvelopeParts<'_>, body: &super::codec_zenoh_err::CodecZenohErrParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_err(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_err`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_err<K: SceSink>(src: &CodecZenohResponseEnvelopeParts<'_>, body: &super::codec_zenoh_err::CodecZenohErrParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_err_in(src, body, w, &CodecZenohResponseOverrides::default())
    }

    /// [`Self::write_codec_zenoh_err`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_zenoh_err_in<K: SceSink>(src: &CodecZenohResponseEnvelopeParts<'_>, body: &super::codec_zenoh_err::CodecZenohErrParts<'_>, w: &mut K, over: &CodecZenohResponseOverrides) -> Result<(), K::Error> {
        Self::write_envelope(src.header(), src.request_id(), src.key_id(), src.suffix(), src.extensions(), w, over)?;
        super::codec_zenoh_err::CodecZenohErrForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_err`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_err(src: &CodecZenohResponseEnvelopeParts<'_>, body: &super::codec_zenoh_err::CodecZenohErrParts<'_>) -> usize {
        let over = &CodecZenohResponseOverrides::default();
        let mut _n: usize = 0;
        let _k_extensions: usize = src.extensions().map_or(0, |_l| _l.len());
        let _p_header_n_0: bool = src.suffix().is_some();
        let _p_header_z_0: bool = src.extensions().is_some();
        let _n_d_suffix_len_0: usize = match src.suffix() {
            Some(_v) => _v.len(),
            None => 0,
        };
        let _f_d_suffix_len: Option<usize> = if src.suffix().is_some() { Some(_n_d_suffix_len_0) } else { None };
        let _d_suffix_len: u64 = ::sce_forge_runtime::codec::widen_usize(_f_d_suffix_len.unwrap_or(0));
        let mut _c_header: u8 = (((src.header() & !0x20) | (u8::from(_p_header_n_0) << 5)) & !0x80) | (u8::from(_p_header_z_0) << 7);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x40) | (u8::from(_o) << 6);
        }
        _n += 1;
        _n += ::sce_forge_runtime::codec::vle_width(src.request_id(), 64);
        _n += ::sce_forge_runtime::codec::vle_width(u64::from(src.key_id()), 32);
        if (_c_header & 0x20) != 0 {
            _n += ::sce_forge_runtime::codec::vle_width(_d_suffix_len, 64);
        }
        if let Some(_v) = src.suffix() {
            _n += _v.into_inner().len();
        }
        if let Some(_v) = src.extensions() {
            for (_i, _e) in _v.enumerate() {
                _n += super::codec_zenoh_ext_entry::CodecZenohExtEntryWire::size_of_in(&_e, &super::codec_zenoh_ext_entry::CodecZenohExtEntryOverrides::header_z(_i + 1 < _k_extensions));
            }
        }
        _n += super::codec_zenoh_err::CodecZenohErrWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the default arm, whose tag is `tag`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_default<K: SceSink>(src: &CodecZenohResponseEnvelopeParts<'_>, tag: CodecZenohResponseUnknownTag, body: &super::codec_zenoh_reply::CodecZenohReplyParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_default(src, tag, body, w)
    }

    /// [`Self::encode_default`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_default<K: SceSink>(src: &CodecZenohResponseEnvelopeParts<'_>, tag: CodecZenohResponseUnknownTag, body: &super::codec_zenoh_reply::CodecZenohReplyParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_default_in(src, tag, body, w, &CodecZenohResponseOverrides::default())
    }

    /// [`Self::write_default`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_default_in<K: SceSink>(src: &CodecZenohResponseEnvelopeParts<'_>, tag: CodecZenohResponseUnknownTag, body: &super::codec_zenoh_reply::CodecZenohReplyParts<'_>, w: &mut K, over: &CodecZenohResponseOverrides) -> Result<(), K::Error> {
        let _ = tag;
        Self::write_envelope(src.header(), src.request_id(), src.key_id(), src.suffix(), src.extensions(), w, over)?;
        super::codec_zenoh_reply::CodecZenohReplyForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_default`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_default(src: &CodecZenohResponseEnvelopeParts<'_>, tag: CodecZenohResponseUnknownTag, body: &super::codec_zenoh_reply::CodecZenohReplyParts<'_>) -> usize {
        let _ = tag;
        let over = &CodecZenohResponseOverrides::default();
        let mut _n: usize = 0;
        let _k_extensions: usize = src.extensions().map_or(0, |_l| _l.len());
        let _p_header_n_0: bool = src.suffix().is_some();
        let _p_header_z_0: bool = src.extensions().is_some();
        let _n_d_suffix_len_0: usize = match src.suffix() {
            Some(_v) => _v.len(),
            None => 0,
        };
        let _f_d_suffix_len: Option<usize> = if src.suffix().is_some() { Some(_n_d_suffix_len_0) } else { None };
        let _d_suffix_len: u64 = ::sce_forge_runtime::codec::widen_usize(_f_d_suffix_len.unwrap_or(0));
        let mut _c_header: u8 = (((src.header() & !0x20) | (u8::from(_p_header_n_0) << 5)) & !0x80) | (u8::from(_p_header_z_0) << 7);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x40) | (u8::from(_o) << 6);
        }
        _n += 1;
        _n += ::sce_forge_runtime::codec::vle_width(src.request_id(), 64);
        _n += ::sce_forge_runtime::codec::vle_width(u64::from(src.key_id()), 32);
        if (_c_header & 0x20) != 0 {
            _n += ::sce_forge_runtime::codec::vle_width(_d_suffix_len, 64);
        }
        if let Some(_v) = src.suffix() {
            _n += _v.into_inner().len();
        }
        if let Some(_v) = src.extensions() {
            for (_i, _e) in _v.enumerate() {
                _n += super::codec_zenoh_ext_entry::CodecZenohExtEntryWire::size_of_in(&_e, &super::codec_zenoh_ext_entry::CodecZenohExtEntryOverrides::header_z(_i + 1 < _k_extensions));
            }
        }
        _n += super::codec_zenoh_reply::CodecZenohReplyWire::size_of(body);
        _n
    }
}

impl<S: CodecZenohResponseForm + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S> for CodecZenohResponseWire {
    type Error<E> = E;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> where CodecError: From<K::Error> {
        <S as CodecZenohResponseForm>::write_form(src, w)
    }

    #[inline]
    fn size(src: &S) -> Result<usize, Self::Error<::core::convert::Infallible>> {
        Ok(Self::size_of(src))
    }
}

#[allow(dead_code)]
impl CodecZenohResponseWire {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: CodecZenohResponseForm + ?Sized>(src: &S) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: CodecZenohResponseForm + ?Sized>(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        <S as CodecZenohResponseForm>::write_form(src, &mut sink)?;
        Ok(sink.position())
    }
}


// ── View (ADR 0049) ──────────────────────────────────────────────────
/// What a read of `CodecZenohResponseView` asks of the hook it shows each chain entry to
/// (docs/adr/0171): a `ChainHook` of the entry of every chain the read reaches, this
/// codec's and those of every codec it reads. Every type that is all of them is one,
/// `()` among them. The view's table shows each entry it reads to the `ChainHook` of
/// the entry's type, which the trait answers (docs/adr/0180, D4).
#[allow(dead_code)]
pub trait CodecZenohResponseHook<'f>: ::sce_forge_runtime::codec::ChainHook<'f, super::codec_zenoh_ext_entry::CodecZenohExtEntryView<'f>> + super::codec_zenoh_ext_entry::CodecZenohExtEntryHook<'f> + super::codec_zenoh_reply::CodecZenohReplyHook<'f> + super::codec_zenoh_err::CodecZenohErrHook<'f> {
    /// Whether the `ChainHook` of the type of `entry`, an entry the view's table
    /// reads, judges the entries of a chain by what it admits; `None` for an entry
    /// of a type no chain the read reaches holds.
    #[doc(hidden)]
    fn table_admits(&self, entry: &'static ::sce_forge_runtime::table::TableKey) -> Option<bool> {
        if let Some(admits) = <Self as super::codec_zenoh_ext_entry::CodecZenohExtEntryHook<'f>>::table_admits(self, entry) {
            return Some(admits);
        }
        if let Some(admits) = <Self as super::codec_zenoh_reply::CodecZenohReplyHook<'f>>::table_admits(self, entry) {
            return Some(admits);
        }
        if let Some(admits) = <Self as super::codec_zenoh_err::CodecZenohErrHook<'f>>::table_admits(self, entry) {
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
        if let Some(shown) = <Self as super::codec_zenoh_ext_entry::CodecZenohExtEntryHook<'f>>::show_table_entry(self, site, bytes, entry) {
            return Some(shown);
        }
        if let Some(shown) = <Self as super::codec_zenoh_reply::CodecZenohReplyHook<'f>>::show_table_entry(self, site, bytes, entry) {
            return Some(shown);
        }
        if let Some(shown) = <Self as super::codec_zenoh_err::CodecZenohErrHook<'f>>::show_table_entry(self, site, bytes, entry) {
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
        if let Some(set) = <Self as super::codec_zenoh_ext_entry::CodecZenohExtEntryHook<'f>>::table_admission(self, entry, site) {
            return Some(set);
        }
        if let Some(set) = <Self as super::codec_zenoh_reply::CodecZenohReplyHook<'f>>::table_admission(self, entry, site) {
            return Some(set);
        }
        if let Some(set) = <Self as super::codec_zenoh_err::CodecZenohErrHook<'f>>::table_admission(self, entry, site) {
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
        <Self as super::codec_zenoh_ext_entry::CodecZenohExtEntryHook<'f>>::table_refused(self, entry, site, refused)
            || <Self as super::codec_zenoh_reply::CodecZenohReplyHook<'f>>::table_refused(self, entry, site, refused)
            || <Self as super::codec_zenoh_err::CodecZenohErrHook<'f>>::table_refused(self, entry, site, refused)
    }
}

impl<'f, H: ?Sized> CodecZenohResponseHook<'f> for H where H: ::sce_forge_runtime::codec::ChainHook<'f, super::codec_zenoh_ext_entry::CodecZenohExtEntryView<'f>> + super::codec_zenoh_ext_entry::CodecZenohExtEntryHook<'f> + super::codec_zenoh_reply::CodecZenohReplyHook<'f> + super::codec_zenoh_err::CodecZenohErrHook<'f> {}

/// A `CodecZenohResponseHook` as the hook the table of `CodecZenohResponseView` shows each chain entry to
/// (docs/adr/0180, D4): each entry is shown to the `ChainHook` of its type, as the
/// printed read shows it, and judged by what its chain admits where that hook reads
/// as a participant.
#[allow(dead_code)]
pub struct CodecZenohResponseTableHook<'h, H: ?Sized>(pub &'h mut H);

impl<'f, H: ?Sized + CodecZenohResponseHook<'f>> ::sce_forge_runtime::table::TableHook<'f> for CodecZenohResponseTableHook<'_, H> {
    fn admits(&self, entry: &'static ::sce_forge_runtime::table::TableKey) -> bool {
        <H as CodecZenohResponseHook<'f>>::table_admits(self.0, entry).unwrap_or(true)
    }

    fn entry(
        &mut self,
        site: ::sce_forge_runtime::codec::ChainSite,
        bytes: &'f [u8],
        entry: ::sce_forge_runtime::table::ShownEntry<'_, 'f>,
    ) -> Result<(), ::sce_forge_runtime::codec::EntryRefused> {
        <H as CodecZenohResponseHook<'f>>::show_table_entry(self.0, site, bytes, entry).unwrap_or(Ok(()))
    }

    fn admission(
        &self,
        entry: &'static ::sce_forge_runtime::table::TableKey,
        site: ::sce_forge_runtime::codec::ChainSite,
    ) -> &'static ::sce_forge_runtime::codec::AdmissionSet {
        <H as CodecZenohResponseHook<'f>>::table_admission(self.0, entry, site)
            .unwrap_or(&::sce_forge_runtime::codec::AdmissionSet::DOCUMENT)
    }

    fn refused(
        &mut self,
        entry: &'static ::sce_forge_runtime::table::TableKey,
        site: ::sce_forge_runtime::codec::ChainSite,
        refused: ::sce_forge_runtime::codec::RefusedEntry,
    ) {
        <H as CodecZenohResponseHook<'f>>::table_refused(self.0, entry, site, refused);
    }
}

/// How a list of `CodecZenohResponse` reads its entries when it carries nothing from one
/// entry to the next: one walk for every such list of every codec.
#[allow(dead_code)]
pub struct CodecZenohResponseWalk;

impl ::sce_forge_runtime::codec::ListWalk<0> for CodecZenohResponseWalk {
    type Entry<'b> = CodecZenohResponseView<'b>;

    #[inline(always)]
    fn read<'b>(_r: &mut SceReader<'b>, _a: &[u8; 0]) -> Self::Entry<'b> {
        CodecZenohResponseView::read_with(_r, &mut ())
    }

    fn advance(_e: &Self::Entry<'_>, _s: &mut [u8; 0]) {  }
}

impl<'f, H: CodecZenohResponseHook<'f>> ::sce_forge_runtime::codec::ListWalkWith<'f, H, 0> for CodecZenohResponseWalk {
    #[inline(always)]
    fn read_with(_r: &mut SceReader<'f>, _a: &[u8; 0], _h: &mut H) -> Self::Entry<'f> {
        CodecZenohResponseView::read_with(_r, _h)
    }
}

/// The number each carrier of `CodecZenohResponse` holds, by its place among its
/// fields: what the scan of a chain of it reads its rule's ranges off
/// (docs/adr/0173).
impl<'a> ::sce_forge_runtime::codec::EntryCarriers for CodecZenohResponseView<'a> {
    #[inline]
    fn carrier(&self, field: u8) -> u64 {
        match field {
            0 => u64::from(self.header),
            _ => 0,
        }
    }
}
// `CodecZenohResponseView` is what a decode of `CodecZenohResponse` learned, not a
// copy of what the wire repeated: a scalar, a string or a bytes field is held
// as `CodecZenohResponse` holds it, an embedded body or a variant arm as its
// own view, and a bounded list as the frame it was read from, how many entries
// it holds and what a walk needs to read them again (`ListView`). Its size
// depends on the number of fields and not on any `sce:max-count`, so moving
// one copies a few words however long its lists may be. `decode` refuses the
// frames `CodecZenohResponse::decode` refuses, with the same error: the entries
// are decoded once to check them, and a walk afterwards cannot fail.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq)]
pub enum CodecZenohResponseViewVariant<'a> {
    CodecZenohReply(CodecZenohReplyView<'a>),
    CodecZenohErr(CodecZenohErrView<'a>),
    Default {
        tag: CodecZenohResponseUnknownTag,
        body: CodecZenohReplyView<'a>,
    },
}

impl<'a> Default for CodecZenohResponseViewVariant<'a> {
    fn default() -> Self {
        Self::CodecZenohReply(CodecZenohReplyView::default())
    }
}

/// The site the entries of the chain `extensions` are shown to a hook at
/// (docs/adr/0130), which a hook that tells its chains apart names rather
/// than spells (docs/adr/0199, D6).
pub const CODEC_ZENOH_RESPONSE_EXTENSIONS_SITE: ::sce_forge_runtime::codec::ChainSite = ::sce_forge_runtime::codec::ChainSite { codec: "codec_zenoh_response", field: "extensions" };

/// How `extensions` reads its entries: the walk of every list of `CodecZenohExtEntryView` that
/// carries nothing from one entry to the next.
#[allow(dead_code)]
pub type CodecZenohResponseExtensionsWalk = super::codec_zenoh_ext_entry::CodecZenohExtEntryWalk;

/// How a view scans the chain `extensions` (docs/adr/0173): where it ends,
/// its depth, the bits of its entry's carrier that end it and the site its
/// entries are shown to a hook at, as data the runtime's one scan reads.
static CODEC_ZENOH_RESPONSE_EXTENSIONS_SCAN: ::sce_forge_runtime::codec::ChainScanTable = ::sce_forge_runtime::codec::ChainScanTable::new(
    CODEC_ZENOH_RESPONSE_EXTENSIONS_SITE,
    ::sce_forge_runtime::codec::ChainTable::new(
        ::sce_forge_runtime::codec::ChainEnd::Flag,
        None,
        ::sce_forge_runtime::codec::Span::range(7, 1),
        &[],
        0,
    ),
    0,
);
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
pub struct CodecZenohResponseView<'a> {
    pub header: u8,
    pub request_id: u64,
    pub key_id: u32,
    pub suffix_len: ::sce_forge_runtime::codec::Maybe<u64>,
    pub suffix: ::sce_forge_runtime::codec::Maybe<::sce_forge_runtime::codec::Text<'a, 65535>>,
    pub extensions: ::sce_forge_runtime::codec::Maybe<Bounded<ListView<'a, super::codec_zenoh_ext_entry::CodecZenohExtEntryWalk, 0>, { usize::MAX }, 1>>,
    pub body: CodecZenohResponseViewVariant<'a>,
}

impl<'a> Default for CodecZenohResponseView<'a> {
    fn default() -> Self {
        Self {
            header: 0x1bu8,
            request_id: Default::default(),
            key_id: Default::default(),
            suffix_len: Default::default(),
            suffix: Default::default(),
            extensions: Default::default(),
            body: CodecZenohResponseViewVariant::default(),
        }
    }
}

#[allow(dead_code)]
impl<'a> CodecZenohResponseView<'a> {
    /// A view with every field at its own type's [`Default`]: the destination
    /// [`Self::decode_into`] fills.
    pub fn new() -> Self {
        Self::default()
    }

    /// Decode the next frame from `cursor`: the bytes, the bounds and the
    /// errors of [`CodecZenohResponseIn::decode`], held as a view. On success the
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
    pub fn read(cursor: &mut SceReader<'a>) -> Self {
        Self::read_with(cursor, &mut ())
    }

    /// [`Self::read`], each entry of every chain the frame holds, this view's
    /// and those of every body it reads, shown to `_hook` right after the entry
    /// is read (docs/adr/0130). What the hook refuses is the frame's refusal.
    /// The hook is generic, so a read with `()` is [`Self::read`] itself. A
    /// view that embeds, dispatches to or lists this one reads it through this
    /// one function, out of line where the set reads it from two sites or more
    /// so that no site holds a copy (docs/adr/0136, docs/adr/0137).
    pub fn read_with<H: CodecZenohResponseHook<'a>>(cursor: &mut SceReader<'a>, _hook: &mut H) -> Self {
        // RFC §synth-5-B peek-byte / streaming-prefix:
        // streaming prefix decode (variable-length fields supported via
        // per-field present_if/tlv-chain/embed/repeat helpers). Peek-byte
        // mode additionally peeks the cursor's next byte for the variant
        // tag without advancing — the arm body decoder reads the peeked
        // byte as its own header byte (Zenoh response/request body MID
        // dispatch shape per network.c:347-364 + 220-235).
        let header = {
            let raw = cursor.take_array::<1>();
            raw[0]
        };
        let request_id = cursor.read_vle_u64();
        let key_id = cursor.read_vle_u32();
        let suffix_len = if (header & 0x20u8) != 0 {
            let _v = cursor.read_vle_u64();
            Some(_v)
        } else {
            None
        };
        let suffix = if let Some(_len) = suffix_len {
            if _len > 65535 {
                cursor.fail(CodecError::LengthOutOfRange);
            }
            let _n = _len as usize;
            let raw = cursor.take_slice(_n);
            Some(cursor.settle(core::str::from_utf8(raw).map_err(|_| CodecError::InvalidUtf8)))
        } else {
            None
        };
        let suffix = cursor.settle(suffix.map(|_v| ::sce_forge_runtime::codec::Bounded::new(::sce_forge_runtime::codec::FrameText::new(_v)).ok_or(CodecError::LengthOutOfRange)).transpose());
        #[allow(clippy::needless_late_init)]
        let extensions: Option<Bounded<ListView<'a, super::codec_zenoh_ext_entry::CodecZenohExtEntryWalk, 0>, { usize::MAX }, 1>>;
        if (header & 0x80u8) != 0 {
            let _rest = cursor.rest();
            let ::sce_forge_runtime::codec::ChainScanned { count: _count, .. } = ::sce_forge_runtime::codec::walk_chain_with::<super::codec_zenoh_ext_entry::CodecZenohExtEntryWalk, _, _, 0>(cursor, &CODEC_ZENOH_RESPONSE_EXTENSIONS_SCAN, _hook, ::sce_forge_runtime::codec::ChainScan { args: [] }, None);
            extensions = cursor.settle(Bounded::new(ListView::new(_rest, _count, [])).ok_or(CodecError::TooManyElements).map(Some));
        } else {
            extensions = None;
        }
        let _peek = cursor.peek_u8();
        // Dispatch on the tag field; each arm reads its body's view as a value
        // from the reader and is made of it once, so no arm is installed
        // holding a default body before its body is read (docs/adr/0128). The
        // default arm (when declared) carries the runtime tag value so encode
        // can round-trip it back onto the wire.
        let body = match _peek & 0x1F {
            4u8 => CodecZenohResponseViewVariant::CodecZenohReply(CodecZenohReplyView::read_with(cursor, _hook)),
            5u8 => CodecZenohResponseViewVariant::CodecZenohErr(CodecZenohErrView::read_with(cursor, _hook)),
            other => CodecZenohResponseViewVariant::Default {
                tag: CodecZenohResponseUnknownTag(other),
                body: CodecZenohReplyView::read_with(cursor, _hook),
            },
        };
        Self {
            header,
            request_id,
            key_id,
            suffix_len: suffix_len.into(),
            suffix: suffix.into(),
            extensions: extensions.into(),
            body,
        }

    }

    /// [`Self::read_into_with`] with `()` for the hook, which is shown
    /// nothing.
    pub fn read_into(cursor: &mut SceReader<'a>, _out: &mut Self) {
        Self::read_into_with(cursor, _out, &mut ());
    }

    /// [`Self::read_with`] into `_out`, the place the caller names
    /// (docs/adr/0227): each field is written there once and each body the
    /// view holds, an arm of its variant or an embedded body, is read where it
    /// stands in `_out`, in place where `_out` holds that arm or a present
    /// body already, as a destination read into frame after frame does, and
    /// otherwise read as a value and moved in once. No default is written
    /// first (docs/adr/0128). On a refusal `_out` holds what the reads made of
    /// the frame and is not to be read.
    pub fn read_into_with<H: CodecZenohResponseHook<'a>>(cursor: &mut SceReader<'a>, _out: &mut Self, _hook: &mut H) {
        // RFC §synth-5-B peek-byte / streaming-prefix:
        // streaming prefix decode (variable-length fields supported via
        // per-field present_if/tlv-chain/embed/repeat helpers). Peek-byte
        // mode additionally peeks the cursor's next byte for the variant
        // tag without advancing — the arm body decoder reads the peeked
        // byte as its own header byte (Zenoh response/request body MID
        // dispatch shape per network.c:347-364 + 220-235).
        let header = {
            let raw = cursor.take_array::<1>();
            raw[0]
        };
        let request_id = cursor.read_vle_u64();
        let key_id = cursor.read_vle_u32();
        let suffix_len = if (header & 0x20u8) != 0 {
            let _v = cursor.read_vle_u64();
            Some(_v)
        } else {
            None
        };
        let suffix = if let Some(_len) = suffix_len {
            if _len > 65535 {
                cursor.fail(CodecError::LengthOutOfRange);
            }
            let _n = _len as usize;
            let raw = cursor.take_slice(_n);
            Some(cursor.settle(core::str::from_utf8(raw).map_err(|_| CodecError::InvalidUtf8)))
        } else {
            None
        };
        let suffix = cursor.settle(suffix.map(|_v| ::sce_forge_runtime::codec::Bounded::new(::sce_forge_runtime::codec::FrameText::new(_v)).ok_or(CodecError::LengthOutOfRange)).transpose());
        #[allow(clippy::needless_late_init)]
        let extensions: Option<Bounded<ListView<'a, super::codec_zenoh_ext_entry::CodecZenohExtEntryWalk, 0>, { usize::MAX }, 1>>;
        if (header & 0x80u8) != 0 {
            let _rest = cursor.rest();
            let ::sce_forge_runtime::codec::ChainScanned { count: _count, .. } = ::sce_forge_runtime::codec::walk_chain_with::<super::codec_zenoh_ext_entry::CodecZenohExtEntryWalk, _, _, 0>(cursor, &CODEC_ZENOH_RESPONSE_EXTENSIONS_SCAN, _hook, ::sce_forge_runtime::codec::ChainScan { args: [] }, None);
            extensions = cursor.settle(Bounded::new(ListView::new(_rest, _count, [])).ok_or(CodecError::TooManyElements).map(Some));
        } else {
            extensions = None;
        }
        let _peek = cursor.peek_u8();
        // Dispatch on the tag field; each arm reads its body's view where
        // `_out.body` holds it (docs/adr/0227): in place where it holds that
        // arm, as a destination read into frame after frame does, and as a
        // value moved in once where it holds another, so no arm is installed
        // holding a default body (docs/adr/0128). The default arm (when
        // declared) carries the runtime tag value so encode can round-trip it
        // back onto the wire.
        match _peek & 0x1F {
            4u8 => {
                if let CodecZenohResponseViewVariant::CodecZenohReply(_b) = &mut _out.body {
                    CodecZenohReplyView::read_into_with(cursor, _b, _hook);
                } else {
                    _out.body = CodecZenohResponseViewVariant::CodecZenohReply(CodecZenohReplyView::read_with(cursor, _hook));
                }
            }
            5u8 => {
                if let CodecZenohResponseViewVariant::CodecZenohErr(_b) = &mut _out.body {
                    CodecZenohErrView::read_into_with(cursor, _b, _hook);
                } else {
                    _out.body = CodecZenohResponseViewVariant::CodecZenohErr(CodecZenohErrView::read_with(cursor, _hook));
                }
            }
            other => {
                if let CodecZenohResponseViewVariant::Default { tag: _t, body: _b } = &mut _out.body {
                    *_t = CodecZenohResponseUnknownTag(other);
                    CodecZenohReplyView::read_into_with(cursor, _b, _hook);
                } else {
                    _out.body = CodecZenohResponseViewVariant::Default {
                        tag: CodecZenohResponseUnknownTag(other),
                        body: CodecZenohReplyView::read_with(cursor, _hook),
                    };
                }
            }
        }
        _out.header = header;
        _out.request_id = request_id;
        _out.key_id = key_id;
        _out.suffix_len = suffix_len.into();
        _out.suffix = suffix.into();
        _out.extensions = extensions.into();

    }

    /// [`Self::decode_into`] with each chain entry shown to `hook`
    /// ([`Self::read_into_with`]), read where `_out` stands
    /// (docs/adr/0227); the frame's verdict is the first refusal, the hook's
    /// among them.
    pub fn decode_with<H: CodecZenohResponseHook<'a>>(cursor: &mut SceCursor<'a>, _out: &mut Self, hook: &mut H) -> Result<(), CodecError> {
        cursor.read_frame(|cursor| Self::read_into_with(cursor, _out, hook))
    }

    /// Fill `_out`, the builder form [`CodecZenohResponseIn`] a sender fills and
    /// encodes, with what this view says: every field, each embedded body, the
    /// variant arm, and each list entry as the walk yields it, built in the
    /// destination where it will live. Fails only where the destination cannot
    /// hold it, which a destination of the same declared bounds does.
    // The name every view's method has (ADR 0049), which borrows because a
    // view is read, not consumed. Clippy leaves an exported method's name
    // alone; a crate that includes this module privately is asked to rename
    // it, and the one name is what lets a codec reach every view it holds.
    #[allow(clippy::wrong_self_convention)]
    pub fn into_builder<D>(&self, _out: &mut CodecZenohResponseIn<::sce_forge_runtime::codec::Lent<'a, D>>) -> Result<(), CodecError> where D: CodecZenohResponseLentStorage {
        _out.header = self.header;
        _out.request_id = self.request_id;
        _out.key_id = self.key_id;
        _out.suffix_len = self.suffix_len.clone();
        _out.suffix = self.suffix.clone();
        match self.extensions.as_option() {
            Some(_l) => _out.extensions.get_or_insert_with(::sce_forge_runtime::codec::Unfilled::unfilled).refill(|_vec| {
                    for _e in _l.iter() {
                        ::sce_forge_runtime::codec::SceList::try_push(_vec, Default::default())?;
                        if let Some(_slot) = ::sce_forge_runtime::codec::SceList::last_mut(_vec) {
                            _e.into_builder(_slot)?;
                        }
                    }
                    Ok(())
                })?,
            None => _out.extensions = Default::default(),
        }
        match &self.body {
            CodecZenohResponseViewVariant::CodecZenohReply(_b) => {
                _out.body = CodecZenohResponseVariantIn::CodecZenohReply(Default::default());
                if let CodecZenohResponseVariantIn::CodecZenohReply(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecZenohResponseViewVariant::CodecZenohErr(_b) => {
                _out.body = CodecZenohResponseVariantIn::CodecZenohErr(Default::default());
                if let CodecZenohResponseVariantIn::CodecZenohErr(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecZenohResponseViewVariant::Default { tag, body } => {
                _out.body = CodecZenohResponseVariantIn::Default {
                    tag: *tag,
                    body: Default::default(),
                };
                if let CodecZenohResponseVariantIn::Default { body: _o, .. } = &mut _out.body {
                    body.into_builder(_o)?;
                }
            }
        }
        Ok(())
    }


    /// Encode what this view says into the caller-owned sink: the bytes
    /// [`CodecZenohResponseIn::encode`] writes for the value [`Self::into_builder`]
    /// fills, written straight from the view, walking each list, without the
    /// builder. It writes the canonical wire, not the frame the view was decoded
    /// from, so a frame `decode` accepted in a form that is not canonical is
    /// not passed on as it came.
    pub fn encode<S: SceSink>(&self, w: &mut S) -> Result<(), S::Error> {
        CodecZenohResponseWire::encode_form(self, w)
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

    pub fn mid(&self) -> u8 {
        self.header & 0x1F
    }

    pub fn n(&self) -> bool {
        (self.header & 0x20) != 0
    }

    pub fn m(&self) -> bool {
        (self.header & 0x40) != 0
    }

    pub fn z(&self) -> bool {
        (self.header & 0x80) != 0
    }

}

// ── Owned projection (storage-parameterised native form) ─────────────
// `CodecZenohResponse<'a>` above is a zero-copy view borrowing the decode
// buffer. Consumers that persist a decoded value beyond the buffer's
// lifetime — including the self-contained bounded-collection that stores
// elements by value — call `.try_into_owned()` for this lifetime-free
// `CodecZenohResponseOwned`. The rkyv-style Archived(borrowed) ↔ native
// (owned) split, both generated from the one SCXML source (SSOT).
//
// The owned form is parameterised by a storage profile rather than fixed at
// build-configuration time: `CodecZenohResponseOwned<Heap>` holds growable
// containers with the declared capacities advisory, `CodecZenohResponseOwned<Inline>`
// holds every field inline at its declared capacity and never allocates, and
// both exist in the same binary. `CodecZenohResponseOwned` alone is the build's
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
// `let v: CodecZenohResponseOwned = CodecZenohResponseOwned { .. };`
// — because the fields reach the profile through its associated container
// types, which cannot be run backwards to recover the profile from a value.
// Naming it once is also what lets each field's container infer, so no call
// site repeats a capacity. A capacity is not in this file at all except as
// what `Inline` holds: a deployment answers for the same tags from its own.

#[allow(dead_code)]
impl<'a, D> CodecZenohResponseVariantIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecZenohResponseLentStorage {
    /// Deep-copy this borrowed variant body into its owned mirror at the
    /// given storage profile. Fallible because a borrowed arm body's own
    /// projection re-checks its declared capacities (the same bounds decode
    /// enforces) — on the growable profile no check can fire.
    pub fn try_into_owned_in<S: CodecZenohResponseFrom<'a>>(self) -> Result<CodecZenohResponseOwnedVariant<S>, CodecError> {
        Ok(match self {
            Self::CodecZenohReply(_b) => CodecZenohResponseOwnedVariant::CodecZenohReply(_b.try_into_owned_in::<S>()?),
            Self::CodecZenohErr(_b) => CodecZenohResponseOwnedVariant::CodecZenohErr(_b.try_into_owned_in::<S>()?),
            Self::Default { tag, body } => CodecZenohResponseOwnedVariant::Default { tag, body: body.try_into_owned_in::<S>()? },
        })
    }
}

#[allow(dead_code)]
impl<S: CodecZenohResponseStorage> CodecZenohResponseOwnedVariant<S> {
    /// Re-borrow this owned variant body back into its borrowed mirror —
    /// the inverse of the projection above. Reuses the borrowed view's
    /// single `encode`; the owned form deliberately carries no encode of
    /// its own.
    pub fn try_as_borrowed(&self) -> Result<CodecZenohResponseVariantIn<::sce_forge_runtime::codec::Lent<'_, S>>, CodecError> {
        let mut _out = Default::default();
        self.try_as_borrowed_into(&mut _out)?;
        Ok(_out)
    }

    /// [`Self::try_as_borrowed`] into a destination the caller
    /// owns: the active arm is installed in `_out` holding its body's default
    /// and that body is projected where it sits, so the arm body is never
    /// returned up through the variant wrapper.
    ///
    /// A bounded list moves by copying its whole declared capacity, so a
    /// projection that returns one copies the declared maximum at every layer
    /// it passes through. A caller on a path where that shows projects into a
    /// destination it owns. On `Err`, `_out` holds what was projected so far.
    pub fn try_as_borrowed_into<'o>(&'o self, _out: &mut CodecZenohResponseVariantIn<::sce_forge_runtime::codec::Lent<'o, S>>) -> Result<(), CodecError> {
        match self {
            CodecZenohResponseOwnedVariant::CodecZenohReply(_b) => {
                *_out = CodecZenohResponseVariantIn::CodecZenohReply(Default::default());
                if let CodecZenohResponseVariantIn::CodecZenohReply(_o) = _out {
                    _b.try_as_borrowed_into(_o)?;
                }
            }
            CodecZenohResponseOwnedVariant::CodecZenohErr(_b) => {
                *_out = CodecZenohResponseVariantIn::CodecZenohErr(Default::default());
                if let CodecZenohResponseVariantIn::CodecZenohErr(_o) = _out {
                    _b.try_as_borrowed_into(_o)?;
                }
            }
            CodecZenohResponseOwnedVariant::Default { tag, body } => {
                *_out = CodecZenohResponseVariantIn::Default { tag: *tag, body: Default::default() };
                if let CodecZenohResponseVariantIn::Default { body: _o, .. } = _out {
                    body.try_as_borrowed_into(_o)?;
                }
            }
        }
        Ok(())
    }
}

// The lent value at any profile `D` that holds its lists: what a decode of a
// frame gives where bytes and text borrow it, `CodecZenohResponse<'a>` being it
// at `Inline` (docs/adr/0077 §7).
#[allow(dead_code)]
impl<'a, D> CodecZenohResponseIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecZenohResponseLentStorage {
    /// Deep-copy this borrowed zero-copy view into an owned, lifetime-free
    /// [`CodecZenohResponseOwned`] held in the given storage profile. Call at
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
    pub fn try_into_owned_in<S: CodecZenohResponseFrom<'a>>(self) -> Result<CodecZenohResponseOwned<S>, CodecError> {
        Ok(CodecZenohResponseOwned {
            header: self.header,
            request_id: self.request_id,
            key_id: self.key_id,
            suffix_len: self.suffix_len,
            suffix: self.suffix.into_option().map(|_v| _v.store::<S, CodecZenohResponseSuffixField>()).transpose()?.into(),
            extensions: ::sce_forge_runtime::codec::try_collect_optional(self.extensions, |_e| _e.try_into_owned_in::<S>())?,
            body: self.body.try_into_owned_in::<S>()?,
        })
    }

    // No projection at the build's default profile: on the heap-free tier
    // that is `Inline`, which holds no field whose protocol states no bound
    // (docs/adr/0077 §7). Name the profile, `try_into_owned_in::<S>()`.
}

#[allow(dead_code)]
impl<S: CodecZenohResponseStorage> CodecZenohResponseOwned<S> {
    /// Re-borrow this owned value back into the zero-copy borrowed view —
    /// the inverse of `try_into_owned_in`. `encode` lives only on the
    /// borrowed view (the owned form is read-only), so an owned consumer
    /// reaches it via `try_as_borrowed` then `encode` / `encode_to_vec`.
    /// Each field is projected by reference — a cheap re-borrow, not a copy.
    /// Fallible: a bounded `<sce:repeat>` / `<sce:tlv-chain>` list holding
    /// more than its declared `N` raises `CodecError::TooManyElements` — the
    /// same bound decode enforces. Only a growable profile can hold such a
    /// list; on the inline profile the source is already within bounds.
    pub fn try_as_borrowed(&self) -> Result<CodecZenohResponseIn<::sce_forge_runtime::codec::Lent<'_, S>>, CodecError> {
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
    pub fn try_as_borrowed_into<'o>(&'o self, _out: &mut CodecZenohResponseIn<::sce_forge_runtime::codec::Lent<'o, S>>) -> Result<(), CodecError> {
        _out.header = self.header;
        _out.request_id = self.request_id;
        _out.key_id = self.key_id;
        _out.suffix_len = self.suffix_len.clone();
        _out.suffix = self.suffix.as_option().map(::sce_forge_runtime::codec::Bounded::as_text).into();
        match self.extensions.as_option() {
            Some(_l) => _out.extensions.get_or_insert_with(::sce_forge_runtime::codec::Unfilled::unfilled).refill(|_d| ::sce_forge_runtime::codec::try_project_bounded_into(_d, _l.inner(), |_e| Ok(_e.as_borrowed())))?,
            None => _out.extensions = Default::default(),
        }
        self.body.try_as_borrowed_into(&mut _out.body)?;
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
    pub fn transcode_in<D: for<'x> CodecZenohResponseFrom<'x>>(&self) -> Result<CodecZenohResponseOwned<D>, CodecError> {
        self.try_as_borrowed()?.try_into_owned_in::<D>()
    }
}
