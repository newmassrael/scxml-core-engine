#![doc = "SCE-MAP: codec_zenoh_request:73 :: _forge_body"]
// SCE-MAP: codec_zenoh_request:73 :: _forge_body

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
use super::codec_zenoh_wireexpr::CodecZenohWireexprView;
use super::codec_zenoh_msg_put::CodecZenohMsgPutView;
use super::codec_zenoh_msg_del::CodecZenohMsgDelView;
use super::codec_zenoh_query::CodecZenohQueryView;

/// A tag `CodecZenohRequest` names no arm for, which its default arm holds: a
/// value inside the 5 bits the tag is read from and outside
/// every arm's tag (docs/adr/0065 §6 R3). A default arm is written with the tag
/// it holds and read back as the default arm, so no tag it holds is refused.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct CodecZenohRequestUnknownTag(u8);

#[allow(dead_code)]
impl CodecZenohRequestUnknownTag {
    /// `tag` as a tag no arm names, or `None` when it is past the tag's bits or
    /// is an arm's.
    pub const fn new(tag: u8) -> Option<Self> {
        match tag {
            1..=3 => None,
            _ if tag > 31 => None,
            _ => Some(Self(tag)),
        }
    }

    /// The tag.
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl ::sce_forge_runtime::codec::UnknownTag for CodecZenohRequestUnknownTag {
    const SPACE: ::sce_forge_runtime::codec::TagSpace =
        ::sce_forge_runtime::codec::TagSpace::new(31, &[(1, 3)]);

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
use super::codec_zenoh_wireexpr::CodecZenohWireexprOwned;
use super::codec_zenoh_ext_entry::CodecZenohExtEntryOwned;
use super::codec_zenoh_msg_put::CodecZenohMsgPutOwned;
use super::codec_zenoh_msg_del::CodecZenohMsgDelOwned;
use super::codec_zenoh_query::CodecZenohQueryOwned;
/// The field `extensions` of `CodecZenohRequest`, which a storage profile
/// answers for by this type.
#[allow(dead_code)]
pub struct CodecZenohRequestExtensionsField;

// `Inline` does not answer for `extensions`: the protocol states no bound of
// it, so it is held only by a profile whose container grows, or by a deployment
// that gives it a capacity (docs/adr/0077 §7).

/// What `CodecZenohRequestIn` and the codecs it holds ask of a storage profile.
#[allow(dead_code)]
pub trait CodecZenohRequestStorage: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecZenohRequestExtensionsField> + super::codec_zenoh_wireexpr::CodecZenohWireexprStorage + super::codec_zenoh_ext_entry::CodecZenohExtEntryStorage + super::codec_zenoh_msg_put::CodecZenohMsgPutStorage + super::codec_zenoh_msg_del::CodecZenohMsgDelStorage + super::codec_zenoh_query::CodecZenohQueryStorage {}

impl<S: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecZenohRequestExtensionsField> + super::codec_zenoh_wireexpr::CodecZenohWireexprStorage + super::codec_zenoh_ext_entry::CodecZenohExtEntryStorage + super::codec_zenoh_msg_put::CodecZenohMsgPutStorage + super::codec_zenoh_msg_del::CodecZenohMsgDelStorage + super::codec_zenoh_query::CodecZenohQueryStorage> CodecZenohRequestStorage for S {}

/// What `CodecZenohRequestIn<Lent<'a, D>>` asks of the profile `D`: how it holds
/// the lists of `CodecZenohRequest` and of the codecs it holds, since the lent
/// form borrows every byte string and text from the frame (docs/adr/0077 §7).
#[allow(dead_code)]
pub trait CodecZenohRequestLentStorage: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecZenohRequestExtensionsField> + super::codec_zenoh_wireexpr::CodecZenohWireexprLentStorage + super::codec_zenoh_ext_entry::CodecZenohExtEntryLentStorage + super::codec_zenoh_msg_put::CodecZenohMsgPutLentStorage + super::codec_zenoh_msg_del::CodecZenohMsgDelLentStorage + super::codec_zenoh_query::CodecZenohQueryLentStorage {}

impl<D: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecZenohRequestExtensionsField> + super::codec_zenoh_wireexpr::CodecZenohWireexprLentStorage + super::codec_zenoh_ext_entry::CodecZenohExtEntryLentStorage + super::codec_zenoh_msg_put::CodecZenohMsgPutLentStorage + super::codec_zenoh_msg_del::CodecZenohMsgDelLentStorage + super::codec_zenoh_query::CodecZenohQueryLentStorage> CodecZenohRequestLentStorage for D {}

/// What a decode of a frame of the lifetime `'f` asks of a storage profile
/// beside CodecZenohRequestStorage: how it stores each field of that frame.
/// Where the build reads the value by its table, the profile also states
/// itself (CodecZenohRequestStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecZenohRequestFrom<'f>: CodecZenohRequestStorage + super::codec_zenoh_wireexpr::CodecZenohWireexprFrom<'f> + super::codec_zenoh_ext_entry::CodecZenohExtEntryFrom<'f> + super::codec_zenoh_msg_put::CodecZenohMsgPutFrom<'f> + super::codec_zenoh_msg_del::CodecZenohMsgDelFrom<'f> + super::codec_zenoh_query::CodecZenohQueryFrom<'f> {
    /// Read a `CodecZenohRequestIn` through `cursor` in the form the build
    /// gives it: by its table, or by its printed body.
    #[doc(hidden)]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecZenohRequestIn<Self>
    where
        Self: Sized;

    /// [`Self::read_by_form`] into `out`, which the read writes over.
    #[doc(hidden)]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecZenohRequestIn<Self>)
    where
        Self: Sized;
}

impl<'f, S: CodecZenohRequestStorage + super::codec_zenoh_wireexpr::CodecZenohWireexprFrom<'f> + super::codec_zenoh_ext_entry::CodecZenohExtEntryFrom<'f> + super::codec_zenoh_msg_put::CodecZenohMsgPutFrom<'f> + super::codec_zenoh_msg_del::CodecZenohMsgDelFrom<'f> + super::codec_zenoh_query::CodecZenohQueryFrom<'f>> CodecZenohRequestFrom<'f> for S {
    #[inline]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecZenohRequestIn<S> {
        CodecZenohRequestIn::<S>::read(cursor)
    }

    #[inline]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecZenohRequestIn<S>) {
        CodecZenohRequestIn::<S>::read_into(cursor, out);
    }
}

/// What a table of `CodecZenohRequestIn`, or of a codec it holds, asks of a
/// storage profile beside CodecZenohRequestStorage: that the profile and the
/// container of each field state their layouts (docs/adr/0180, D2). The impls
/// that read and write a value by its table ask it, and no public signature
/// does; the profile holds every codec its build keeps printed without it.
#[allow(dead_code)]
pub trait CodecZenohRequestStated: CodecZenohRequestStorage + ::sce_forge_runtime::table::StatedProfile + ::sce_forge_runtime::table::StatesList<CodecZenohRequestExtensionsField> + super::codec_zenoh_wireexpr::CodecZenohWireexprStated + super::codec_zenoh_ext_entry::CodecZenohExtEntryStated + super::codec_zenoh_msg_put::CodecZenohMsgPutStated + super::codec_zenoh_msg_del::CodecZenohMsgDelStated + super::codec_zenoh_query::CodecZenohQueryStated {}

impl<S: CodecZenohRequestStorage + ::sce_forge_runtime::table::StatedProfile + ::sce_forge_runtime::table::StatesList<CodecZenohRequestExtensionsField> + super::codec_zenoh_wireexpr::CodecZenohWireexprStated + super::codec_zenoh_ext_entry::CodecZenohExtEntryStated + super::codec_zenoh_msg_put::CodecZenohMsgPutStated + super::codec_zenoh_msg_del::CodecZenohMsgDelStated + super::codec_zenoh_query::CodecZenohQueryStated> CodecZenohRequestStated for S {}

/// What an encode of `CodecZenohRequestIn` asks of a storage profile beside
/// CodecZenohRequestStorage: that each codec it holds is written at the profile
/// too, and where the build writes the value by its table, that the profile
/// states itself (CodecZenohRequestStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecZenohRequestWrite: CodecZenohRequestStorage + super::codec_zenoh_wireexpr::CodecZenohWireexprWrite + super::codec_zenoh_ext_entry::CodecZenohExtEntryWrite + super::codec_zenoh_msg_put::CodecZenohMsgPutWrite + super::codec_zenoh_msg_del::CodecZenohMsgDelWrite + super::codec_zenoh_query::CodecZenohQueryWrite {
    /// Write `value` into `w` in the form the build gives it: by its table,
    /// or by its printed body, with the flags a parent sets where the codec
    /// has any (docs/adr/0180, D5).
    #[doc(hidden)]
    fn write_by_form<K: SceSink>(value: &CodecZenohRequestIn<Self>, w: &mut K, over: &CodecZenohRequestOverrides) -> Result<(), K::Error>
    where
        Self: Sized;
}

impl<S: CodecZenohRequestStorage + super::codec_zenoh_wireexpr::CodecZenohWireexprWrite + super::codec_zenoh_ext_entry::CodecZenohExtEntryWrite + super::codec_zenoh_msg_put::CodecZenohMsgPutWrite + super::codec_zenoh_msg_del::CodecZenohMsgDelWrite + super::codec_zenoh_query::CodecZenohQueryWrite> CodecZenohRequestWrite for S {
    #[inline]
    fn write_by_form<K: SceSink>(value: &CodecZenohRequestIn<S>, w: &mut K, over: &CodecZenohRequestOverrides) -> Result<(), K::Error> {
        CodecZenohRequestWire::write_printed_in(value, w, over)
    }
}
// `CodecZenohRequestIn<S>` is the one value this codec has, at the storage
// profile `S` (docs/adr/0077 §7). `CodecZenohRequest<'a>` is it on `Lent`, which
// borrows bytes and text from the frame, and `CodecZenohRequestOwned<S>` names it
// at a profile that holds them.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
pub struct CodecZenohRequestIn<S: CodecZenohRequestStorage> {
    pub header: u8,
    pub rid: u64,
    pub keyexpr: CodecZenohWireexprOwned<S>,
    pub extensions: ::sce_forge_runtime::codec::Maybe<::sce_forge_runtime::codec::Bounded<<S as ::sce_forge_runtime::codec::HoldsList<CodecZenohRequestExtensionsField>>::List<CodecZenohExtEntryOwned<S>>, { usize::MAX }, 1>>,
    pub body: CodecZenohRequestVariantIn<S>,
}

// No eager form at the default profile: `Lent<'a>` holds each list as `Inline`
// does, and `Inline` holds no list whose protocol states no bound
// (docs/adr/0077 §7). Name the eager form at a profile that holds its lists,
// `CodecZenohRequestIn<Lent<'a, D>>`.

/// The value at a profile that holds its bytes and text, named
/// with the profile: the build's default on the heap-free tier is `Inline`, which
/// holds no field whose protocol states no bound (docs/adr/0077 §7).
#[allow(dead_code)]
pub type CodecZenohRequestOwned<S> = CodecZenohRequestIn<S>;

impl<S: CodecZenohRequestStorage> Default for CodecZenohRequestIn<S> {
    fn default() -> Self {
        Self {
            header: 0x1cu8,
            rid: Default::default(),
            keyexpr: Default::default(),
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
pub enum CodecZenohRequestVariantIn<S: CodecZenohRequestStorage> {
    CodecZenohMsgPut(CodecZenohMsgPutOwned<S>),
    CodecZenohMsgDel(CodecZenohMsgDelOwned<S>),
    CodecZenohQuery(CodecZenohQueryOwned<S>),
    Default {
        tag: CodecZenohRequestUnknownTag,
        body: CodecZenohQueryOwned<S>,
    },
}


#[allow(dead_code)]
pub type CodecZenohRequestOwnedVariant<S> = CodecZenohRequestVariantIn<S>;

impl<S: CodecZenohRequestStorage> Default for CodecZenohRequestVariantIn<S> {
    fn default() -> Self {
        // RFC variant-default-uniformity: pick the declared default
        // arm (`<sce:arm default="true"/>`) so a freshly-constructed
        // envelope round-trips byte-exactly through `encode() ->
        // decode()` — pairs with the inner codec's `<sce:flag value=>`
        // -baked `Default::default()` to close the dispatch loop.
        Self::CodecZenohMsgPut(CodecZenohMsgPutOwned::<S>::default())
    }
}

// `CodecZenohRequest` is not a table of its value's layout (docs/adr/0180, D1):
// its variant's tag is a byte its arm's body reads again, which no table states, so every build reads and writes it by its printed body.

/// How the chain `extensions` is read (docs/adr/0136): where it ends, and
/// how each entry is read, what it carries to the next and the kinds the
/// gates ask of it, each a part of this type, so the runtime's read of the
/// chain calls each by name.
#[allow(dead_code)]
pub struct CodecZenohRequestExtensionsChain;

impl ::sce_forge_runtime::codec::ChainEnds for CodecZenohRequestExtensionsChain {
    const END: ::sce_forge_runtime::codec::ChainEnd = ::sce_forge_runtime::codec::ChainEnd::Flag;
    const DEPTH: Option<u32> = None;
}

impl<'f, S: CodecZenohRequestFrom<'f>> ::sce_forge_runtime::codec::ChainRule<'f, CodecZenohExtEntryOwned<S>, 0> for CodecZenohRequestExtensionsChain {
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
impl<S: CodecZenohRequestStorage> CodecZenohRequestIn<S> {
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
    pub fn decode<'f>(cursor: &mut SceCursor<'f>) -> Result<Self, CodecError> where S: CodecZenohRequestFrom<'f> {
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
    pub fn decode_into<'f>(cursor: &mut SceCursor<'f>, _out: &mut Self) -> Result<(), CodecError> where S: CodecZenohRequestFrom<'f> {
        cursor.read_frame(|cursor| Self::read_into(cursor, _out))
    }

    /// Read the frame through `cursor`, the frame's reader, into `_out`: every
    /// read total, each refusal recorded in the reader and the first of them
    /// the frame's verdict, which the reader says once the frame is read
    /// (docs/adr/0128). A codec that embeds or dispatches to this one reads it
    /// through its own reader, so one frame has one verdict, and through this
    /// one function, out of line where the set reads it from two sites or more
    /// so that no site holds a copy (docs/adr/0136, docs/adr/0137).
    pub fn read_into<'f>(cursor: &mut SceReader<'f>, _out: &mut Self) where S: CodecZenohRequestFrom<'f> {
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
        let rid = cursor.read_vle_u64();
        CodecZenohWireexprOwned::<S>::read_into(cursor, &mut _out.keyexpr, (header >> 5) & 0x1);
        if (header & 0x80u8) != 0 {
            cursor.hold_with(|cursor| _out.extensions.get_or_insert_with(::sce_forge_runtime::codec::Unfilled::unfilled).refill(|_vec| {
                ::sce_forge_runtime::codec::read_chain_into::<CodecZenohRequestExtensionsChain, _, 0>(cursor, _vec, [], &mut [])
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
            1u8 => {
                if !matches!(_out.body, CodecZenohRequestVariantIn::CodecZenohMsgPut(_)) {
                    _out.body = CodecZenohRequestVariantIn::CodecZenohMsgPut(CodecZenohMsgPutOwned::<S>::default());
                }
                if let CodecZenohRequestVariantIn::CodecZenohMsgPut(_b) = &mut _out.body {
                    CodecZenohMsgPutOwned::<S>::read_into(cursor, _b);
                }
            }
            2u8 => {
                if !matches!(_out.body, CodecZenohRequestVariantIn::CodecZenohMsgDel(_)) {
                    _out.body = CodecZenohRequestVariantIn::CodecZenohMsgDel(CodecZenohMsgDelOwned::<S>::default());
                }
                if let CodecZenohRequestVariantIn::CodecZenohMsgDel(_b) = &mut _out.body {
                    CodecZenohMsgDelOwned::<S>::read_into(cursor, _b);
                }
            }
            3u8 => {
                if !matches!(_out.body, CodecZenohRequestVariantIn::CodecZenohQuery(_)) {
                    _out.body = CodecZenohRequestVariantIn::CodecZenohQuery(CodecZenohQueryOwned::<S>::default());
                }
                if let CodecZenohRequestVariantIn::CodecZenohQuery(_b) = &mut _out.body {
                    CodecZenohQueryOwned::<S>::read_into(cursor, _b);
                }
            }
            other => {
                if let CodecZenohRequestVariantIn::Default { tag, .. } = &mut _out.body {
                    *tag = CodecZenohRequestUnknownTag(other);
                } else {
                    _out.body = CodecZenohRequestVariantIn::Default {
                        tag: CodecZenohRequestUnknownTag(other),
                        body: CodecZenohQueryOwned::<S>::default(),
                    };
                }
                if let CodecZenohRequestVariantIn::Default { body: _b, .. } = &mut _out.body {
                    CodecZenohQueryOwned::<S>::read_into(cursor, _b);
                }
            }
        }
        _out.header = header;
        _out.rid = rid;

    }

    /// [`Self::read_into`] of a value of its own: a list's entry, which the
    /// list then holds.
    pub fn read<'f>(cursor: &mut SceReader<'f>) -> Self where S: CodecZenohRequestFrom<'f> {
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
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> where S: CodecZenohRequestWrite {
        CodecZenohRequestWire::encode_form(self, w)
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
        pub fn encode_to_vec(&self) -> Vec<u8> where S: CodecZenohRequestWrite {
            let mut _sce_v: Vec<u8> = Vec::new();
            let Ok(()) = self.encode(&mut VecSink::new(&mut _sce_v));
            _sce_v
        }
    }
}

/// The arm of `CodecZenohRequest`'s variant a value holds, each arm's body as the
/// source it says. The tag is not among them: `CodecZenohRequest` derives it from
/// the arm, as it derives a length, and a default arm presents the tag
/// it could not name.
// A default arm's tag is read by the codec that embeds this one and
// derives its own carrier bits from the arm, which not every build uses.
#[allow(dead_code)]
pub enum CodecZenohRequestVariantForm<'s, A0: ?Sized, A1: ?Sized, A2: ?Sized, D: ?Sized> {
    CodecZenohMsgPut(&'s A0),
    CodecZenohMsgDel(&'s A1),
    CodecZenohQuery(&'s A2),
    Default { tag: CodecZenohRequestUnknownTag, body: &'s D },
}

impl<'s, A0: ?Sized, A1: ?Sized, A2: ?Sized, D: ?Sized> CodecZenohRequestVariantForm<'s, A0, A1, A2, D> {
    /// The tag of the arm this is: the value the document gives a known
    /// arm, and the tag a default arm holds. It is the tag the encode
    /// writes, or the one a caller hands the decode for a variant whose
    /// wire form carries none.
    pub fn tag(&self) -> u8 {
        match self {
            Self::CodecZenohMsgPut(_) => 1,
            Self::CodecZenohMsgDel(_) => 2,
            Self::CodecZenohQuery(_) => 3,
            Self::Default { tag, .. } => tag.get(),
        }
    }
}

/// Flags of `CodecZenohRequest` a parent sets in place of the ones a value presents:
/// the end flag of a chain whose entries are `CodecZenohRequest`, which the chain
/// derives from where an entry stands.
#[doc(hidden)]
#[derive(Debug, Default, Clone, Copy)]
pub struct CodecZenohRequestOverrides {
    /// The `M` flag of `header`, when a parent sets it.
    pub header_m: Option<bool>,
}

#[allow(dead_code)]
impl CodecZenohRequestOverrides {
    /// Sets `M` of `header` and nothing else.
    #[allow(clippy::needless_update)]
    pub fn header_m(value: bool) -> Self {
        Self { header_m: Some(value), ..Self::default() }
    }
}

// ── Form (docs/adr/0180, D5) ─────────────────────────────────────────
/// What a form of `CodecZenohRequest` says beside the arm of its variant: its presented
/// fields, which the entry of an arm (`CodecZenohRequestWire::encode_{arm}`) reads
/// apart from the arm's body (docs/adr/0171).
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecZenohRequestSource`], by filling the
/// parts ([`CodecZenohRequestParts::of`]).
#[doc(hidden)]
pub trait CodecZenohRequestEnvelopeForm: ::sce_forge_runtime::__private::Form {
    /// The `header` field.
    fn header(&self) -> u8;
    /// The `rid` field.
    fn rid(&self) -> u64;
    /// The `keyexpr` field.
    fn keyexpr(&self) -> &impl super::codec_zenoh_wireexpr::CodecZenohWireexprForm;
    /// The `extensions` field.
    fn extensions(&self) -> Option<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_zenoh_ext_entry::CodecZenohExtEntryForm> + Clone, { usize::MAX }, 1>>;
}

/// The forms of `CodecZenohRequest` its printed body writes: their fields
/// ([`CodecZenohRequestEnvelopeForm`]) and the arm of the variant each holds, written by the
/// form the build gives the codec.
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecZenohRequestSource`], by filling the
/// parts ([`CodecZenohRequestParts::of`]).
#[doc(hidden)]
pub trait CodecZenohRequestForm: CodecZenohRequestEnvelopeForm {
    /// The arm of the variant this value holds.
    fn body(&self) -> CodecZenohRequestVariantForm<'_, impl super::codec_zenoh_msg_put::CodecZenohMsgPutForm, impl super::codec_zenoh_msg_del::CodecZenohMsgDelForm, impl super::codec_zenoh_query::CodecZenohQueryForm, impl super::codec_zenoh_query::CodecZenohQueryForm>;

    /// [`Self::write_form`] with the flags a parent sets in place of the
    /// ones the value holds.
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecZenohRequestOverrides) -> Result<(), K::Error>;

    /// Write the value into `w` by the form the build gives the codec: its
    /// printed body, or its table. A parent writes a value it holds
    /// through this, whatever form the value is in.
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        self.write_form_in(w, &CodecZenohRequestOverrides::default())
    }
}

impl<T: CodecZenohRequestEnvelopeForm + ?Sized> CodecZenohRequestEnvelopeForm for &T {
    fn header(&self) -> u8 {
        (**self).header()
    }
    fn rid(&self) -> u64 {
        (**self).rid()
    }
    fn keyexpr(&self) -> &impl super::codec_zenoh_wireexpr::CodecZenohWireexprForm {
        (**self).keyexpr()
    }
    fn extensions(&self) -> Option<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_zenoh_ext_entry::CodecZenohExtEntryForm> + Clone, { usize::MAX }, 1>> {
        (**self).extensions()
    }
}

impl<T: CodecZenohRequestForm + ?Sized> CodecZenohRequestForm for &T {
    fn body(&self) -> CodecZenohRequestVariantForm<'_, impl super::codec_zenoh_msg_put::CodecZenohMsgPutForm, impl super::codec_zenoh_msg_del::CodecZenohMsgDelForm, impl super::codec_zenoh_query::CodecZenohQueryForm, impl super::codec_zenoh_query::CodecZenohQueryForm> {
        (**self).body()
    }
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecZenohRequestOverrides) -> Result<(), K::Error> {
        (**self).write_form_in(w, over)
    }
}

// ── Source (ADR 0058) ────────────────────────────────────────────────
/// What a value of `CodecZenohRequest` says beside the arm of its variant: its presented
/// fields, each in the type its parts hold it in.
/// A consumer's type implements it, and its value reaches the encode through
/// the parts it fills ([`CodecZenohRequestParts::of`]), the one way in. A length, a count or
/// the flag a gated field is announced by is not among them; the encode
/// computes those from what is.
pub trait CodecZenohRequestEnvelopeSource {
    /// The `header` field.
    fn header(&self) -> u8;
    /// The `rid` field.
    fn rid(&self) -> u64;
    /// The `keyexpr` field.
    fn keyexpr(&self) -> super::codec_zenoh_wireexpr::CodecZenohWireexprParts<'_>;
    /// The `extensions` field.
    fn extensions(&self) -> Option<::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameSlice<'_, super::codec_zenoh_ext_entry::CodecZenohExtEntryParts<'_>>, { usize::MAX }, 1>>;
}

/// What a value of `CodecZenohRequest` says: its presented fields ([`CodecZenohRequestEnvelopeSource`]) and
/// the arm of its variant it holds, as its parts hold it.
pub trait CodecZenohRequestSource: CodecZenohRequestEnvelopeSource {
    /// The arm of the variant this value holds.
    fn body(&self) -> CodecZenohRequestPartsBody<'_>;
}

/// The arm of `CodecZenohRequest`'s variant that [`CodecZenohRequestParts`] holds, its body in place.
// The arms hold bodies of different sizes in place, as the value's enum
// does, which a table reads by its layout.
#[allow(dead_code, clippy::large_enum_variant)]
#[repr(C, u8)]
#[derive(Debug, Clone)]
pub enum CodecZenohRequestPartsBody<'a> {
    CodecZenohMsgPut(super::codec_zenoh_msg_put::CodecZenohMsgPutParts<'a>) = 0,
    CodecZenohMsgDel(super::codec_zenoh_msg_del::CodecZenohMsgDelParts<'a>) = 1,
    CodecZenohQuery(super::codec_zenoh_query::CodecZenohQueryParts<'a>) = 2,
    /// The tag the grammar could not name, and the body it holds.
    Default { tag: CodecZenohRequestUnknownTag, body: super::codec_zenoh_query::CodecZenohQueryParts<'a> } = 3,
}

/// A value of `CodecZenohRequest` held in the types a caller already has, which the
/// encode alone reads (docs/adr/0180, D5): each list a slice of its
/// entries' parts within its bound, each body its own parts in place and
/// each byte string a run of slices. A consumer's value is read into it
/// by [`Self::of`], the one way it reaches the encode.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecZenohRequestParts<'a> {
    /// The `header` field.
    pub header: u8,
    /// The `rid` field.
    pub rid: u64,
    /// The `keyexpr` field.
    pub keyexpr: super::codec_zenoh_wireexpr::CodecZenohWireexprParts<'a>,
    /// The `extensions` field.
    pub extensions: ::sce_forge_runtime::codec::Maybe<::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameSlice<'a, super::codec_zenoh_ext_entry::CodecZenohExtEntryParts<'a>>, { usize::MAX }, 1>>,
    /// The arm of the variant this value holds.
    pub body: CodecZenohRequestPartsBody<'a>,
}

/// The fields of [`CodecZenohRequestParts`] beside the arm of the variant, in the same
/// types: what the entry of an arm is handed with that arm's body
/// (docs/adr/0171).
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecZenohRequestEnvelopeParts<'a> {
    /// The `header` field.
    pub header: u8,
    /// The `rid` field.
    pub rid: u64,
    /// The `keyexpr` field.
    pub keyexpr: super::codec_zenoh_wireexpr::CodecZenohWireexprParts<'a>,
    /// The `extensions` field.
    pub extensions: ::sce_forge_runtime::codec::Maybe<::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameSlice<'a, super::codec_zenoh_ext_entry::CodecZenohExtEntryParts<'a>>, { usize::MAX }, 1>>,
}

impl<'a> ::sce_forge_runtime::__private::Form for CodecZenohRequestParts<'a> {}

impl<'a> ::sce_forge_runtime::__private::Form for CodecZenohRequestEnvelopeParts<'a> {}

impl<'a> CodecZenohRequestEnvelopeForm for CodecZenohRequestParts<'a> {
    fn header(&self) -> u8 {
        self.header
    }
    fn rid(&self) -> u64 {
        self.rid
    }
    fn keyexpr(&self) -> &impl super::codec_zenoh_wireexpr::CodecZenohWireexprForm {
        &self.keyexpr
    }
    fn extensions(&self) -> Option<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_zenoh_ext_entry::CodecZenohExtEntryForm> + Clone, { usize::MAX }, 1>> {
        self.extensions.as_option().map(|_l| _l.iter())
    }
}

impl<'a> CodecZenohRequestForm for CodecZenohRequestParts<'a> {
    fn body(&self) -> CodecZenohRequestVariantForm<'_, impl super::codec_zenoh_msg_put::CodecZenohMsgPutForm, impl super::codec_zenoh_msg_del::CodecZenohMsgDelForm, impl super::codec_zenoh_query::CodecZenohQueryForm, impl super::codec_zenoh_query::CodecZenohQueryForm> {
        match &self.body {
            CodecZenohRequestPartsBody::CodecZenohMsgPut(_b) => CodecZenohRequestVariantForm::CodecZenohMsgPut(_b),
            CodecZenohRequestPartsBody::CodecZenohMsgDel(_b) => CodecZenohRequestVariantForm::CodecZenohMsgDel(_b),
            CodecZenohRequestPartsBody::CodecZenohQuery(_b) => CodecZenohRequestVariantForm::CodecZenohQuery(_b),
            CodecZenohRequestPartsBody::Default { tag, body } => CodecZenohRequestVariantForm::Default { tag: *tag, body },
        }
    }
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecZenohRequestOverrides) -> Result<(), K::Error> {
        CodecZenohRequestWire::write_printed_in(self, w, over)
    }
}

impl<'a> CodecZenohRequestEnvelopeForm for CodecZenohRequestEnvelopeParts<'a> {
    fn header(&self) -> u8 {
        self.header
    }
    fn rid(&self) -> u64 {
        self.rid
    }
    fn keyexpr(&self) -> &impl super::codec_zenoh_wireexpr::CodecZenohWireexprForm {
        &self.keyexpr
    }
    fn extensions(&self) -> Option<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_zenoh_ext_entry::CodecZenohExtEntryForm> + Clone, { usize::MAX }, 1>> {
        self.extensions.as_option().map(|_l| _l.iter())
    }
}

#[allow(dead_code)]
impl<'a> CodecZenohRequestParts<'a> {
    /// The parts of what `src` says, each accessor of [`CodecZenohRequestSource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecZenohRequestSource + ?Sized>(src: &'a S) -> Self {
        Self {
            header: src.header(),
            rid: src.rid(),
            keyexpr: src.keyexpr(),
            extensions: src.extensions().into(),
            body: src.body(),
        }
    }

    /// Encode the parts into the caller-owned sink: the bytes the codec's
    /// `encode` writes for the value they hold, by the form the build gives
    /// the codec.
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecZenohRequestWire::encode_form(self, w)
    }
}

#[allow(dead_code)]
impl<'a> CodecZenohRequestEnvelopeParts<'a> {
    /// The parts of what `src` says, each accessor of [`CodecZenohRequestEnvelopeSource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecZenohRequestEnvelopeSource + ?Sized>(src: &'a S) -> Self {
        Self {
            header: src.header(),
            rid: src.rid(),
            keyexpr: src.keyexpr(),
            extensions: src.extensions().into(),
        }
    }
}

impl<S: CodecZenohRequestWrite> ::sce_forge_runtime::__private::Form for CodecZenohRequestOwned<S> {}

impl<S: CodecZenohRequestWrite> CodecZenohRequestEnvelopeForm for CodecZenohRequestOwned<S> {
    fn header(&self) -> u8 {
        self.header
    }
    fn rid(&self) -> u64 {
        self.rid
    }
    fn keyexpr(&self) -> &impl super::codec_zenoh_wireexpr::CodecZenohWireexprForm {
        &self.keyexpr
    }
    fn extensions(&self) -> Option<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_zenoh_ext_entry::CodecZenohExtEntryForm> + Clone, { usize::MAX }, 1>> {
        self.extensions.as_option().map(|_l| _l.list_iter())
    }
}

impl<S: CodecZenohRequestWrite> CodecZenohRequestForm for CodecZenohRequestOwned<S> {
    fn body(&self) -> CodecZenohRequestVariantForm<'_, impl super::codec_zenoh_msg_put::CodecZenohMsgPutForm, impl super::codec_zenoh_msg_del::CodecZenohMsgDelForm, impl super::codec_zenoh_query::CodecZenohQueryForm, impl super::codec_zenoh_query::CodecZenohQueryForm> {
        match &self.body {
            CodecZenohRequestOwnedVariant::CodecZenohMsgPut(_b) => CodecZenohRequestVariantForm::CodecZenohMsgPut(_b),
            CodecZenohRequestOwnedVariant::CodecZenohMsgDel(_b) => CodecZenohRequestVariantForm::CodecZenohMsgDel(_b),
            CodecZenohRequestOwnedVariant::CodecZenohQuery(_b) => CodecZenohRequestVariantForm::CodecZenohQuery(_b),
            CodecZenohRequestOwnedVariant::Default { tag, body } => CodecZenohRequestVariantForm::Default { tag: *tag, body },
        }
    }
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecZenohRequestOverrides) -> Result<(), K::Error> {
        CodecZenohRequestWire::write_printed_in(self, w, over)
    }
}

impl<'a> ::sce_forge_runtime::__private::Form for CodecZenohRequestView<'a> {}

impl<'a> CodecZenohRequestEnvelopeForm for CodecZenohRequestView<'a> {
    fn header(&self) -> u8 {
        self.header
    }
    fn rid(&self) -> u64 {
        self.rid
    }
    fn keyexpr(&self) -> &impl super::codec_zenoh_wireexpr::CodecZenohWireexprForm {
        &self.keyexpr
    }
    fn extensions(&self) -> Option<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_zenoh_ext_entry::CodecZenohExtEntryForm> + Clone, { usize::MAX }, 1>> {
        self.extensions.as_option().map(|_l| _l.iter())
    }
}

impl<'a> CodecZenohRequestForm for CodecZenohRequestView<'a> {
    fn body(&self) -> CodecZenohRequestVariantForm<'_, impl super::codec_zenoh_msg_put::CodecZenohMsgPutForm, impl super::codec_zenoh_msg_del::CodecZenohMsgDelForm, impl super::codec_zenoh_query::CodecZenohQueryForm, impl super::codec_zenoh_query::CodecZenohQueryForm> {
        match &self.body {
            CodecZenohRequestViewVariant::CodecZenohMsgPut(_b) => CodecZenohRequestVariantForm::CodecZenohMsgPut(_b),
            CodecZenohRequestViewVariant::CodecZenohMsgDel(_b) => CodecZenohRequestVariantForm::CodecZenohMsgDel(_b),
            CodecZenohRequestViewVariant::CodecZenohQuery(_b) => CodecZenohRequestVariantForm::CodecZenohQuery(_b),
            CodecZenohRequestViewVariant::Default { tag, body } => CodecZenohRequestVariantForm::Default { tag: *tag, body },
        }
    }
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecZenohRequestOverrides) -> Result<(), K::Error> {
        CodecZenohRequestWire::write_printed_in(self, w, over)
    }
}

/// The codec `CodecZenohRequest` itself: what writes a form of its value (its value,
/// its view or its parts, [`CodecZenohRequestParts`]), holding no value and naming no
/// storage profile. A parent and every form write through it, so a
/// profile that cannot hold some field is never asked for here
/// (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecZenohRequestWire;

#[allow(dead_code)]
impl CodecZenohRequestWire {
    /// Encode the value `src` holds into the caller-owned sink: the bytes
    /// `CodecZenohRequest::encode` writes for it. A length, a count or a gate flag is
    /// computed from what
    /// `src` holds. Every value `src` can hold has a frame, so the
    /// only error is the sink's (docs/adr/0065).
    pub fn encode_form<S: CodecZenohRequestForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed(src, w)
    }

    /// The tag of the arm `src` holds ([`CodecZenohRequestVariantForm::tag`]).
    pub fn tag_of<S: CodecZenohRequestForm + ?Sized>(src: &S) -> u8 {
        src.body().tag()
    }

    /// [`Self::encode_form`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_printed<S: CodecZenohRequestForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed_in(src, w, &CodecZenohRequestOverrides::default())
    }

    /// [`Self::write_printed`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_printed_in<S: CodecZenohRequestForm + ?Sized, K: SceSink>(src: &S, w: &mut K, over: &CodecZenohRequestOverrides) -> Result<(), K::Error> {
        Self::write_envelope(src.header(), src.rid(), src.keyexpr(), src.extensions(), w, over)?;
        match src.body() {
            CodecZenohRequestVariantForm::CodecZenohMsgPut(_b) => super::codec_zenoh_msg_put::CodecZenohMsgPutForm::write_form(_b, w)?,
            CodecZenohRequestVariantForm::CodecZenohMsgDel(_b) => super::codec_zenoh_msg_del::CodecZenohMsgDelForm::write_form(_b, w)?,
            CodecZenohRequestVariantForm::CodecZenohQuery(_b) => super::codec_zenoh_query::CodecZenohQueryForm::write_form(_b, w)?,
            CodecZenohRequestVariantForm::Default { body: _b, .. } => super::codec_zenoh_query::CodecZenohQueryForm::write_form(_b, w)?,
        }
        Ok(())
    }

    /// The writes [`Self::write_printed_in`] makes before the body of the arm
    /// `src` holds, over the fields they read, each handed in as `src`
    /// returned it: one copy for the values whose fields have these types,
    /// whatever arm each holds (docs/adr/0126).
    #[inline(never)]
    fn write_envelope<K: SceSink>(_s_header: u8, _s_rid: u64, _s_keyexpr: &impl super::codec_zenoh_wireexpr::CodecZenohWireexprForm, _s_extensions: Option<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_zenoh_ext_entry::CodecZenohExtEntryForm> + Clone, { usize::MAX }, 1>>, w: &mut K, over: &CodecZenohRequestOverrides) -> Result<(), K::Error> {
        let _k_extensions: usize = _s_extensions.clone().map_or(0, |_l| _l.len());
        let _n_d_header_n_0: usize = usize::from(super::codec_zenoh_wireexpr::CodecZenohWireexprWire::input_n(_s_keyexpr));
        let _p_header_z_0: bool = _s_extensions.clone().is_some();
        let _v_header_n: u8 = _n_d_header_n_0 as u8;
        let mut _c_header: u8 = (((_s_header & !0x20) | (_v_header_n << 5)) & !0x80) | (u8::from(_p_header_z_0) << 7);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x40) | (u8::from(_o) << 6);
        }
        w.write_u8(_c_header)?;
        w.write_vle_u64(_s_rid)?;
        super::codec_zenoh_wireexpr::CodecZenohWireexprForm::write_form(_s_keyexpr, w)?;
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
    pub fn size_of<S: CodecZenohRequestForm + ?Sized>(src: &S) -> usize {
        Self::size_of_in(src, &CodecZenohRequestOverrides::default())
    }

    /// [`Self::size_of`] with the flags a parent sets in place of the
    /// ones `src` holds, the size of `write_printed_in`.
    #[allow(unused_variables, unused_assignments)]
    pub fn size_of_in<S: CodecZenohRequestForm + ?Sized>(src: &S, over: &CodecZenohRequestOverrides) -> usize {
        let mut _n: usize = 0;
        let _k_extensions: usize = src.extensions().map_or(0, |_l| _l.len());
        let _n_d_header_n_0: usize = usize::from(super::codec_zenoh_wireexpr::CodecZenohWireexprWire::input_n(src.keyexpr()));
        let _p_header_z_0: bool = src.extensions().is_some();
        let _v_header_n: u8 = _n_d_header_n_0 as u8;
        let mut _c_header: u8 = (((src.header() & !0x20) | (_v_header_n << 5)) & !0x80) | (u8::from(_p_header_z_0) << 7);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x40) | (u8::from(_o) << 6);
        }
        _n += 1;
        _n += ::sce_forge_runtime::codec::vle_width(src.rid(), 64);
        _n += super::codec_zenoh_wireexpr::CodecZenohWireexprWire::size_of(src.keyexpr());
        if let Some(_v) = src.extensions() {
            for (_i, _e) in _v.enumerate() {
                _n += super::codec_zenoh_ext_entry::CodecZenohExtEntryWire::size_of_in(&_e, &super::codec_zenoh_ext_entry::CodecZenohExtEntryOverrides::header_z(_i + 1 < _k_extensions));
            }
        }
        _n += match src.body() {
            CodecZenohRequestVariantForm::CodecZenohMsgPut(_b) => super::codec_zenoh_msg_put::CodecZenohMsgPutWire::size_of(_b),
            CodecZenohRequestVariantForm::CodecZenohMsgDel(_b) => super::codec_zenoh_msg_del::CodecZenohMsgDelWire::size_of(_b),
            CodecZenohRequestVariantForm::CodecZenohQuery(_b) => super::codec_zenoh_query::CodecZenohQueryWire::size_of(_b),
            CodecZenohRequestVariantForm::Default { body: _b, .. } => super::codec_zenoh_query::CodecZenohQueryWire::size_of(_b),
        };
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecZenohRequestPartsBody::CodecZenohMsgPut`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_msg_put<K: SceSink>(src: &CodecZenohRequestEnvelopeParts<'_>, body: &super::codec_zenoh_msg_put::CodecZenohMsgPutParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_msg_put(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_msg_put`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_msg_put<K: SceSink>(src: &CodecZenohRequestEnvelopeParts<'_>, body: &super::codec_zenoh_msg_put::CodecZenohMsgPutParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_msg_put_in(src, body, w, &CodecZenohRequestOverrides::default())
    }

    /// [`Self::write_codec_zenoh_msg_put`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_zenoh_msg_put_in<K: SceSink>(src: &CodecZenohRequestEnvelopeParts<'_>, body: &super::codec_zenoh_msg_put::CodecZenohMsgPutParts<'_>, w: &mut K, over: &CodecZenohRequestOverrides) -> Result<(), K::Error> {
        Self::write_envelope(src.header(), src.rid(), src.keyexpr(), src.extensions(), w, over)?;
        super::codec_zenoh_msg_put::CodecZenohMsgPutForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_msg_put`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_msg_put(src: &CodecZenohRequestEnvelopeParts<'_>, body: &super::codec_zenoh_msg_put::CodecZenohMsgPutParts<'_>) -> usize {
        let over = &CodecZenohRequestOverrides::default();
        let mut _n: usize = 0;
        let _k_extensions: usize = src.extensions().map_or(0, |_l| _l.len());
        let _n_d_header_n_0: usize = usize::from(super::codec_zenoh_wireexpr::CodecZenohWireexprWire::input_n(src.keyexpr()));
        let _p_header_z_0: bool = src.extensions().is_some();
        let _v_header_n: u8 = _n_d_header_n_0 as u8;
        let mut _c_header: u8 = (((src.header() & !0x20) | (_v_header_n << 5)) & !0x80) | (u8::from(_p_header_z_0) << 7);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x40) | (u8::from(_o) << 6);
        }
        _n += 1;
        _n += ::sce_forge_runtime::codec::vle_width(src.rid(), 64);
        _n += super::codec_zenoh_wireexpr::CodecZenohWireexprWire::size_of(src.keyexpr());
        if let Some(_v) = src.extensions() {
            for (_i, _e) in _v.enumerate() {
                _n += super::codec_zenoh_ext_entry::CodecZenohExtEntryWire::size_of_in(&_e, &super::codec_zenoh_ext_entry::CodecZenohExtEntryOverrides::header_z(_i + 1 < _k_extensions));
            }
        }
        _n += super::codec_zenoh_msg_put::CodecZenohMsgPutWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecZenohRequestPartsBody::CodecZenohMsgDel`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_msg_del<K: SceSink>(src: &CodecZenohRequestEnvelopeParts<'_>, body: &super::codec_zenoh_msg_del::CodecZenohMsgDelParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_msg_del(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_msg_del`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_msg_del<K: SceSink>(src: &CodecZenohRequestEnvelopeParts<'_>, body: &super::codec_zenoh_msg_del::CodecZenohMsgDelParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_msg_del_in(src, body, w, &CodecZenohRequestOverrides::default())
    }

    /// [`Self::write_codec_zenoh_msg_del`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_zenoh_msg_del_in<K: SceSink>(src: &CodecZenohRequestEnvelopeParts<'_>, body: &super::codec_zenoh_msg_del::CodecZenohMsgDelParts<'_>, w: &mut K, over: &CodecZenohRequestOverrides) -> Result<(), K::Error> {
        Self::write_envelope(src.header(), src.rid(), src.keyexpr(), src.extensions(), w, over)?;
        super::codec_zenoh_msg_del::CodecZenohMsgDelForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_msg_del`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_msg_del(src: &CodecZenohRequestEnvelopeParts<'_>, body: &super::codec_zenoh_msg_del::CodecZenohMsgDelParts<'_>) -> usize {
        let over = &CodecZenohRequestOverrides::default();
        let mut _n: usize = 0;
        let _k_extensions: usize = src.extensions().map_or(0, |_l| _l.len());
        let _n_d_header_n_0: usize = usize::from(super::codec_zenoh_wireexpr::CodecZenohWireexprWire::input_n(src.keyexpr()));
        let _p_header_z_0: bool = src.extensions().is_some();
        let _v_header_n: u8 = _n_d_header_n_0 as u8;
        let mut _c_header: u8 = (((src.header() & !0x20) | (_v_header_n << 5)) & !0x80) | (u8::from(_p_header_z_0) << 7);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x40) | (u8::from(_o) << 6);
        }
        _n += 1;
        _n += ::sce_forge_runtime::codec::vle_width(src.rid(), 64);
        _n += super::codec_zenoh_wireexpr::CodecZenohWireexprWire::size_of(src.keyexpr());
        if let Some(_v) = src.extensions() {
            for (_i, _e) in _v.enumerate() {
                _n += super::codec_zenoh_ext_entry::CodecZenohExtEntryWire::size_of_in(&_e, &super::codec_zenoh_ext_entry::CodecZenohExtEntryOverrides::header_z(_i + 1 < _k_extensions));
            }
        }
        _n += super::codec_zenoh_msg_del::CodecZenohMsgDelWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecZenohRequestPartsBody::CodecZenohQuery`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_query<K: SceSink>(src: &CodecZenohRequestEnvelopeParts<'_>, body: &super::codec_zenoh_query::CodecZenohQueryParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_query(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_query`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_query<K: SceSink>(src: &CodecZenohRequestEnvelopeParts<'_>, body: &super::codec_zenoh_query::CodecZenohQueryParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_query_in(src, body, w, &CodecZenohRequestOverrides::default())
    }

    /// [`Self::write_codec_zenoh_query`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_zenoh_query_in<K: SceSink>(src: &CodecZenohRequestEnvelopeParts<'_>, body: &super::codec_zenoh_query::CodecZenohQueryParts<'_>, w: &mut K, over: &CodecZenohRequestOverrides) -> Result<(), K::Error> {
        Self::write_envelope(src.header(), src.rid(), src.keyexpr(), src.extensions(), w, over)?;
        super::codec_zenoh_query::CodecZenohQueryForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_query`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_query(src: &CodecZenohRequestEnvelopeParts<'_>, body: &super::codec_zenoh_query::CodecZenohQueryParts<'_>) -> usize {
        let over = &CodecZenohRequestOverrides::default();
        let mut _n: usize = 0;
        let _k_extensions: usize = src.extensions().map_or(0, |_l| _l.len());
        let _n_d_header_n_0: usize = usize::from(super::codec_zenoh_wireexpr::CodecZenohWireexprWire::input_n(src.keyexpr()));
        let _p_header_z_0: bool = src.extensions().is_some();
        let _v_header_n: u8 = _n_d_header_n_0 as u8;
        let mut _c_header: u8 = (((src.header() & !0x20) | (_v_header_n << 5)) & !0x80) | (u8::from(_p_header_z_0) << 7);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x40) | (u8::from(_o) << 6);
        }
        _n += 1;
        _n += ::sce_forge_runtime::codec::vle_width(src.rid(), 64);
        _n += super::codec_zenoh_wireexpr::CodecZenohWireexprWire::size_of(src.keyexpr());
        if let Some(_v) = src.extensions() {
            for (_i, _e) in _v.enumerate() {
                _n += super::codec_zenoh_ext_entry::CodecZenohExtEntryWire::size_of_in(&_e, &super::codec_zenoh_ext_entry::CodecZenohExtEntryOverrides::header_z(_i + 1 < _k_extensions));
            }
        }
        _n += super::codec_zenoh_query::CodecZenohQueryWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the default arm, whose tag is `tag`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_default<K: SceSink>(src: &CodecZenohRequestEnvelopeParts<'_>, tag: CodecZenohRequestUnknownTag, body: &super::codec_zenoh_query::CodecZenohQueryParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_default(src, tag, body, w)
    }

    /// [`Self::encode_default`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_default<K: SceSink>(src: &CodecZenohRequestEnvelopeParts<'_>, tag: CodecZenohRequestUnknownTag, body: &super::codec_zenoh_query::CodecZenohQueryParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_default_in(src, tag, body, w, &CodecZenohRequestOverrides::default())
    }

    /// [`Self::write_default`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_default_in<K: SceSink>(src: &CodecZenohRequestEnvelopeParts<'_>, tag: CodecZenohRequestUnknownTag, body: &super::codec_zenoh_query::CodecZenohQueryParts<'_>, w: &mut K, over: &CodecZenohRequestOverrides) -> Result<(), K::Error> {
        let _ = tag;
        Self::write_envelope(src.header(), src.rid(), src.keyexpr(), src.extensions(), w, over)?;
        super::codec_zenoh_query::CodecZenohQueryForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_default`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_default(src: &CodecZenohRequestEnvelopeParts<'_>, tag: CodecZenohRequestUnknownTag, body: &super::codec_zenoh_query::CodecZenohQueryParts<'_>) -> usize {
        let _ = tag;
        let over = &CodecZenohRequestOverrides::default();
        let mut _n: usize = 0;
        let _k_extensions: usize = src.extensions().map_or(0, |_l| _l.len());
        let _n_d_header_n_0: usize = usize::from(super::codec_zenoh_wireexpr::CodecZenohWireexprWire::input_n(src.keyexpr()));
        let _p_header_z_0: bool = src.extensions().is_some();
        let _v_header_n: u8 = _n_d_header_n_0 as u8;
        let mut _c_header: u8 = (((src.header() & !0x20) | (_v_header_n << 5)) & !0x80) | (u8::from(_p_header_z_0) << 7);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x40) | (u8::from(_o) << 6);
        }
        _n += 1;
        _n += ::sce_forge_runtime::codec::vle_width(src.rid(), 64);
        _n += super::codec_zenoh_wireexpr::CodecZenohWireexprWire::size_of(src.keyexpr());
        if let Some(_v) = src.extensions() {
            for (_i, _e) in _v.enumerate() {
                _n += super::codec_zenoh_ext_entry::CodecZenohExtEntryWire::size_of_in(&_e, &super::codec_zenoh_ext_entry::CodecZenohExtEntryOverrides::header_z(_i + 1 < _k_extensions));
            }
        }
        _n += super::codec_zenoh_query::CodecZenohQueryWire::size_of(body);
        _n
    }
}

impl<S: CodecZenohRequestForm + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S> for CodecZenohRequestWire {
    type Error<E> = E;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> where CodecError: From<K::Error> {
        <S as CodecZenohRequestForm>::write_form(src, w)
    }

    #[inline]
    fn size(src: &S) -> Result<usize, Self::Error<::core::convert::Infallible>> {
        Ok(Self::size_of(src))
    }
}

#[allow(dead_code)]
impl CodecZenohRequestWire {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: CodecZenohRequestForm + ?Sized>(src: &S) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: CodecZenohRequestForm + ?Sized>(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        <S as CodecZenohRequestForm>::write_form(src, &mut sink)?;
        Ok(sink.position())
    }
}


// ── View (ADR 0049) ──────────────────────────────────────────────────
/// What a read of `CodecZenohRequestView` asks of the hook it shows each chain entry to
/// (docs/adr/0171): a `ChainHook` of the entry of every chain the read reaches, this
/// codec's and those of every codec it reads. Every type that is all of them is one,
/// `()` among them. The view's table shows each entry it reads to the `ChainHook` of
/// the entry's type, which the trait answers (docs/adr/0180, D4).
#[allow(dead_code)]
pub trait CodecZenohRequestHook<'f>: ::sce_forge_runtime::codec::ChainHook<'f, super::codec_zenoh_ext_entry::CodecZenohExtEntryView<'f>> + super::codec_zenoh_wireexpr::CodecZenohWireexprHook<'f> + super::codec_zenoh_ext_entry::CodecZenohExtEntryHook<'f> + super::codec_zenoh_msg_put::CodecZenohMsgPutHook<'f> + super::codec_zenoh_msg_del::CodecZenohMsgDelHook<'f> + super::codec_zenoh_query::CodecZenohQueryHook<'f> {
    /// Whether the `ChainHook` of the type of `entry`, an entry the view's table
    /// reads, judges the entries of a chain by what it admits; `None` for an entry
    /// of a type no chain the read reaches holds.
    #[doc(hidden)]
    fn table_admits(&self, entry: &'static ::sce_forge_runtime::table::TableKey) -> Option<bool> {
        if let Some(admits) = <Self as super::codec_zenoh_wireexpr::CodecZenohWireexprHook<'f>>::table_admits(self, entry) {
            return Some(admits);
        }
        if let Some(admits) = <Self as super::codec_zenoh_ext_entry::CodecZenohExtEntryHook<'f>>::table_admits(self, entry) {
            return Some(admits);
        }
        if let Some(admits) = <Self as super::codec_zenoh_msg_put::CodecZenohMsgPutHook<'f>>::table_admits(self, entry) {
            return Some(admits);
        }
        if let Some(admits) = <Self as super::codec_zenoh_msg_del::CodecZenohMsgDelHook<'f>>::table_admits(self, entry) {
            return Some(admits);
        }
        if let Some(admits) = <Self as super::codec_zenoh_query::CodecZenohQueryHook<'f>>::table_admits(self, entry) {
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
        if let Some(shown) = <Self as super::codec_zenoh_wireexpr::CodecZenohWireexprHook<'f>>::show_table_entry(self, site, bytes, entry) {
            return Some(shown);
        }
        if let Some(shown) = <Self as super::codec_zenoh_ext_entry::CodecZenohExtEntryHook<'f>>::show_table_entry(self, site, bytes, entry) {
            return Some(shown);
        }
        if let Some(shown) = <Self as super::codec_zenoh_msg_put::CodecZenohMsgPutHook<'f>>::show_table_entry(self, site, bytes, entry) {
            return Some(shown);
        }
        if let Some(shown) = <Self as super::codec_zenoh_msg_del::CodecZenohMsgDelHook<'f>>::show_table_entry(self, site, bytes, entry) {
            return Some(shown);
        }
        if let Some(shown) = <Self as super::codec_zenoh_query::CodecZenohQueryHook<'f>>::show_table_entry(self, site, bytes, entry) {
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
        if let Some(set) = <Self as super::codec_zenoh_wireexpr::CodecZenohWireexprHook<'f>>::table_admission(self, entry, site) {
            return Some(set);
        }
        if let Some(set) = <Self as super::codec_zenoh_ext_entry::CodecZenohExtEntryHook<'f>>::table_admission(self, entry, site) {
            return Some(set);
        }
        if let Some(set) = <Self as super::codec_zenoh_msg_put::CodecZenohMsgPutHook<'f>>::table_admission(self, entry, site) {
            return Some(set);
        }
        if let Some(set) = <Self as super::codec_zenoh_msg_del::CodecZenohMsgDelHook<'f>>::table_admission(self, entry, site) {
            return Some(set);
        }
        if let Some(set) = <Self as super::codec_zenoh_query::CodecZenohQueryHook<'f>>::table_admission(self, entry, site) {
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
        <Self as super::codec_zenoh_wireexpr::CodecZenohWireexprHook<'f>>::table_refused(self, entry, site, refused)
            || <Self as super::codec_zenoh_ext_entry::CodecZenohExtEntryHook<'f>>::table_refused(self, entry, site, refused)
            || <Self as super::codec_zenoh_msg_put::CodecZenohMsgPutHook<'f>>::table_refused(self, entry, site, refused)
            || <Self as super::codec_zenoh_msg_del::CodecZenohMsgDelHook<'f>>::table_refused(self, entry, site, refused)
            || <Self as super::codec_zenoh_query::CodecZenohQueryHook<'f>>::table_refused(self, entry, site, refused)
    }
}

impl<'f, H: ?Sized> CodecZenohRequestHook<'f> for H where H: ::sce_forge_runtime::codec::ChainHook<'f, super::codec_zenoh_ext_entry::CodecZenohExtEntryView<'f>> + super::codec_zenoh_wireexpr::CodecZenohWireexprHook<'f> + super::codec_zenoh_ext_entry::CodecZenohExtEntryHook<'f> + super::codec_zenoh_msg_put::CodecZenohMsgPutHook<'f> + super::codec_zenoh_msg_del::CodecZenohMsgDelHook<'f> + super::codec_zenoh_query::CodecZenohQueryHook<'f> {}

/// A `CodecZenohRequestHook` as the hook the table of `CodecZenohRequestView` shows each chain entry to
/// (docs/adr/0180, D4): each entry is shown to the `ChainHook` of its type, as the
/// printed read shows it, and judged by what its chain admits where that hook reads
/// as a participant.
#[allow(dead_code)]
pub struct CodecZenohRequestTableHook<'h, H: ?Sized>(pub &'h mut H);

impl<'f, H: ?Sized + CodecZenohRequestHook<'f>> ::sce_forge_runtime::table::TableHook<'f> for CodecZenohRequestTableHook<'_, H> {
    fn admits(&self, entry: &'static ::sce_forge_runtime::table::TableKey) -> bool {
        <H as CodecZenohRequestHook<'f>>::table_admits(self.0, entry).unwrap_or(true)
    }

    fn entry(
        &mut self,
        site: ::sce_forge_runtime::codec::ChainSite,
        bytes: &'f [u8],
        entry: ::sce_forge_runtime::table::ShownEntry<'_, 'f>,
    ) -> Result<(), ::sce_forge_runtime::codec::EntryRefused> {
        <H as CodecZenohRequestHook<'f>>::show_table_entry(self.0, site, bytes, entry).unwrap_or(Ok(()))
    }

    fn admission(
        &self,
        entry: &'static ::sce_forge_runtime::table::TableKey,
        site: ::sce_forge_runtime::codec::ChainSite,
    ) -> &'static ::sce_forge_runtime::codec::AdmissionSet {
        <H as CodecZenohRequestHook<'f>>::table_admission(self.0, entry, site)
            .unwrap_or(&::sce_forge_runtime::codec::AdmissionSet::DOCUMENT)
    }

    fn refused(
        &mut self,
        entry: &'static ::sce_forge_runtime::table::TableKey,
        site: ::sce_forge_runtime::codec::ChainSite,
        refused: ::sce_forge_runtime::codec::RefusedEntry,
    ) {
        <H as CodecZenohRequestHook<'f>>::table_refused(self.0, entry, site, refused);
    }
}

/// How a list of `CodecZenohRequest` reads its entries when it carries nothing from one
/// entry to the next: one walk for every such list of every codec.
#[allow(dead_code)]
pub struct CodecZenohRequestWalk;

impl ::sce_forge_runtime::codec::ListWalk<0> for CodecZenohRequestWalk {
    type Entry<'b> = CodecZenohRequestView<'b>;

    #[inline(always)]
    fn read<'b>(_r: &mut SceReader<'b>, _a: &[u8; 0]) -> Self::Entry<'b> {
        CodecZenohRequestView::read_with(_r, &mut ())
    }

    fn advance(_e: &Self::Entry<'_>, _s: &mut [u8; 0]) {  }
}

impl<'f, H: CodecZenohRequestHook<'f>> ::sce_forge_runtime::codec::ListWalkWith<'f, H, 0> for CodecZenohRequestWalk {
    #[inline(always)]
    fn read_with(_r: &mut SceReader<'f>, _a: &[u8; 0], _h: &mut H) -> Self::Entry<'f> {
        CodecZenohRequestView::read_with(_r, _h)
    }
}

/// The number each carrier of `CodecZenohRequest` holds, by its place among its
/// fields: what the scan of a chain of it reads its rule's ranges off
/// (docs/adr/0173).
impl<'a> ::sce_forge_runtime::codec::EntryCarriers for CodecZenohRequestView<'a> {
    #[inline]
    fn carrier(&self, field: u8) -> u64 {
        match field {
            0 => u64::from(self.header),
            _ => 0,
        }
    }
}
// `CodecZenohRequestView` is what a decode of `CodecZenohRequest` learned, not a
// copy of what the wire repeated: a scalar, a string or a bytes field is held
// as `CodecZenohRequest` holds it, an embedded body or a variant arm as its
// own view, and a bounded list as the frame it was read from, how many entries
// it holds and what a walk needs to read them again (`ListView`). Its size
// depends on the number of fields and not on any `sce:max-count`, so moving
// one copies a few words however long its lists may be. `decode` refuses the
// frames `CodecZenohRequest::decode` refuses, with the same error: the entries
// are decoded once to check them, and a walk afterwards cannot fail.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq)]
pub enum CodecZenohRequestViewVariant<'a> {
    CodecZenohMsgPut(CodecZenohMsgPutView<'a>),
    CodecZenohMsgDel(CodecZenohMsgDelView<'a>),
    CodecZenohQuery(CodecZenohQueryView<'a>),
    Default {
        tag: CodecZenohRequestUnknownTag,
        body: CodecZenohQueryView<'a>,
    },
}

impl<'a> Default for CodecZenohRequestViewVariant<'a> {
    fn default() -> Self {
        Self::CodecZenohMsgPut(CodecZenohMsgPutView::default())
    }
}

/// The site the entries of the chain `extensions` are shown to a hook at
/// (docs/adr/0130), which a hook that tells its chains apart names rather
/// than spells (docs/adr/0199, D6).
pub const CODEC_ZENOH_REQUEST_EXTENSIONS_SITE: ::sce_forge_runtime::codec::ChainSite = ::sce_forge_runtime::codec::ChainSite { codec: "codec_zenoh_request", field: "extensions" };

/// How `extensions` reads its entries: the walk of every list of `CodecZenohExtEntryView` that
/// carries nothing from one entry to the next.
#[allow(dead_code)]
pub type CodecZenohRequestExtensionsWalk = super::codec_zenoh_ext_entry::CodecZenohExtEntryWalk;

/// How a view scans the chain `extensions` (docs/adr/0173): where it ends,
/// its depth, the bits of its entry's carrier that end it and the site its
/// entries are shown to a hook at, as data the runtime's one scan reads.
static CODEC_ZENOH_REQUEST_EXTENSIONS_SCAN: ::sce_forge_runtime::codec::ChainScanTable = ::sce_forge_runtime::codec::ChainScanTable::new(
    CODEC_ZENOH_REQUEST_EXTENSIONS_SITE,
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
pub struct CodecZenohRequestView<'a> {
    pub header: u8,
    pub rid: u64,
    pub keyexpr: CodecZenohWireexprView<'a>,
    pub extensions: ::sce_forge_runtime::codec::Maybe<Bounded<ListView<'a, super::codec_zenoh_ext_entry::CodecZenohExtEntryWalk, 0>, { usize::MAX }, 1>>,
    pub body: CodecZenohRequestViewVariant<'a>,
}

impl<'a> Default for CodecZenohRequestView<'a> {
    fn default() -> Self {
        Self {
            header: 0x1cu8,
            rid: Default::default(),
            keyexpr: Default::default(),
            extensions: Default::default(),
            body: CodecZenohRequestViewVariant::default(),
        }
    }
}

#[allow(dead_code)]
impl<'a> CodecZenohRequestView<'a> {
    /// A view with every field at its own type's [`Default`]: the destination
    /// [`Self::decode_into`] fills.
    pub fn new() -> Self {
        Self::default()
    }

    /// Decode the next frame from `cursor`: the bytes, the bounds and the
    /// errors of [`CodecZenohRequestIn::decode`], held as a view. On success the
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
    pub fn read_with<H: CodecZenohRequestHook<'a>>(cursor: &mut SceReader<'a>, _hook: &mut H) -> Self {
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
        let rid = cursor.read_vle_u64();
        #[allow(clippy::needless_late_init)]
        let keyexpr: CodecZenohWireexprView<'a>;
        keyexpr = CodecZenohWireexprView::read_with(cursor, (header >> 5) & 0x1, _hook);
        #[allow(clippy::needless_late_init)]
        let extensions: Option<Bounded<ListView<'a, super::codec_zenoh_ext_entry::CodecZenohExtEntryWalk, 0>, { usize::MAX }, 1>>;
        if (header & 0x80u8) != 0 {
            let _rest = cursor.rest();
            let ::sce_forge_runtime::codec::ChainScanned { count: _count, .. } = ::sce_forge_runtime::codec::walk_chain_with::<super::codec_zenoh_ext_entry::CodecZenohExtEntryWalk, _, _, 0>(cursor, &CODEC_ZENOH_REQUEST_EXTENSIONS_SCAN, _hook, ::sce_forge_runtime::codec::ChainScan { args: [] }, None);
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
            1u8 => CodecZenohRequestViewVariant::CodecZenohMsgPut(CodecZenohMsgPutView::read_with(cursor, _hook)),
            2u8 => CodecZenohRequestViewVariant::CodecZenohMsgDel(CodecZenohMsgDelView::read_with(cursor, _hook)),
            3u8 => CodecZenohRequestViewVariant::CodecZenohQuery(CodecZenohQueryView::read_with(cursor, _hook)),
            other => CodecZenohRequestViewVariant::Default {
                tag: CodecZenohRequestUnknownTag(other),
                body: CodecZenohQueryView::read_with(cursor, _hook),
            },
        };
        Self {
            header,
            rid,
            keyexpr,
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
    pub fn read_into_with<H: CodecZenohRequestHook<'a>>(cursor: &mut SceReader<'a>, _out: &mut Self, _hook: &mut H) {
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
        let rid = cursor.read_vle_u64();
        CodecZenohWireexprView::read_into_with(cursor, &mut _out.keyexpr, (header >> 5) & 0x1, _hook);
        #[allow(clippy::needless_late_init)]
        let extensions: Option<Bounded<ListView<'a, super::codec_zenoh_ext_entry::CodecZenohExtEntryWalk, 0>, { usize::MAX }, 1>>;
        if (header & 0x80u8) != 0 {
            let _rest = cursor.rest();
            let ::sce_forge_runtime::codec::ChainScanned { count: _count, .. } = ::sce_forge_runtime::codec::walk_chain_with::<super::codec_zenoh_ext_entry::CodecZenohExtEntryWalk, _, _, 0>(cursor, &CODEC_ZENOH_REQUEST_EXTENSIONS_SCAN, _hook, ::sce_forge_runtime::codec::ChainScan { args: [] }, None);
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
            1u8 => {
                if let CodecZenohRequestViewVariant::CodecZenohMsgPut(_b) = &mut _out.body {
                    CodecZenohMsgPutView::read_into_with(cursor, _b, _hook);
                } else {
                    _out.body = CodecZenohRequestViewVariant::CodecZenohMsgPut(CodecZenohMsgPutView::read_with(cursor, _hook));
                }
            }
            2u8 => {
                if let CodecZenohRequestViewVariant::CodecZenohMsgDel(_b) = &mut _out.body {
                    CodecZenohMsgDelView::read_into_with(cursor, _b, _hook);
                } else {
                    _out.body = CodecZenohRequestViewVariant::CodecZenohMsgDel(CodecZenohMsgDelView::read_with(cursor, _hook));
                }
            }
            3u8 => {
                if let CodecZenohRequestViewVariant::CodecZenohQuery(_b) = &mut _out.body {
                    CodecZenohQueryView::read_into_with(cursor, _b, _hook);
                } else {
                    _out.body = CodecZenohRequestViewVariant::CodecZenohQuery(CodecZenohQueryView::read_with(cursor, _hook));
                }
            }
            other => {
                if let CodecZenohRequestViewVariant::Default { tag: _t, body: _b } = &mut _out.body {
                    *_t = CodecZenohRequestUnknownTag(other);
                    CodecZenohQueryView::read_into_with(cursor, _b, _hook);
                } else {
                    _out.body = CodecZenohRequestViewVariant::Default {
                        tag: CodecZenohRequestUnknownTag(other),
                        body: CodecZenohQueryView::read_with(cursor, _hook),
                    };
                }
            }
        }
        _out.header = header;
        _out.rid = rid;
        _out.extensions = extensions.into();

    }

    /// [`Self::decode_into`] with each chain entry shown to `hook`
    /// ([`Self::read_into_with`]), read where `_out` stands
    /// (docs/adr/0227); the frame's verdict is the first refusal, the hook's
    /// among them.
    pub fn decode_with<H: CodecZenohRequestHook<'a>>(cursor: &mut SceCursor<'a>, _out: &mut Self, hook: &mut H) -> Result<(), CodecError> {
        cursor.read_frame(|cursor| Self::read_into_with(cursor, _out, hook))
    }

    /// Fill `_out`, the builder form [`CodecZenohRequestIn`] a sender fills and
    /// encodes, with what this view says: every field, each embedded body, the
    /// variant arm, and each list entry as the walk yields it, built in the
    /// destination where it will live. Fails only where the destination cannot
    /// hold it, which a destination of the same declared bounds does.
    // The name every view's method has (ADR 0049), which borrows because a
    // view is read, not consumed. Clippy leaves an exported method's name
    // alone; a crate that includes this module privately is asked to rename
    // it, and the one name is what lets a codec reach every view it holds.
    #[allow(clippy::wrong_self_convention)]
    pub fn into_builder<D>(&self, _out: &mut CodecZenohRequestIn<::sce_forge_runtime::codec::Lent<'a, D>>) -> Result<(), CodecError> where D: CodecZenohRequestLentStorage {
        _out.header = self.header;
        _out.rid = self.rid;
        self.keyexpr.into_builder(&mut _out.keyexpr)?;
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
            CodecZenohRequestViewVariant::CodecZenohMsgPut(_b) => {
                _out.body = CodecZenohRequestVariantIn::CodecZenohMsgPut(Default::default());
                if let CodecZenohRequestVariantIn::CodecZenohMsgPut(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecZenohRequestViewVariant::CodecZenohMsgDel(_b) => {
                _out.body = CodecZenohRequestVariantIn::CodecZenohMsgDel(Default::default());
                if let CodecZenohRequestVariantIn::CodecZenohMsgDel(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecZenohRequestViewVariant::CodecZenohQuery(_b) => {
                _out.body = CodecZenohRequestVariantIn::CodecZenohQuery(Default::default());
                if let CodecZenohRequestVariantIn::CodecZenohQuery(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecZenohRequestViewVariant::Default { tag, body } => {
                _out.body = CodecZenohRequestVariantIn::Default {
                    tag: *tag,
                    body: Default::default(),
                };
                if let CodecZenohRequestVariantIn::Default { body: _o, .. } = &mut _out.body {
                    body.into_builder(_o)?;
                }
            }
        }
        Ok(())
    }


    /// Encode what this view says into the caller-owned sink: the bytes
    /// [`CodecZenohRequestIn::encode`] writes for the value [`Self::into_builder`]
    /// fills, written straight from the view, walking each list, without the
    /// builder. It writes the canonical wire, not the frame the view was decoded
    /// from, so a frame `decode` accepted in a form that is not canonical is
    /// not passed on as it came.
    pub fn encode<S: SceSink>(&self, w: &mut S) -> Result<(), S::Error> {
        CodecZenohRequestWire::encode_form(self, w)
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
// `CodecZenohRequest<'a>` above is a zero-copy view borrowing the decode
// buffer. Consumers that persist a decoded value beyond the buffer's
// lifetime — including the self-contained bounded-collection that stores
// elements by value — call `.try_into_owned()` for this lifetime-free
// `CodecZenohRequestOwned`. The rkyv-style Archived(borrowed) ↔ native
// (owned) split, both generated from the one SCXML source (SSOT).
//
// The owned form is parameterised by a storage profile rather than fixed at
// build-configuration time: `CodecZenohRequestOwned<Heap>` holds growable
// containers with the declared capacities advisory, `CodecZenohRequestOwned<Inline>`
// holds every field inline at its declared capacity and never allocates, and
// both exist in the same binary. `CodecZenohRequestOwned` alone is the build's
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
// `let v: CodecZenohRequestOwned = CodecZenohRequestOwned { .. };`
// — because the fields reach the profile through its associated container
// types, which cannot be run backwards to recover the profile from a value.
// Naming it once is also what lets each field's container infer, so no call
// site repeats a capacity. A capacity is not in this file at all except as
// what `Inline` holds: a deployment answers for the same tags from its own.

#[allow(dead_code)]
impl<'a, D> CodecZenohRequestVariantIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecZenohRequestLentStorage {
    /// Deep-copy this borrowed variant body into its owned mirror at the
    /// given storage profile. Fallible because a borrowed arm body's own
    /// projection re-checks its declared capacities (the same bounds decode
    /// enforces) — on the growable profile no check can fire.
    pub fn try_into_owned_in<S: CodecZenohRequestFrom<'a>>(self) -> Result<CodecZenohRequestOwnedVariant<S>, CodecError> {
        Ok(match self {
            Self::CodecZenohMsgPut(_b) => CodecZenohRequestOwnedVariant::CodecZenohMsgPut(_b.try_into_owned_in::<S>()?),
            Self::CodecZenohMsgDel(_b) => CodecZenohRequestOwnedVariant::CodecZenohMsgDel(_b.try_into_owned_in::<S>()?),
            Self::CodecZenohQuery(_b) => CodecZenohRequestOwnedVariant::CodecZenohQuery(_b.try_into_owned_in::<S>()?),
            Self::Default { tag, body } => CodecZenohRequestOwnedVariant::Default { tag, body: body.try_into_owned_in::<S>()? },
        })
    }
}

#[allow(dead_code)]
impl<S: CodecZenohRequestStorage> CodecZenohRequestOwnedVariant<S> {
    /// Re-borrow this owned variant body back into its borrowed mirror —
    /// the inverse of the projection above. Reuses the borrowed view's
    /// single `encode`; the owned form deliberately carries no encode of
    /// its own.
    pub fn try_as_borrowed(&self) -> Result<CodecZenohRequestVariantIn<::sce_forge_runtime::codec::Lent<'_, S>>, CodecError> {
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
    pub fn try_as_borrowed_into<'o>(&'o self, _out: &mut CodecZenohRequestVariantIn<::sce_forge_runtime::codec::Lent<'o, S>>) -> Result<(), CodecError> {
        match self {
            CodecZenohRequestOwnedVariant::CodecZenohMsgPut(_b) => {
                *_out = CodecZenohRequestVariantIn::CodecZenohMsgPut(Default::default());
                if let CodecZenohRequestVariantIn::CodecZenohMsgPut(_o) = _out {
                    _b.try_as_borrowed_into(_o)?;
                }
            }
            CodecZenohRequestOwnedVariant::CodecZenohMsgDel(_b) => {
                *_out = CodecZenohRequestVariantIn::CodecZenohMsgDel(Default::default());
                if let CodecZenohRequestVariantIn::CodecZenohMsgDel(_o) = _out {
                    _b.try_as_borrowed_into(_o)?;
                }
            }
            CodecZenohRequestOwnedVariant::CodecZenohQuery(_b) => {
                *_out = CodecZenohRequestVariantIn::CodecZenohQuery(Default::default());
                if let CodecZenohRequestVariantIn::CodecZenohQuery(_o) = _out {
                    _b.try_as_borrowed_into(_o)?;
                }
            }
            CodecZenohRequestOwnedVariant::Default { tag, body } => {
                *_out = CodecZenohRequestVariantIn::Default { tag: *tag, body: Default::default() };
                if let CodecZenohRequestVariantIn::Default { body: _o, .. } = _out {
                    body.try_as_borrowed_into(_o)?;
                }
            }
        }
        Ok(())
    }
}

// The lent value at any profile `D` that holds its lists: what a decode of a
// frame gives where bytes and text borrow it, `CodecZenohRequest<'a>` being it
// at `Inline` (docs/adr/0077 §7).
#[allow(dead_code)]
impl<'a, D> CodecZenohRequestIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecZenohRequestLentStorage {
    /// Deep-copy this borrowed zero-copy view into an owned, lifetime-free
    /// [`CodecZenohRequestOwned`] held in the given storage profile. Call at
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
    pub fn try_into_owned_in<S: CodecZenohRequestFrom<'a>>(self) -> Result<CodecZenohRequestOwned<S>, CodecError> {
        Ok(CodecZenohRequestOwned {
            header: self.header,
            rid: self.rid,
            keyexpr: self.keyexpr.try_into_owned_in::<S>()?,
            extensions: ::sce_forge_runtime::codec::try_collect_optional(self.extensions, |_e| _e.try_into_owned_in::<S>())?,
            body: self.body.try_into_owned_in::<S>()?,
        })
    }

    // No projection at the build's default profile: on the heap-free tier
    // that is `Inline`, which holds no field whose protocol states no bound
    // (docs/adr/0077 §7). Name the profile, `try_into_owned_in::<S>()`.
}

#[allow(dead_code)]
impl<S: CodecZenohRequestStorage> CodecZenohRequestOwned<S> {
    /// Re-borrow this owned value back into the zero-copy borrowed view —
    /// the inverse of `try_into_owned_in`. `encode` lives only on the
    /// borrowed view (the owned form is read-only), so an owned consumer
    /// reaches it via `try_as_borrowed` then `encode` / `encode_to_vec`.
    /// Each field is projected by reference — a cheap re-borrow, not a copy.
    /// Fallible: a bounded `<sce:repeat>` / `<sce:tlv-chain>` list holding
    /// more than its declared `N` raises `CodecError::TooManyElements` — the
    /// same bound decode enforces. Only a growable profile can hold such a
    /// list; on the inline profile the source is already within bounds.
    pub fn try_as_borrowed(&self) -> Result<CodecZenohRequestIn<::sce_forge_runtime::codec::Lent<'_, S>>, CodecError> {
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
    pub fn try_as_borrowed_into<'o>(&'o self, _out: &mut CodecZenohRequestIn<::sce_forge_runtime::codec::Lent<'o, S>>) -> Result<(), CodecError> {
        _out.header = self.header;
        _out.rid = self.rid;
        self.keyexpr.as_borrowed_into(&mut _out.keyexpr);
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
    pub fn transcode_in<D: for<'x> CodecZenohRequestFrom<'x>>(&self) -> Result<CodecZenohRequestOwned<D>, CodecError> {
        self.try_as_borrowed()?.try_into_owned_in::<D>()
    }
}
