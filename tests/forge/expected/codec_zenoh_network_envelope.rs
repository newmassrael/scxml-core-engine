#![doc = "SCE-MAP: codec_zenoh_network_envelope:60 :: _forge_body"]
// SCE-MAP: codec_zenoh_network_envelope:60 :: _forge_body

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

use super::codec_zenoh_push::CodecZenohPush;

use super::codec_zenoh_interest::CodecZenohInterestView;
use super::codec_zenoh_response_final::CodecZenohResponseFinalView;
use super::codec_zenoh_response::CodecZenohResponseView;
use super::codec_zenoh_request::CodecZenohRequestView;
use super::codec_zenoh_push::CodecZenohPushView;
use super::codec_zenoh_declare::CodecZenohDeclareView;
use super::codec_zenoh_oam::CodecZenohOamView;

/// A tag `CodecZenohNetworkEnvelope` names no arm for, which its default arm holds: a
/// value inside the 5 bits the tag is read from and outside
/// every arm's tag (docs/adr/0065 §6 R3). A default arm is written with the tag
/// it holds and read back as the default arm, so no tag it holds is refused.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct CodecZenohNetworkEnvelopeUnknownTag(u8);

#[allow(dead_code)]
impl CodecZenohNetworkEnvelopeUnknownTag {
    /// `tag` as a tag no arm names, or `None` when it is past the tag's bits or
    /// is an arm's.
    pub const fn new(tag: u8) -> Option<Self> {
        match tag {
            25..=31 => None,
            _ if tag > 31 => None,
            _ => Some(Self(tag)),
        }
    }

    /// The tag.
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl ::sce_forge_runtime::codec::UnknownTag for CodecZenohNetworkEnvelopeUnknownTag {
    const SPACE: ::sce_forge_runtime::codec::TagSpace =
        ::sce_forge_runtime::codec::TagSpace::new(31, &[(25, 31)]);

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
use super::codec_zenoh_interest::CodecZenohInterestOwned;
use super::codec_zenoh_response_final::CodecZenohResponseFinalOwned;
use super::codec_zenoh_response::CodecZenohResponseOwned;
use super::codec_zenoh_request::CodecZenohRequestOwned;
use super::codec_zenoh_declare::CodecZenohDeclareOwned;
use super::codec_zenoh_oam::CodecZenohOamOwned;
/// What `CodecZenohNetworkEnvelopeIn` and the codecs it holds ask of a storage profile.
#[allow(dead_code)]
pub trait CodecZenohNetworkEnvelopeStorage: ::core::fmt::Debug + Clone + PartialEq + super::codec_zenoh_interest::CodecZenohInterestStorage + super::codec_zenoh_response_final::CodecZenohResponseFinalStorage + super::codec_zenoh_response::CodecZenohResponseStorage + super::codec_zenoh_request::CodecZenohRequestStorage + super::codec_zenoh_declare::CodecZenohDeclareStorage + super::codec_zenoh_oam::CodecZenohOamStorage {}

impl<S: ::core::fmt::Debug + Clone + PartialEq + super::codec_zenoh_interest::CodecZenohInterestStorage + super::codec_zenoh_response_final::CodecZenohResponseFinalStorage + super::codec_zenoh_response::CodecZenohResponseStorage + super::codec_zenoh_request::CodecZenohRequestStorage + super::codec_zenoh_declare::CodecZenohDeclareStorage + super::codec_zenoh_oam::CodecZenohOamStorage> CodecZenohNetworkEnvelopeStorage for S {}

/// What `CodecZenohNetworkEnvelopeIn<Lent<'a, D>>` asks of the profile `D`: how it holds
/// the lists of `CodecZenohNetworkEnvelope` and of the codecs it holds, since the lent
/// form borrows every byte string and text from the frame (docs/adr/0077 §7).
#[allow(dead_code)]
pub trait CodecZenohNetworkEnvelopeLentStorage: ::core::fmt::Debug + Clone + PartialEq + super::codec_zenoh_interest::CodecZenohInterestLentStorage + super::codec_zenoh_response_final::CodecZenohResponseFinalLentStorage + super::codec_zenoh_response::CodecZenohResponseLentStorage + super::codec_zenoh_request::CodecZenohRequestLentStorage + super::codec_zenoh_declare::CodecZenohDeclareLentStorage + super::codec_zenoh_oam::CodecZenohOamLentStorage {}

impl<D: ::core::fmt::Debug + Clone + PartialEq + super::codec_zenoh_interest::CodecZenohInterestLentStorage + super::codec_zenoh_response_final::CodecZenohResponseFinalLentStorage + super::codec_zenoh_response::CodecZenohResponseLentStorage + super::codec_zenoh_request::CodecZenohRequestLentStorage + super::codec_zenoh_declare::CodecZenohDeclareLentStorage + super::codec_zenoh_oam::CodecZenohOamLentStorage> CodecZenohNetworkEnvelopeLentStorage for D {}

/// What a decode of a frame of the lifetime `'f` asks of a storage profile
/// beside CodecZenohNetworkEnvelopeStorage: how it stores each field of that frame.
/// Where the build reads the value by its table, the profile also states
/// itself (CodecZenohNetworkEnvelopeStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecZenohNetworkEnvelopeFrom<'f>: CodecZenohNetworkEnvelopeStorage + super::codec_zenoh_interest::CodecZenohInterestFrom<'f> + super::codec_zenoh_response_final::CodecZenohResponseFinalFrom<'f> + super::codec_zenoh_response::CodecZenohResponseFrom<'f> + super::codec_zenoh_request::CodecZenohRequestFrom<'f> + super::codec_zenoh_declare::CodecZenohDeclareFrom<'f> + super::codec_zenoh_oam::CodecZenohOamFrom<'f> {
    /// Read a `CodecZenohNetworkEnvelopeIn` through `cursor` in the form the build
    /// gives it: by its table, or by its printed body.
    #[doc(hidden)]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecZenohNetworkEnvelopeIn<Self>
    where
        Self: Sized;

    /// [`Self::read_by_form`] into `out`, which the read writes over.
    #[doc(hidden)]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecZenohNetworkEnvelopeIn<Self>)
    where
        Self: Sized;
}

impl<'f, S: CodecZenohNetworkEnvelopeStorage + super::codec_zenoh_interest::CodecZenohInterestFrom<'f> + super::codec_zenoh_response_final::CodecZenohResponseFinalFrom<'f> + super::codec_zenoh_response::CodecZenohResponseFrom<'f> + super::codec_zenoh_request::CodecZenohRequestFrom<'f> + super::codec_zenoh_declare::CodecZenohDeclareFrom<'f> + super::codec_zenoh_oam::CodecZenohOamFrom<'f>> CodecZenohNetworkEnvelopeFrom<'f> for S {
    #[inline]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecZenohNetworkEnvelopeIn<S> {
        CodecZenohNetworkEnvelopeIn::<S>::read(cursor)
    }

    #[inline]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecZenohNetworkEnvelopeIn<S>) {
        CodecZenohNetworkEnvelopeIn::<S>::read_into(cursor, out);
    }
}

/// What a table of `CodecZenohNetworkEnvelopeIn`, or of a codec it holds, asks of a
/// storage profile beside CodecZenohNetworkEnvelopeStorage: that the profile and the
/// container of each field state their layouts (docs/adr/0180, D2). The impls
/// that read and write a value by its table ask it, and no public signature
/// does; the profile holds every codec its build keeps printed without it.
#[allow(dead_code)]
pub trait CodecZenohNetworkEnvelopeStated: CodecZenohNetworkEnvelopeStorage + ::sce_forge_runtime::table::StatedProfile + super::codec_zenoh_interest::CodecZenohInterestStated + super::codec_zenoh_response_final::CodecZenohResponseFinalStated + super::codec_zenoh_response::CodecZenohResponseStated + super::codec_zenoh_request::CodecZenohRequestStated + super::codec_zenoh_declare::CodecZenohDeclareStated + super::codec_zenoh_oam::CodecZenohOamStated {}

impl<S: CodecZenohNetworkEnvelopeStorage + ::sce_forge_runtime::table::StatedProfile + super::codec_zenoh_interest::CodecZenohInterestStated + super::codec_zenoh_response_final::CodecZenohResponseFinalStated + super::codec_zenoh_response::CodecZenohResponseStated + super::codec_zenoh_request::CodecZenohRequestStated + super::codec_zenoh_declare::CodecZenohDeclareStated + super::codec_zenoh_oam::CodecZenohOamStated> CodecZenohNetworkEnvelopeStated for S {}

/// What an encode of `CodecZenohNetworkEnvelopeIn` asks of a storage profile beside
/// CodecZenohNetworkEnvelopeStorage: that each codec it holds is written at the profile
/// too, and where the build writes the value by its table, that the profile
/// states itself (CodecZenohNetworkEnvelopeStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecZenohNetworkEnvelopeWrite: CodecZenohNetworkEnvelopeStorage + super::codec_zenoh_interest::CodecZenohInterestWrite + super::codec_zenoh_response_final::CodecZenohResponseFinalWrite + super::codec_zenoh_response::CodecZenohResponseWrite + super::codec_zenoh_request::CodecZenohRequestWrite + super::codec_zenoh_declare::CodecZenohDeclareWrite + super::codec_zenoh_oam::CodecZenohOamWrite {
    /// Write `value` into `w` in the form the build gives it: by its table,
    /// or by its printed body, with the flags a parent sets where the codec
    /// has any (docs/adr/0180, D5).
    #[doc(hidden)]
    fn write_by_form<K: SceSink>(value: &CodecZenohNetworkEnvelopeIn<Self>, w: &mut K) -> Result<(), K::Error>
    where
        Self: Sized;
}

impl<S: CodecZenohNetworkEnvelopeStorage + super::codec_zenoh_interest::CodecZenohInterestWrite + super::codec_zenoh_response_final::CodecZenohResponseFinalWrite + super::codec_zenoh_response::CodecZenohResponseWrite + super::codec_zenoh_request::CodecZenohRequestWrite + super::codec_zenoh_declare::CodecZenohDeclareWrite + super::codec_zenoh_oam::CodecZenohOamWrite> CodecZenohNetworkEnvelopeWrite for S {
    #[inline]
    fn write_by_form<K: SceSink>(value: &CodecZenohNetworkEnvelopeIn<S>, w: &mut K) -> Result<(), K::Error> {
        CodecZenohNetworkEnvelopeWire::write_printed(value, w)
    }
}
// `CodecZenohNetworkEnvelopeIn<S>` is the one value this codec has, at the storage
// profile `S` (docs/adr/0077 §7). `CodecZenohNetworkEnvelope<'a>` is it on `Lent`, which
// borrows bytes and text from the frame, and `CodecZenohNetworkEnvelopeOwned<S>` names it
// at a profile that holds them.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
pub struct CodecZenohNetworkEnvelopeIn<S: CodecZenohNetworkEnvelopeStorage> {
    pub body: CodecZenohNetworkEnvelopeVariantIn<S>,
}

// No eager form at the default profile: `Lent<'a>` holds each list as `Inline`
// does, and `Inline` holds no list whose protocol states no bound
// (docs/adr/0077 §7). Name the eager form at a profile that holds its lists,
// `CodecZenohNetworkEnvelopeIn<Lent<'a, D>>`.

/// The value at a profile that holds its bytes and text, named
/// with the profile: the build's default on the heap-free tier is `Inline`, which
/// holds no field whose protocol states no bound (docs/adr/0077 §7).
#[allow(dead_code)]
pub type CodecZenohNetworkEnvelopeOwned<S> = CodecZenohNetworkEnvelopeIn<S>;

impl<S: CodecZenohNetworkEnvelopeStorage> Default for CodecZenohNetworkEnvelopeIn<S> {
    fn default() -> Self {
        Self {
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
pub enum CodecZenohNetworkEnvelopeVariantIn<S: CodecZenohNetworkEnvelopeStorage> {
    CodecZenohInterest(CodecZenohInterestOwned<S>),
    CodecZenohResponseFinal(CodecZenohResponseFinalOwned<S>),
    CodecZenohResponse(CodecZenohResponseOwned<S>),
    CodecZenohRequest(CodecZenohRequestOwned<S>),
    CodecZenohPush(CodecZenohPush),
    CodecZenohDeclare(CodecZenohDeclareOwned<S>),
    CodecZenohOam(CodecZenohOamOwned<S>),
    Default {
        tag: CodecZenohNetworkEnvelopeUnknownTag,
        body: CodecZenohOamOwned<S>,
    },
}


#[allow(dead_code)]
pub type CodecZenohNetworkEnvelopeOwnedVariant<S> = CodecZenohNetworkEnvelopeVariantIn<S>;

impl<S: CodecZenohNetworkEnvelopeStorage> Default for CodecZenohNetworkEnvelopeVariantIn<S> {
    fn default() -> Self {
        // RFC variant-default-uniformity: pick the declared default
        // arm (`<sce:arm default="true"/>`) so a freshly-constructed
        // envelope round-trips byte-exactly through `encode() ->
        // decode()` — pairs with the inner codec's `<sce:flag value=>`
        // -baked `Default::default()` to close the dispatch loop.
        Self::CodecZenohOam(CodecZenohOamOwned::<S>::default())
    }
}

// `CodecZenohNetworkEnvelope` is not a table of its value's layout (docs/adr/0180, D1):
// its variant's tag is a byte its arm's body reads again, which no table states, so every build reads and writes it by its printed body.

#[allow(dead_code)]
impl<S: CodecZenohNetworkEnvelopeStorage> CodecZenohNetworkEnvelopeIn<S> {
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
    pub fn decode<'f>(cursor: &mut SceCursor<'f>) -> Result<Self, CodecError> where S: CodecZenohNetworkEnvelopeFrom<'f> {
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
    pub fn decode_into<'f>(cursor: &mut SceCursor<'f>, _out: &mut Self) -> Result<(), CodecError> where S: CodecZenohNetworkEnvelopeFrom<'f> {
        cursor.read_frame(|cursor| Self::read_into(cursor, _out))
    }

    /// Read the frame through `cursor`, the frame's reader, into `_out`: every
    /// read total, each refusal recorded in the reader and the first of them
    /// the frame's verdict, which the reader says once the frame is read
    /// (docs/adr/0128). A codec that embeds or dispatches to this one reads it
    /// through its own reader, so one frame has one verdict, and through this
    /// one function, out of line where the set reads it from two sites or more
    /// so that no site holds a copy (docs/adr/0136, docs/adr/0137).
    pub fn read_into<'f>(cursor: &mut SceReader<'f>, _out: &mut Self) where S: CodecZenohNetworkEnvelopeFrom<'f> {
        // RFC §synth-5-B peek-byte / streaming-prefix:
        // streaming prefix decode (variable-length fields supported via
        // per-field present_if/tlv-chain/embed/repeat helpers). Peek-byte
        // mode additionally peeks the cursor's next byte for the variant
        // tag without advancing — the arm body decoder reads the peeked
        // byte as its own header byte (Zenoh response/request body MID
        // dispatch shape per network.c:347-364 + 220-235).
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
            25u8 => {
                if !matches!(_out.body, CodecZenohNetworkEnvelopeVariantIn::CodecZenohInterest(_)) {
                    _out.body = CodecZenohNetworkEnvelopeVariantIn::CodecZenohInterest(CodecZenohInterestOwned::<S>::default());
                }
                if let CodecZenohNetworkEnvelopeVariantIn::CodecZenohInterest(_b) = &mut _out.body {
                    CodecZenohInterestOwned::<S>::read_into(cursor, _b);
                }
            }
            26u8 => {
                if !matches!(_out.body, CodecZenohNetworkEnvelopeVariantIn::CodecZenohResponseFinal(_)) {
                    _out.body = CodecZenohNetworkEnvelopeVariantIn::CodecZenohResponseFinal(CodecZenohResponseFinalOwned::<S>::default());
                }
                if let CodecZenohNetworkEnvelopeVariantIn::CodecZenohResponseFinal(_b) = &mut _out.body {
                    CodecZenohResponseFinalOwned::<S>::read_into(cursor, _b);
                }
            }
            27u8 => {
                if !matches!(_out.body, CodecZenohNetworkEnvelopeVariantIn::CodecZenohResponse(_)) {
                    _out.body = CodecZenohNetworkEnvelopeVariantIn::CodecZenohResponse(CodecZenohResponseOwned::<S>::default());
                }
                if let CodecZenohNetworkEnvelopeVariantIn::CodecZenohResponse(_b) = &mut _out.body {
                    CodecZenohResponseOwned::<S>::read_into(cursor, _b);
                }
            }
            28u8 => {
                if !matches!(_out.body, CodecZenohNetworkEnvelopeVariantIn::CodecZenohRequest(_)) {
                    _out.body = CodecZenohNetworkEnvelopeVariantIn::CodecZenohRequest(CodecZenohRequestOwned::<S>::default());
                }
                if let CodecZenohNetworkEnvelopeVariantIn::CodecZenohRequest(_b) = &mut _out.body {
                    CodecZenohRequestOwned::<S>::read_into(cursor, _b);
                }
            }
            29u8 => {
                if !matches!(_out.body, CodecZenohNetworkEnvelopeVariantIn::CodecZenohPush(_)) {
                    _out.body = CodecZenohNetworkEnvelopeVariantIn::CodecZenohPush(CodecZenohPush::default());
                }
                if let CodecZenohNetworkEnvelopeVariantIn::CodecZenohPush(_b) = &mut _out.body {
                    CodecZenohPush::read_into(cursor, _b);
                }
            }
            30u8 => {
                if !matches!(_out.body, CodecZenohNetworkEnvelopeVariantIn::CodecZenohDeclare(_)) {
                    _out.body = CodecZenohNetworkEnvelopeVariantIn::CodecZenohDeclare(CodecZenohDeclareOwned::<S>::default());
                }
                if let CodecZenohNetworkEnvelopeVariantIn::CodecZenohDeclare(_b) = &mut _out.body {
                    CodecZenohDeclareOwned::<S>::read_into(cursor, _b);
                }
            }
            31u8 => {
                if !matches!(_out.body, CodecZenohNetworkEnvelopeVariantIn::CodecZenohOam(_)) {
                    _out.body = CodecZenohNetworkEnvelopeVariantIn::CodecZenohOam(CodecZenohOamOwned::<S>::default());
                }
                if let CodecZenohNetworkEnvelopeVariantIn::CodecZenohOam(_b) = &mut _out.body {
                    CodecZenohOamOwned::<S>::read_into(cursor, _b);
                }
            }
            other => {
                if let CodecZenohNetworkEnvelopeVariantIn::Default { tag, .. } = &mut _out.body {
                    *tag = CodecZenohNetworkEnvelopeUnknownTag(other);
                } else {
                    _out.body = CodecZenohNetworkEnvelopeVariantIn::Default {
                        tag: CodecZenohNetworkEnvelopeUnknownTag(other),
                        body: CodecZenohOamOwned::<S>::default(),
                    };
                }
                if let CodecZenohNetworkEnvelopeVariantIn::Default { body: _b, .. } = &mut _out.body {
                    CodecZenohOamOwned::<S>::read_into(cursor, _b);
                }
            }
        }

    }

    /// [`Self::read_into`] of a value of its own: a list's entry, which the
    /// list then holds.
    pub fn read<'f>(cursor: &mut SceReader<'f>) -> Self where S: CodecZenohNetworkEnvelopeFrom<'f> {
        let mut _out = Self::default();
        Self::read_into(cursor, &mut _out);
        _out
    }


    /// Encode `self` into the caller-owned sink. Every value has a frame
    /// (docs/adr/0065), so the only error is the sink's own:
    /// `CodecError::BufferOverflow` from a bounded sink when the destination
    /// has insufficient remaining capacity, and none from a sink that cannot
    /// refuse (`VecSink`, `CountSink`).
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> where S: CodecZenohNetworkEnvelopeWrite {
        CodecZenohNetworkEnvelopeWire::encode_form(self, w)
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
        pub fn encode_to_vec(&self) -> Vec<u8> where S: CodecZenohNetworkEnvelopeWrite {
            let mut _sce_v: Vec<u8> = Vec::new();
            let Ok(()) = self.encode(&mut VecSink::new(&mut _sce_v));
            _sce_v
        }
    }
}

/// The arm of `CodecZenohNetworkEnvelope`'s variant a value holds, each arm's body as the
/// source it says. The tag is not among them: `CodecZenohNetworkEnvelope` derives it from
/// the arm, as it derives a length, and a default arm presents the tag
/// it could not name.
// A default arm's tag is read by the codec that embeds this one and
// derives its own carrier bits from the arm, which not every build uses.
#[allow(dead_code)]
pub enum CodecZenohNetworkEnvelopeVariantForm<'s, A0: ?Sized, A1: ?Sized, A2: ?Sized, A3: ?Sized, A4: ?Sized, A5: ?Sized, A6: ?Sized, D: ?Sized> {
    CodecZenohInterest(&'s A0),
    CodecZenohResponseFinal(&'s A1),
    CodecZenohResponse(&'s A2),
    CodecZenohRequest(&'s A3),
    CodecZenohPush(&'s A4),
    CodecZenohDeclare(&'s A5),
    CodecZenohOam(&'s A6),
    Default { tag: CodecZenohNetworkEnvelopeUnknownTag, body: &'s D },
}

impl<'s, A0: ?Sized, A1: ?Sized, A2: ?Sized, A3: ?Sized, A4: ?Sized, A5: ?Sized, A6: ?Sized, D: ?Sized> CodecZenohNetworkEnvelopeVariantForm<'s, A0, A1, A2, A3, A4, A5, A6, D> {
    /// The tag of the arm this is: the value the document gives a known
    /// arm, and the tag a default arm holds. It is the tag the encode
    /// writes, or the one a caller hands the decode for a variant whose
    /// wire form carries none.
    pub fn tag(&self) -> u8 {
        match self {
            Self::CodecZenohInterest(_) => 25,
            Self::CodecZenohResponseFinal(_) => 26,
            Self::CodecZenohResponse(_) => 27,
            Self::CodecZenohRequest(_) => 28,
            Self::CodecZenohPush(_) => 29,
            Self::CodecZenohDeclare(_) => 30,
            Self::CodecZenohOam(_) => 31,
            Self::Default { tag, .. } => tag.get(),
        }
    }
}

// ── Form (docs/adr/0180, D5) ─────────────────────────────────────────
/// What a form of `CodecZenohNetworkEnvelope` says beside the arm of its variant: its presented
/// fields, which the entry of an arm (`CodecZenohNetworkEnvelopeWire::encode_{arm}`) reads
/// apart from the arm's body (docs/adr/0171).
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecZenohNetworkEnvelopeSource`], by filling the
/// parts ([`CodecZenohNetworkEnvelopeParts::of`]).
#[doc(hidden)]
pub trait CodecZenohNetworkEnvelopeEnvelopeForm: ::sce_forge_runtime::__private::Form {
}

/// The forms of `CodecZenohNetworkEnvelope` its printed body writes: their fields
/// ([`CodecZenohNetworkEnvelopeEnvelopeForm`]) and the arm of the variant each holds, written by the
/// form the build gives the codec.
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecZenohNetworkEnvelopeSource`], by filling the
/// parts ([`CodecZenohNetworkEnvelopeParts::of`]).
#[doc(hidden)]
pub trait CodecZenohNetworkEnvelopeForm: CodecZenohNetworkEnvelopeEnvelopeForm {
    /// The arm of the variant this value holds.
    fn body(&self) -> CodecZenohNetworkEnvelopeVariantForm<'_, impl super::codec_zenoh_interest::CodecZenohInterestForm, impl super::codec_zenoh_response_final::CodecZenohResponseFinalForm, impl super::codec_zenoh_response::CodecZenohResponseForm, impl super::codec_zenoh_request::CodecZenohRequestForm, impl super::codec_zenoh_push::CodecZenohPushForm, impl super::codec_zenoh_declare::CodecZenohDeclareForm, impl super::codec_zenoh_oam::CodecZenohOamForm, impl super::codec_zenoh_oam::CodecZenohOamForm>;

    /// Write the value into `w` by the form the build gives the codec: its
    /// printed body, or its table. A parent writes a value it holds
    /// through this, whatever form the value is in.
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error>;
}

impl<T: CodecZenohNetworkEnvelopeEnvelopeForm + ?Sized> CodecZenohNetworkEnvelopeEnvelopeForm for &T {
}

impl<T: CodecZenohNetworkEnvelopeForm + ?Sized> CodecZenohNetworkEnvelopeForm for &T {
    fn body(&self) -> CodecZenohNetworkEnvelopeVariantForm<'_, impl super::codec_zenoh_interest::CodecZenohInterestForm, impl super::codec_zenoh_response_final::CodecZenohResponseFinalForm, impl super::codec_zenoh_response::CodecZenohResponseForm, impl super::codec_zenoh_request::CodecZenohRequestForm, impl super::codec_zenoh_push::CodecZenohPushForm, impl super::codec_zenoh_declare::CodecZenohDeclareForm, impl super::codec_zenoh_oam::CodecZenohOamForm, impl super::codec_zenoh_oam::CodecZenohOamForm> {
        (**self).body()
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        (**self).write_form(w)
    }
}

// ── Source (ADR 0058) ────────────────────────────────────────────────
/// What a value of `CodecZenohNetworkEnvelope` says beside the arm of its variant: its presented
/// fields, each in the type its parts hold it in.
/// A consumer's type implements it, and its value reaches the encode through
/// the parts it fills ([`CodecZenohNetworkEnvelopeParts::of`]), the one way in. A length, a count or
/// the flag a gated field is announced by is not among them; the encode
/// computes those from what is.
pub trait CodecZenohNetworkEnvelopeEnvelopeSource {
}

/// What a value of `CodecZenohNetworkEnvelope` says: its presented fields ([`CodecZenohNetworkEnvelopeEnvelopeSource`]) and
/// the arm of its variant it holds, as its parts hold it.
pub trait CodecZenohNetworkEnvelopeSource: CodecZenohNetworkEnvelopeEnvelopeSource {
    /// The arm of the variant this value holds.
    fn body(&self) -> CodecZenohNetworkEnvelopePartsBody<'_>;
}

/// The arm of `CodecZenohNetworkEnvelope`'s variant that [`CodecZenohNetworkEnvelopeParts`] holds, its body in place.
// The arms hold bodies of different sizes in place, as the value's enum
// does, which a table reads by its layout.
#[allow(dead_code, clippy::large_enum_variant)]
#[repr(C, u8)]
#[derive(Debug, Clone)]
pub enum CodecZenohNetworkEnvelopePartsBody<'a> {
    CodecZenohInterest(super::codec_zenoh_interest::CodecZenohInterestParts<'a>) = 0,
    CodecZenohResponseFinal(super::codec_zenoh_response_final::CodecZenohResponseFinalParts<'a>) = 1,
    CodecZenohResponse(super::codec_zenoh_response::CodecZenohResponseParts<'a>) = 2,
    CodecZenohRequest(super::codec_zenoh_request::CodecZenohRequestParts<'a>) = 3,
    CodecZenohPush(super::codec_zenoh_push::CodecZenohPushParts) = 4,
    CodecZenohDeclare(super::codec_zenoh_declare::CodecZenohDeclareParts<'a>) = 5,
    CodecZenohOam(super::codec_zenoh_oam::CodecZenohOamParts<'a>) = 6,
    /// The tag the grammar could not name, and the body it holds.
    Default { tag: CodecZenohNetworkEnvelopeUnknownTag, body: super::codec_zenoh_oam::CodecZenohOamParts<'a> } = 7,
}

/// A value of `CodecZenohNetworkEnvelope` held in the types a caller already has, which the
/// encode alone reads (docs/adr/0180, D5): each list a slice of its
/// entries' parts within its bound, each body its own parts in place and
/// each byte string a run of slices. A consumer's value is read into it
/// by [`Self::of`], the one way it reaches the encode.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecZenohNetworkEnvelopeParts<'a> {
    /// The arm of the variant this value holds.
    pub body: CodecZenohNetworkEnvelopePartsBody<'a>,
}

/// The fields of [`CodecZenohNetworkEnvelopeParts`] beside the arm of the variant, in the same
/// types: what the entry of an arm is handed with that arm's body
/// (docs/adr/0171).
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecZenohNetworkEnvelopeEnvelopeParts {
}

impl<'a> ::sce_forge_runtime::__private::Form for CodecZenohNetworkEnvelopeParts<'a> {}

impl ::sce_forge_runtime::__private::Form for CodecZenohNetworkEnvelopeEnvelopeParts {}

impl<'a> CodecZenohNetworkEnvelopeEnvelopeForm for CodecZenohNetworkEnvelopeParts<'a> {
}

impl<'a> CodecZenohNetworkEnvelopeForm for CodecZenohNetworkEnvelopeParts<'a> {
    fn body(&self) -> CodecZenohNetworkEnvelopeVariantForm<'_, impl super::codec_zenoh_interest::CodecZenohInterestForm, impl super::codec_zenoh_response_final::CodecZenohResponseFinalForm, impl super::codec_zenoh_response::CodecZenohResponseForm, impl super::codec_zenoh_request::CodecZenohRequestForm, impl super::codec_zenoh_push::CodecZenohPushForm, impl super::codec_zenoh_declare::CodecZenohDeclareForm, impl super::codec_zenoh_oam::CodecZenohOamForm, impl super::codec_zenoh_oam::CodecZenohOamForm> {
        match &self.body {
            CodecZenohNetworkEnvelopePartsBody::CodecZenohInterest(_b) => CodecZenohNetworkEnvelopeVariantForm::CodecZenohInterest(_b),
            CodecZenohNetworkEnvelopePartsBody::CodecZenohResponseFinal(_b) => CodecZenohNetworkEnvelopeVariantForm::CodecZenohResponseFinal(_b),
            CodecZenohNetworkEnvelopePartsBody::CodecZenohResponse(_b) => CodecZenohNetworkEnvelopeVariantForm::CodecZenohResponse(_b),
            CodecZenohNetworkEnvelopePartsBody::CodecZenohRequest(_b) => CodecZenohNetworkEnvelopeVariantForm::CodecZenohRequest(_b),
            CodecZenohNetworkEnvelopePartsBody::CodecZenohPush(_b) => CodecZenohNetworkEnvelopeVariantForm::CodecZenohPush(_b),
            CodecZenohNetworkEnvelopePartsBody::CodecZenohDeclare(_b) => CodecZenohNetworkEnvelopeVariantForm::CodecZenohDeclare(_b),
            CodecZenohNetworkEnvelopePartsBody::CodecZenohOam(_b) => CodecZenohNetworkEnvelopeVariantForm::CodecZenohOam(_b),
            CodecZenohNetworkEnvelopePartsBody::Default { tag, body } => CodecZenohNetworkEnvelopeVariantForm::Default { tag: *tag, body },
        }
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecZenohNetworkEnvelopeWire::write_printed(self, w)
    }
}

impl CodecZenohNetworkEnvelopeEnvelopeForm for CodecZenohNetworkEnvelopeEnvelopeParts {
}

#[allow(dead_code)]
impl<'a> CodecZenohNetworkEnvelopeParts<'a> {
    /// The parts of what `src` says, each accessor of [`CodecZenohNetworkEnvelopeSource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecZenohNetworkEnvelopeSource + ?Sized>(src: &'a S) -> Self {
        Self {
            body: src.body(),
        }
    }

    /// Encode the parts into the caller-owned sink: the bytes the codec's
    /// `encode` writes for the value they hold, by the form the build gives
    /// the codec.
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecZenohNetworkEnvelopeWire::encode_form(self, w)
    }
}

#[allow(dead_code)]
impl CodecZenohNetworkEnvelopeEnvelopeParts {
    /// The parts of what `src` says, each accessor of [`CodecZenohNetworkEnvelopeEnvelopeSource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecZenohNetworkEnvelopeEnvelopeSource + ?Sized>(_src: &S) -> Self {
        Self {
        }
    }
}

impl<S: CodecZenohNetworkEnvelopeWrite> ::sce_forge_runtime::__private::Form for CodecZenohNetworkEnvelopeOwned<S> {}

impl<S: CodecZenohNetworkEnvelopeWrite> CodecZenohNetworkEnvelopeEnvelopeForm for CodecZenohNetworkEnvelopeOwned<S> {
}

impl<S: CodecZenohNetworkEnvelopeWrite> CodecZenohNetworkEnvelopeForm for CodecZenohNetworkEnvelopeOwned<S> {
    fn body(&self) -> CodecZenohNetworkEnvelopeVariantForm<'_, impl super::codec_zenoh_interest::CodecZenohInterestForm, impl super::codec_zenoh_response_final::CodecZenohResponseFinalForm, impl super::codec_zenoh_response::CodecZenohResponseForm, impl super::codec_zenoh_request::CodecZenohRequestForm, impl super::codec_zenoh_push::CodecZenohPushForm, impl super::codec_zenoh_declare::CodecZenohDeclareForm, impl super::codec_zenoh_oam::CodecZenohOamForm, impl super::codec_zenoh_oam::CodecZenohOamForm> {
        match &self.body {
            CodecZenohNetworkEnvelopeOwnedVariant::CodecZenohInterest(_b) => CodecZenohNetworkEnvelopeVariantForm::CodecZenohInterest(_b),
            CodecZenohNetworkEnvelopeOwnedVariant::CodecZenohResponseFinal(_b) => CodecZenohNetworkEnvelopeVariantForm::CodecZenohResponseFinal(_b),
            CodecZenohNetworkEnvelopeOwnedVariant::CodecZenohResponse(_b) => CodecZenohNetworkEnvelopeVariantForm::CodecZenohResponse(_b),
            CodecZenohNetworkEnvelopeOwnedVariant::CodecZenohRequest(_b) => CodecZenohNetworkEnvelopeVariantForm::CodecZenohRequest(_b),
            CodecZenohNetworkEnvelopeOwnedVariant::CodecZenohPush(_b) => CodecZenohNetworkEnvelopeVariantForm::CodecZenohPush(_b),
            CodecZenohNetworkEnvelopeOwnedVariant::CodecZenohDeclare(_b) => CodecZenohNetworkEnvelopeVariantForm::CodecZenohDeclare(_b),
            CodecZenohNetworkEnvelopeOwnedVariant::CodecZenohOam(_b) => CodecZenohNetworkEnvelopeVariantForm::CodecZenohOam(_b),
            CodecZenohNetworkEnvelopeOwnedVariant::Default { tag, body } => CodecZenohNetworkEnvelopeVariantForm::Default { tag: *tag, body },
        }
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecZenohNetworkEnvelopeWire::write_printed(self, w)
    }
}

impl<'a> ::sce_forge_runtime::__private::Form for CodecZenohNetworkEnvelopeView<'a> {}

impl<'a> CodecZenohNetworkEnvelopeEnvelopeForm for CodecZenohNetworkEnvelopeView<'a> {
}

impl<'a> CodecZenohNetworkEnvelopeForm for CodecZenohNetworkEnvelopeView<'a> {
    fn body(&self) -> CodecZenohNetworkEnvelopeVariantForm<'_, impl super::codec_zenoh_interest::CodecZenohInterestForm, impl super::codec_zenoh_response_final::CodecZenohResponseFinalForm, impl super::codec_zenoh_response::CodecZenohResponseForm, impl super::codec_zenoh_request::CodecZenohRequestForm, impl super::codec_zenoh_push::CodecZenohPushForm, impl super::codec_zenoh_declare::CodecZenohDeclareForm, impl super::codec_zenoh_oam::CodecZenohOamForm, impl super::codec_zenoh_oam::CodecZenohOamForm> {
        match &self.body {
            CodecZenohNetworkEnvelopeViewVariant::CodecZenohInterest(_b) => CodecZenohNetworkEnvelopeVariantForm::CodecZenohInterest(_b),
            CodecZenohNetworkEnvelopeViewVariant::CodecZenohResponseFinal(_b) => CodecZenohNetworkEnvelopeVariantForm::CodecZenohResponseFinal(_b),
            CodecZenohNetworkEnvelopeViewVariant::CodecZenohResponse(_b) => CodecZenohNetworkEnvelopeVariantForm::CodecZenohResponse(_b),
            CodecZenohNetworkEnvelopeViewVariant::CodecZenohRequest(_b) => CodecZenohNetworkEnvelopeVariantForm::CodecZenohRequest(_b),
            CodecZenohNetworkEnvelopeViewVariant::CodecZenohPush(_b) => CodecZenohNetworkEnvelopeVariantForm::CodecZenohPush(_b),
            CodecZenohNetworkEnvelopeViewVariant::CodecZenohDeclare(_b) => CodecZenohNetworkEnvelopeVariantForm::CodecZenohDeclare(_b),
            CodecZenohNetworkEnvelopeViewVariant::CodecZenohOam(_b) => CodecZenohNetworkEnvelopeVariantForm::CodecZenohOam(_b),
            CodecZenohNetworkEnvelopeViewVariant::Default { tag, body } => CodecZenohNetworkEnvelopeVariantForm::Default { tag: *tag, body },
        }
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecZenohNetworkEnvelopeWire::write_printed(self, w)
    }
}

/// The codec `CodecZenohNetworkEnvelope` itself: what writes a form of its value (its value,
/// its view or its parts, [`CodecZenohNetworkEnvelopeParts`]), holding no value and naming no
/// storage profile. A parent and every form write through it, so a
/// profile that cannot hold some field is never asked for here
/// (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecZenohNetworkEnvelopeWire;

#[allow(dead_code)]
impl CodecZenohNetworkEnvelopeWire {
    /// Encode the value `src` holds into the caller-owned sink: the bytes
    /// `CodecZenohNetworkEnvelope::encode` writes for it. A length, a count or a gate flag is
    /// computed from what
    /// `src` holds. Every value `src` can hold has a frame, so the
    /// only error is the sink's (docs/adr/0065).
    pub fn encode_form<S: CodecZenohNetworkEnvelopeForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed(src, w)
    }

    /// The tag of the arm `src` holds ([`CodecZenohNetworkEnvelopeVariantForm::tag`]).
    pub fn tag_of<S: CodecZenohNetworkEnvelopeForm + ?Sized>(src: &S) -> u8 {
        src.body().tag()
    }

    /// [`Self::encode_form`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_printed<S: CodecZenohNetworkEnvelopeForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        match src.body() {
            CodecZenohNetworkEnvelopeVariantForm::CodecZenohInterest(_b) => super::codec_zenoh_interest::CodecZenohInterestForm::write_form(_b, w)?,
            CodecZenohNetworkEnvelopeVariantForm::CodecZenohResponseFinal(_b) => super::codec_zenoh_response_final::CodecZenohResponseFinalForm::write_form(_b, w)?,
            CodecZenohNetworkEnvelopeVariantForm::CodecZenohResponse(_b) => super::codec_zenoh_response::CodecZenohResponseForm::write_form(_b, w)?,
            CodecZenohNetworkEnvelopeVariantForm::CodecZenohRequest(_b) => super::codec_zenoh_request::CodecZenohRequestForm::write_form(_b, w)?,
            CodecZenohNetworkEnvelopeVariantForm::CodecZenohPush(_b) => super::codec_zenoh_push::CodecZenohPushForm::write_form(_b, w)?,
            CodecZenohNetworkEnvelopeVariantForm::CodecZenohDeclare(_b) => super::codec_zenoh_declare::CodecZenohDeclareForm::write_form(_b, w)?,
            CodecZenohNetworkEnvelopeVariantForm::CodecZenohOam(_b) => super::codec_zenoh_oam::CodecZenohOamForm::write_form(_b, w)?,
            CodecZenohNetworkEnvelopeVariantForm::Default { body: _b, .. } => super::codec_zenoh_oam::CodecZenohOamForm::write_form(_b, w)?,
        }
        Ok(())
    }

    /// The bytes [`Self::encode_form`] writes for `src`, found without
    /// writing them: the sum of the widths of its fields, each codec it
    /// holds by its own `size_of` (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    pub fn size_of<S: CodecZenohNetworkEnvelopeForm + ?Sized>(src: &S) -> usize {
        let mut _n: usize = 0;
        _n += match src.body() {
            CodecZenohNetworkEnvelopeVariantForm::CodecZenohInterest(_b) => super::codec_zenoh_interest::CodecZenohInterestWire::size_of(_b),
            CodecZenohNetworkEnvelopeVariantForm::CodecZenohResponseFinal(_b) => super::codec_zenoh_response_final::CodecZenohResponseFinalWire::size_of(_b),
            CodecZenohNetworkEnvelopeVariantForm::CodecZenohResponse(_b) => super::codec_zenoh_response::CodecZenohResponseWire::size_of(_b),
            CodecZenohNetworkEnvelopeVariantForm::CodecZenohRequest(_b) => super::codec_zenoh_request::CodecZenohRequestWire::size_of(_b),
            CodecZenohNetworkEnvelopeVariantForm::CodecZenohPush(_b) => super::codec_zenoh_push::CodecZenohPushWire::size_of(_b),
            CodecZenohNetworkEnvelopeVariantForm::CodecZenohDeclare(_b) => super::codec_zenoh_declare::CodecZenohDeclareWire::size_of(_b),
            CodecZenohNetworkEnvelopeVariantForm::CodecZenohOam(_b) => super::codec_zenoh_oam::CodecZenohOamWire::size_of(_b),
            CodecZenohNetworkEnvelopeVariantForm::Default { body: _b, .. } => super::codec_zenoh_oam::CodecZenohOamWire::size_of(_b),
        };
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecZenohNetworkEnvelopePartsBody::CodecZenohInterest`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_interest<K: SceSink>(src: &CodecZenohNetworkEnvelopeEnvelopeParts, body: &super::codec_zenoh_interest::CodecZenohInterestParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_interest(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_interest`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_interest<K: SceSink>(src: &CodecZenohNetworkEnvelopeEnvelopeParts, body: &super::codec_zenoh_interest::CodecZenohInterestParts<'_>, w: &mut K) -> Result<(), K::Error> {
        let _ = src;
        super::codec_zenoh_interest::CodecZenohInterestForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_interest`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_interest(src: &CodecZenohNetworkEnvelopeEnvelopeParts, body: &super::codec_zenoh_interest::CodecZenohInterestParts<'_>) -> usize {
        let _ = src;
        let mut _n: usize = 0;
        _n += super::codec_zenoh_interest::CodecZenohInterestWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecZenohNetworkEnvelopePartsBody::CodecZenohResponseFinal`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_response_final<K: SceSink>(src: &CodecZenohNetworkEnvelopeEnvelopeParts, body: &super::codec_zenoh_response_final::CodecZenohResponseFinalParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_response_final(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_response_final`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_response_final<K: SceSink>(src: &CodecZenohNetworkEnvelopeEnvelopeParts, body: &super::codec_zenoh_response_final::CodecZenohResponseFinalParts<'_>, w: &mut K) -> Result<(), K::Error> {
        let _ = src;
        super::codec_zenoh_response_final::CodecZenohResponseFinalForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_response_final`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_response_final(src: &CodecZenohNetworkEnvelopeEnvelopeParts, body: &super::codec_zenoh_response_final::CodecZenohResponseFinalParts<'_>) -> usize {
        let _ = src;
        let mut _n: usize = 0;
        _n += super::codec_zenoh_response_final::CodecZenohResponseFinalWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecZenohNetworkEnvelopePartsBody::CodecZenohResponse`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_response<K: SceSink>(src: &CodecZenohNetworkEnvelopeEnvelopeParts, body: &super::codec_zenoh_response::CodecZenohResponseParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_response(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_response`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_response<K: SceSink>(src: &CodecZenohNetworkEnvelopeEnvelopeParts, body: &super::codec_zenoh_response::CodecZenohResponseParts<'_>, w: &mut K) -> Result<(), K::Error> {
        let _ = src;
        super::codec_zenoh_response::CodecZenohResponseForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_response`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_response(src: &CodecZenohNetworkEnvelopeEnvelopeParts, body: &super::codec_zenoh_response::CodecZenohResponseParts<'_>) -> usize {
        let _ = src;
        let mut _n: usize = 0;
        _n += super::codec_zenoh_response::CodecZenohResponseWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecZenohNetworkEnvelopePartsBody::CodecZenohRequest`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_request<K: SceSink>(src: &CodecZenohNetworkEnvelopeEnvelopeParts, body: &super::codec_zenoh_request::CodecZenohRequestParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_request(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_request`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_request<K: SceSink>(src: &CodecZenohNetworkEnvelopeEnvelopeParts, body: &super::codec_zenoh_request::CodecZenohRequestParts<'_>, w: &mut K) -> Result<(), K::Error> {
        let _ = src;
        super::codec_zenoh_request::CodecZenohRequestForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_request`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_request(src: &CodecZenohNetworkEnvelopeEnvelopeParts, body: &super::codec_zenoh_request::CodecZenohRequestParts<'_>) -> usize {
        let _ = src;
        let mut _n: usize = 0;
        _n += super::codec_zenoh_request::CodecZenohRequestWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecZenohNetworkEnvelopePartsBody::CodecZenohPush`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_push<K: SceSink>(src: &CodecZenohNetworkEnvelopeEnvelopeParts, body: &super::codec_zenoh_push::CodecZenohPushParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_push(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_push`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_push<K: SceSink>(src: &CodecZenohNetworkEnvelopeEnvelopeParts, body: &super::codec_zenoh_push::CodecZenohPushParts, w: &mut K) -> Result<(), K::Error> {
        let _ = src;
        super::codec_zenoh_push::CodecZenohPushForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_push`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_push(src: &CodecZenohNetworkEnvelopeEnvelopeParts, body: &super::codec_zenoh_push::CodecZenohPushParts) -> usize {
        let _ = src;
        let mut _n: usize = 0;
        _n += super::codec_zenoh_push::CodecZenohPushWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecZenohNetworkEnvelopePartsBody::CodecZenohDeclare`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_declare<K: SceSink>(src: &CodecZenohNetworkEnvelopeEnvelopeParts, body: &super::codec_zenoh_declare::CodecZenohDeclareParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_declare(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_declare`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_declare<K: SceSink>(src: &CodecZenohNetworkEnvelopeEnvelopeParts, body: &super::codec_zenoh_declare::CodecZenohDeclareParts<'_>, w: &mut K) -> Result<(), K::Error> {
        let _ = src;
        super::codec_zenoh_declare::CodecZenohDeclareForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_declare`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_declare(src: &CodecZenohNetworkEnvelopeEnvelopeParts, body: &super::codec_zenoh_declare::CodecZenohDeclareParts<'_>) -> usize {
        let _ = src;
        let mut _n: usize = 0;
        _n += super::codec_zenoh_declare::CodecZenohDeclareWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecZenohNetworkEnvelopePartsBody::CodecZenohOam`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_oam<K: SceSink>(src: &CodecZenohNetworkEnvelopeEnvelopeParts, body: &super::codec_zenoh_oam::CodecZenohOamParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_oam(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_oam`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_oam<K: SceSink>(src: &CodecZenohNetworkEnvelopeEnvelopeParts, body: &super::codec_zenoh_oam::CodecZenohOamParts<'_>, w: &mut K) -> Result<(), K::Error> {
        let _ = src;
        super::codec_zenoh_oam::CodecZenohOamForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_oam`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_oam(src: &CodecZenohNetworkEnvelopeEnvelopeParts, body: &super::codec_zenoh_oam::CodecZenohOamParts<'_>) -> usize {
        let _ = src;
        let mut _n: usize = 0;
        _n += super::codec_zenoh_oam::CodecZenohOamWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the default arm, whose tag is `tag`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_default<K: SceSink>(src: &CodecZenohNetworkEnvelopeEnvelopeParts, tag: CodecZenohNetworkEnvelopeUnknownTag, body: &super::codec_zenoh_oam::CodecZenohOamParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_default(src, tag, body, w)
    }

    /// [`Self::encode_default`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_default<K: SceSink>(src: &CodecZenohNetworkEnvelopeEnvelopeParts, tag: CodecZenohNetworkEnvelopeUnknownTag, body: &super::codec_zenoh_oam::CodecZenohOamParts<'_>, w: &mut K) -> Result<(), K::Error> {
        let _ = src;
        let _ = tag;
        super::codec_zenoh_oam::CodecZenohOamForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_default`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_default(src: &CodecZenohNetworkEnvelopeEnvelopeParts, tag: CodecZenohNetworkEnvelopeUnknownTag, body: &super::codec_zenoh_oam::CodecZenohOamParts<'_>) -> usize {
        let _ = src;
        let _ = tag;
        let mut _n: usize = 0;
        _n += super::codec_zenoh_oam::CodecZenohOamWire::size_of(body);
        _n
    }
}

impl<S: CodecZenohNetworkEnvelopeForm + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S> for CodecZenohNetworkEnvelopeWire {
    type Error<E> = E;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> where CodecError: From<K::Error> {
        <S as CodecZenohNetworkEnvelopeForm>::write_form(src, w)
    }

    #[inline]
    fn size(src: &S) -> Result<usize, Self::Error<::core::convert::Infallible>> {
        Ok(Self::size_of(src))
    }
}

#[allow(dead_code)]
impl CodecZenohNetworkEnvelopeWire {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: CodecZenohNetworkEnvelopeForm + ?Sized>(src: &S) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: CodecZenohNetworkEnvelopeForm + ?Sized>(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        <S as CodecZenohNetworkEnvelopeForm>::write_form(src, &mut sink)?;
        Ok(sink.position())
    }
}


// ── View (ADR 0049) ──────────────────────────────────────────────────
/// What a read of `CodecZenohNetworkEnvelopeView` asks of the hook it shows each chain entry to
/// (docs/adr/0171): a `ChainHook` of the entry of every chain the read reaches, this
/// codec's and those of every codec it reads. Every type that is all of them is one,
/// `()` among them. The view's table shows each entry it reads to the `ChainHook` of
/// the entry's type, which the trait answers (docs/adr/0180, D4).
#[allow(dead_code)]
pub trait CodecZenohNetworkEnvelopeHook<'f>: super::codec_zenoh_interest::CodecZenohInterestHook<'f> + super::codec_zenoh_response_final::CodecZenohResponseFinalHook<'f> + super::codec_zenoh_response::CodecZenohResponseHook<'f> + super::codec_zenoh_request::CodecZenohRequestHook<'f> + super::codec_zenoh_push::CodecZenohPushHook<'f> + super::codec_zenoh_declare::CodecZenohDeclareHook<'f> + super::codec_zenoh_oam::CodecZenohOamHook<'f> {
    /// Whether the `ChainHook` of the type of `entry`, an entry the view's table
    /// reads, judges the entries of a chain by what it admits; `None` for an entry
    /// of a type no chain the read reaches holds.
    #[doc(hidden)]
    fn table_admits(&self, entry: &'static ::sce_forge_runtime::table::TableKey) -> Option<bool> {
        if let Some(admits) = <Self as super::codec_zenoh_interest::CodecZenohInterestHook<'f>>::table_admits(self, entry) {
            return Some(admits);
        }
        if let Some(admits) = <Self as super::codec_zenoh_response_final::CodecZenohResponseFinalHook<'f>>::table_admits(self, entry) {
            return Some(admits);
        }
        if let Some(admits) = <Self as super::codec_zenoh_response::CodecZenohResponseHook<'f>>::table_admits(self, entry) {
            return Some(admits);
        }
        if let Some(admits) = <Self as super::codec_zenoh_request::CodecZenohRequestHook<'f>>::table_admits(self, entry) {
            return Some(admits);
        }
        if let Some(admits) = <Self as super::codec_zenoh_push::CodecZenohPushHook<'f>>::table_admits(self, entry) {
            return Some(admits);
        }
        if let Some(admits) = <Self as super::codec_zenoh_declare::CodecZenohDeclareHook<'f>>::table_admits(self, entry) {
            return Some(admits);
        }
        if let Some(admits) = <Self as super::codec_zenoh_oam::CodecZenohOamHook<'f>>::table_admits(self, entry) {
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
        if let Some(shown) = <Self as super::codec_zenoh_interest::CodecZenohInterestHook<'f>>::show_table_entry(self, site, bytes, entry) {
            return Some(shown);
        }
        if let Some(shown) = <Self as super::codec_zenoh_response_final::CodecZenohResponseFinalHook<'f>>::show_table_entry(self, site, bytes, entry) {
            return Some(shown);
        }
        if let Some(shown) = <Self as super::codec_zenoh_response::CodecZenohResponseHook<'f>>::show_table_entry(self, site, bytes, entry) {
            return Some(shown);
        }
        if let Some(shown) = <Self as super::codec_zenoh_request::CodecZenohRequestHook<'f>>::show_table_entry(self, site, bytes, entry) {
            return Some(shown);
        }
        if let Some(shown) = <Self as super::codec_zenoh_push::CodecZenohPushHook<'f>>::show_table_entry(self, site, bytes, entry) {
            return Some(shown);
        }
        if let Some(shown) = <Self as super::codec_zenoh_declare::CodecZenohDeclareHook<'f>>::show_table_entry(self, site, bytes, entry) {
            return Some(shown);
        }
        if let Some(shown) = <Self as super::codec_zenoh_oam::CodecZenohOamHook<'f>>::show_table_entry(self, site, bytes, entry) {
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
        if let Some(set) = <Self as super::codec_zenoh_interest::CodecZenohInterestHook<'f>>::table_admission(self, entry, site) {
            return Some(set);
        }
        if let Some(set) = <Self as super::codec_zenoh_response_final::CodecZenohResponseFinalHook<'f>>::table_admission(self, entry, site) {
            return Some(set);
        }
        if let Some(set) = <Self as super::codec_zenoh_response::CodecZenohResponseHook<'f>>::table_admission(self, entry, site) {
            return Some(set);
        }
        if let Some(set) = <Self as super::codec_zenoh_request::CodecZenohRequestHook<'f>>::table_admission(self, entry, site) {
            return Some(set);
        }
        if let Some(set) = <Self as super::codec_zenoh_push::CodecZenohPushHook<'f>>::table_admission(self, entry, site) {
            return Some(set);
        }
        if let Some(set) = <Self as super::codec_zenoh_declare::CodecZenohDeclareHook<'f>>::table_admission(self, entry, site) {
            return Some(set);
        }
        if let Some(set) = <Self as super::codec_zenoh_oam::CodecZenohOamHook<'f>>::table_admission(self, entry, site) {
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
        <Self as super::codec_zenoh_interest::CodecZenohInterestHook<'f>>::table_refused(self, entry, site, refused)
            || <Self as super::codec_zenoh_response_final::CodecZenohResponseFinalHook<'f>>::table_refused(self, entry, site, refused)
            || <Self as super::codec_zenoh_response::CodecZenohResponseHook<'f>>::table_refused(self, entry, site, refused)
            || <Self as super::codec_zenoh_request::CodecZenohRequestHook<'f>>::table_refused(self, entry, site, refused)
            || <Self as super::codec_zenoh_push::CodecZenohPushHook<'f>>::table_refused(self, entry, site, refused)
            || <Self as super::codec_zenoh_declare::CodecZenohDeclareHook<'f>>::table_refused(self, entry, site, refused)
            || <Self as super::codec_zenoh_oam::CodecZenohOamHook<'f>>::table_refused(self, entry, site, refused)
    }
}

impl<'f, H: ?Sized> CodecZenohNetworkEnvelopeHook<'f> for H where H: super::codec_zenoh_interest::CodecZenohInterestHook<'f> + super::codec_zenoh_response_final::CodecZenohResponseFinalHook<'f> + super::codec_zenoh_response::CodecZenohResponseHook<'f> + super::codec_zenoh_request::CodecZenohRequestHook<'f> + super::codec_zenoh_push::CodecZenohPushHook<'f> + super::codec_zenoh_declare::CodecZenohDeclareHook<'f> + super::codec_zenoh_oam::CodecZenohOamHook<'f> {}

/// A `CodecZenohNetworkEnvelopeHook` as the hook the table of `CodecZenohNetworkEnvelopeView` shows each chain entry to
/// (docs/adr/0180, D4): each entry is shown to the `ChainHook` of its type, as the
/// printed read shows it, and judged by what its chain admits where that hook reads
/// as a participant.
#[allow(dead_code)]
pub struct CodecZenohNetworkEnvelopeTableHook<'h, H: ?Sized>(pub &'h mut H);

impl<'f, H: ?Sized + CodecZenohNetworkEnvelopeHook<'f>> ::sce_forge_runtime::table::TableHook<'f> for CodecZenohNetworkEnvelopeTableHook<'_, H> {
    fn admits(&self, entry: &'static ::sce_forge_runtime::table::TableKey) -> bool {
        <H as CodecZenohNetworkEnvelopeHook<'f>>::table_admits(self.0, entry).unwrap_or(true)
    }

    fn entry(
        &mut self,
        site: ::sce_forge_runtime::codec::ChainSite,
        bytes: &'f [u8],
        entry: ::sce_forge_runtime::table::ShownEntry<'_, 'f>,
    ) -> Result<(), ::sce_forge_runtime::codec::EntryRefused> {
        <H as CodecZenohNetworkEnvelopeHook<'f>>::show_table_entry(self.0, site, bytes, entry).unwrap_or(Ok(()))
    }

    fn admission(
        &self,
        entry: &'static ::sce_forge_runtime::table::TableKey,
        site: ::sce_forge_runtime::codec::ChainSite,
    ) -> &'static ::sce_forge_runtime::codec::AdmissionSet {
        <H as CodecZenohNetworkEnvelopeHook<'f>>::table_admission(self.0, entry, site)
            .unwrap_or(&::sce_forge_runtime::codec::AdmissionSet::DOCUMENT)
    }

    fn refused(
        &mut self,
        entry: &'static ::sce_forge_runtime::table::TableKey,
        site: ::sce_forge_runtime::codec::ChainSite,
        refused: ::sce_forge_runtime::codec::RefusedEntry,
    ) {
        <H as CodecZenohNetworkEnvelopeHook<'f>>::table_refused(self.0, entry, site, refused);
    }
}

/// How a list of `CodecZenohNetworkEnvelope` reads its entries when it carries nothing from one
/// entry to the next: one walk for every such list of every codec.
#[allow(dead_code)]
pub struct CodecZenohNetworkEnvelopeWalk;

impl ::sce_forge_runtime::codec::ListWalk<0> for CodecZenohNetworkEnvelopeWalk {
    type Entry<'b> = CodecZenohNetworkEnvelopeView<'b>;

    #[inline(always)]
    fn read<'b>(_r: &mut SceReader<'b>, _a: &[u8; 0]) -> Self::Entry<'b> {
        CodecZenohNetworkEnvelopeView::read_with(_r, &mut ())
    }

    fn advance(_e: &Self::Entry<'_>, _s: &mut [u8; 0]) {  }
}

impl<'f, H: CodecZenohNetworkEnvelopeHook<'f>> ::sce_forge_runtime::codec::ListWalkWith<'f, H, 0> for CodecZenohNetworkEnvelopeWalk {
    #[inline(always)]
    fn read_with(_r: &mut SceReader<'f>, _a: &[u8; 0], _h: &mut H) -> Self::Entry<'f> {
        CodecZenohNetworkEnvelopeView::read_with(_r, _h)
    }
}

/// The number each carrier of `CodecZenohNetworkEnvelope` holds, by its place among its
/// fields: what the scan of a chain of it reads its rule's ranges off
/// (docs/adr/0173).
impl<'a> ::sce_forge_runtime::codec::EntryCarriers for CodecZenohNetworkEnvelopeView<'a> {
    #[inline]
    fn carrier(&self, _field: u8) -> u64 {
        0
    }
}
// `CodecZenohNetworkEnvelopeView` is what a decode of `CodecZenohNetworkEnvelope` learned, not a
// copy of what the wire repeated: a scalar, a string or a bytes field is held
// as `CodecZenohNetworkEnvelope` holds it, an embedded body or a variant arm as its
// own view, and a bounded list as the frame it was read from, how many entries
// it holds and what a walk needs to read them again (`ListView`). Its size
// depends on the number of fields and not on any `sce:max-count`, so moving
// one copies a few words however long its lists may be. `decode` refuses the
// frames `CodecZenohNetworkEnvelope::decode` refuses, with the same error: the entries
// are decoded once to check them, and a walk afterwards cannot fail.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq)]
pub enum CodecZenohNetworkEnvelopeViewVariant<'a> {
    CodecZenohInterest(CodecZenohInterestView<'a>),
    CodecZenohResponseFinal(CodecZenohResponseFinalView<'a>),
    CodecZenohResponse(CodecZenohResponseView<'a>),
    CodecZenohRequest(CodecZenohRequestView<'a>),
    CodecZenohPush(CodecZenohPushView),
    CodecZenohDeclare(CodecZenohDeclareView<'a>),
    CodecZenohOam(CodecZenohOamView<'a>),
    Default {
        tag: CodecZenohNetworkEnvelopeUnknownTag,
        body: CodecZenohOamView<'a>,
    },
}

impl<'a> Default for CodecZenohNetworkEnvelopeViewVariant<'a> {
    fn default() -> Self {
        Self::CodecZenohOam(CodecZenohOamView::default())
    }
}

#[allow(dead_code)]
#[repr(C)]
#[derive(Default, Debug, Clone, PartialEq)]
pub struct CodecZenohNetworkEnvelopeView<'a> {
    pub body: CodecZenohNetworkEnvelopeViewVariant<'a>,
}

#[allow(dead_code)]
impl<'a> CodecZenohNetworkEnvelopeView<'a> {
    /// A view with every field at its own type's [`Default`]: the destination
    /// [`Self::decode_into`] fills.
    pub fn new() -> Self {
        Self::default()
    }

    /// Decode the next frame from `cursor`: the bytes, the bounds and the
    /// errors of [`CodecZenohNetworkEnvelopeIn::decode`], held as a view. On success the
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
    pub fn read_with<H: CodecZenohNetworkEnvelopeHook<'a>>(cursor: &mut SceReader<'a>, _hook: &mut H) -> Self {
        // RFC §synth-5-B peek-byte / streaming-prefix:
        // streaming prefix decode (variable-length fields supported via
        // per-field present_if/tlv-chain/embed/repeat helpers). Peek-byte
        // mode additionally peeks the cursor's next byte for the variant
        // tag without advancing — the arm body decoder reads the peeked
        // byte as its own header byte (Zenoh response/request body MID
        // dispatch shape per network.c:347-364 + 220-235).
        let _peek = cursor.peek_u8();
        // Dispatch on the tag field; each arm reads its body's view as a value
        // from the reader and is made of it once, so no arm is installed
        // holding a default body before its body is read (docs/adr/0128). The
        // default arm (when declared) carries the runtime tag value so encode
        // can round-trip it back onto the wire.
        let body = match _peek & 0x1F {
            25u8 => CodecZenohNetworkEnvelopeViewVariant::CodecZenohInterest(CodecZenohInterestView::read_with(cursor, _hook)),
            26u8 => CodecZenohNetworkEnvelopeViewVariant::CodecZenohResponseFinal(CodecZenohResponseFinalView::read_with(cursor, _hook)),
            27u8 => CodecZenohNetworkEnvelopeViewVariant::CodecZenohResponse(CodecZenohResponseView::read_with(cursor, _hook)),
            28u8 => CodecZenohNetworkEnvelopeViewVariant::CodecZenohRequest(CodecZenohRequestView::read_with(cursor, _hook)),
            29u8 => CodecZenohNetworkEnvelopeViewVariant::CodecZenohPush(CodecZenohPushView::read_with(cursor, _hook)),
            30u8 => CodecZenohNetworkEnvelopeViewVariant::CodecZenohDeclare(CodecZenohDeclareView::read_with(cursor, _hook)),
            31u8 => CodecZenohNetworkEnvelopeViewVariant::CodecZenohOam(CodecZenohOamView::read_with(cursor, _hook)),
            other => CodecZenohNetworkEnvelopeViewVariant::Default {
                tag: CodecZenohNetworkEnvelopeUnknownTag(other),
                body: CodecZenohOamView::read_with(cursor, _hook),
            },
        };
        Self {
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
    pub fn read_into_with<H: CodecZenohNetworkEnvelopeHook<'a>>(cursor: &mut SceReader<'a>, _out: &mut Self, _hook: &mut H) {
        // RFC §synth-5-B peek-byte / streaming-prefix:
        // streaming prefix decode (variable-length fields supported via
        // per-field present_if/tlv-chain/embed/repeat helpers). Peek-byte
        // mode additionally peeks the cursor's next byte for the variant
        // tag without advancing — the arm body decoder reads the peeked
        // byte as its own header byte (Zenoh response/request body MID
        // dispatch shape per network.c:347-364 + 220-235).
        let _peek = cursor.peek_u8();
        // Dispatch on the tag field; each arm reads its body's view where
        // `_out.body` holds it (docs/adr/0227): in place where it holds that
        // arm, as a destination read into frame after frame does, and as a
        // value moved in once where it holds another, so no arm is installed
        // holding a default body (docs/adr/0128). The default arm (when
        // declared) carries the runtime tag value so encode can round-trip it
        // back onto the wire.
        match _peek & 0x1F {
            25u8 => {
                if let CodecZenohNetworkEnvelopeViewVariant::CodecZenohInterest(_b) = &mut _out.body {
                    CodecZenohInterestView::read_into_with(cursor, _b, _hook);
                } else {
                    _out.body = CodecZenohNetworkEnvelopeViewVariant::CodecZenohInterest(CodecZenohInterestView::read_with(cursor, _hook));
                }
            }
            26u8 => {
                if let CodecZenohNetworkEnvelopeViewVariant::CodecZenohResponseFinal(_b) = &mut _out.body {
                    CodecZenohResponseFinalView::read_into_with(cursor, _b, _hook);
                } else {
                    _out.body = CodecZenohNetworkEnvelopeViewVariant::CodecZenohResponseFinal(CodecZenohResponseFinalView::read_with(cursor, _hook));
                }
            }
            27u8 => {
                if let CodecZenohNetworkEnvelopeViewVariant::CodecZenohResponse(_b) = &mut _out.body {
                    CodecZenohResponseView::read_into_with(cursor, _b, _hook);
                } else {
                    _out.body = CodecZenohNetworkEnvelopeViewVariant::CodecZenohResponse(CodecZenohResponseView::read_with(cursor, _hook));
                }
            }
            28u8 => {
                if let CodecZenohNetworkEnvelopeViewVariant::CodecZenohRequest(_b) = &mut _out.body {
                    CodecZenohRequestView::read_into_with(cursor, _b, _hook);
                } else {
                    _out.body = CodecZenohNetworkEnvelopeViewVariant::CodecZenohRequest(CodecZenohRequestView::read_with(cursor, _hook));
                }
            }
            29u8 => {
                if let CodecZenohNetworkEnvelopeViewVariant::CodecZenohPush(_b) = &mut _out.body {
                    CodecZenohPushView::read_into_with(cursor, _b, _hook);
                } else {
                    _out.body = CodecZenohNetworkEnvelopeViewVariant::CodecZenohPush(CodecZenohPushView::read_with(cursor, _hook));
                }
            }
            30u8 => {
                if let CodecZenohNetworkEnvelopeViewVariant::CodecZenohDeclare(_b) = &mut _out.body {
                    CodecZenohDeclareView::read_into_with(cursor, _b, _hook);
                } else {
                    _out.body = CodecZenohNetworkEnvelopeViewVariant::CodecZenohDeclare(CodecZenohDeclareView::read_with(cursor, _hook));
                }
            }
            31u8 => {
                if let CodecZenohNetworkEnvelopeViewVariant::CodecZenohOam(_b) = &mut _out.body {
                    CodecZenohOamView::read_into_with(cursor, _b, _hook);
                } else {
                    _out.body = CodecZenohNetworkEnvelopeViewVariant::CodecZenohOam(CodecZenohOamView::read_with(cursor, _hook));
                }
            }
            other => {
                if let CodecZenohNetworkEnvelopeViewVariant::Default { tag: _t, body: _b } = &mut _out.body {
                    *_t = CodecZenohNetworkEnvelopeUnknownTag(other);
                    CodecZenohOamView::read_into_with(cursor, _b, _hook);
                } else {
                    _out.body = CodecZenohNetworkEnvelopeViewVariant::Default {
                        tag: CodecZenohNetworkEnvelopeUnknownTag(other),
                        body: CodecZenohOamView::read_with(cursor, _hook),
                    };
                }
            }
        }

    }

    /// [`Self::decode_into`] with each chain entry shown to `hook`
    /// ([`Self::read_into_with`]), read where `_out` stands
    /// (docs/adr/0227); the frame's verdict is the first refusal, the hook's
    /// among them.
    pub fn decode_with<H: CodecZenohNetworkEnvelopeHook<'a>>(cursor: &mut SceCursor<'a>, _out: &mut Self, hook: &mut H) -> Result<(), CodecError> {
        cursor.read_frame(|cursor| Self::read_into_with(cursor, _out, hook))
    }

    /// Fill `_out`, the builder form [`CodecZenohNetworkEnvelopeIn`] a sender fills and
    /// encodes, with what this view says: every field, each embedded body, the
    /// variant arm, and each list entry as the walk yields it, built in the
    /// destination where it will live. Fails only where the destination cannot
    /// hold it, which a destination of the same declared bounds does.
    // The name every view's method has (ADR 0049), which borrows because a
    // view is read, not consumed. Clippy leaves an exported method's name
    // alone; a crate that includes this module privately is asked to rename
    // it, and the one name is what lets a codec reach every view it holds.
    #[allow(clippy::wrong_self_convention)]
    pub fn into_builder<D>(&self, _out: &mut CodecZenohNetworkEnvelopeIn<::sce_forge_runtime::codec::Lent<'a, D>>) -> Result<(), CodecError> where D: CodecZenohNetworkEnvelopeLentStorage {
        match &self.body {
            CodecZenohNetworkEnvelopeViewVariant::CodecZenohInterest(_b) => {
                _out.body = CodecZenohNetworkEnvelopeVariantIn::CodecZenohInterest(Default::default());
                if let CodecZenohNetworkEnvelopeVariantIn::CodecZenohInterest(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecZenohNetworkEnvelopeViewVariant::CodecZenohResponseFinal(_b) => {
                _out.body = CodecZenohNetworkEnvelopeVariantIn::CodecZenohResponseFinal(Default::default());
                if let CodecZenohNetworkEnvelopeVariantIn::CodecZenohResponseFinal(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecZenohNetworkEnvelopeViewVariant::CodecZenohResponse(_b) => {
                _out.body = CodecZenohNetworkEnvelopeVariantIn::CodecZenohResponse(Default::default());
                if let CodecZenohNetworkEnvelopeVariantIn::CodecZenohResponse(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecZenohNetworkEnvelopeViewVariant::CodecZenohRequest(_b) => {
                _out.body = CodecZenohNetworkEnvelopeVariantIn::CodecZenohRequest(Default::default());
                if let CodecZenohNetworkEnvelopeVariantIn::CodecZenohRequest(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecZenohNetworkEnvelopeViewVariant::CodecZenohPush(_b) => {
                _out.body = CodecZenohNetworkEnvelopeVariantIn::CodecZenohPush(Default::default());
                if let CodecZenohNetworkEnvelopeVariantIn::CodecZenohPush(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecZenohNetworkEnvelopeViewVariant::CodecZenohDeclare(_b) => {
                _out.body = CodecZenohNetworkEnvelopeVariantIn::CodecZenohDeclare(Default::default());
                if let CodecZenohNetworkEnvelopeVariantIn::CodecZenohDeclare(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecZenohNetworkEnvelopeViewVariant::CodecZenohOam(_b) => {
                _out.body = CodecZenohNetworkEnvelopeVariantIn::CodecZenohOam(Default::default());
                if let CodecZenohNetworkEnvelopeVariantIn::CodecZenohOam(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecZenohNetworkEnvelopeViewVariant::Default { tag, body } => {
                _out.body = CodecZenohNetworkEnvelopeVariantIn::Default {
                    tag: *tag,
                    body: Default::default(),
                };
                if let CodecZenohNetworkEnvelopeVariantIn::Default { body: _o, .. } = &mut _out.body {
                    body.into_builder(_o)?;
                }
            }
        }
        Ok(())
    }


    /// Encode what this view says into the caller-owned sink: the bytes
    /// [`CodecZenohNetworkEnvelopeIn::encode`] writes for the value [`Self::into_builder`]
    /// fills, written straight from the view, walking each list, without the
    /// builder. It writes the canonical wire, not the frame the view was decoded
    /// from, so a frame `decode` accepted in a form that is not canonical is
    /// not passed on as it came.
    pub fn encode<S: SceSink>(&self, w: &mut S) -> Result<(), S::Error> {
        CodecZenohNetworkEnvelopeWire::encode_form(self, w)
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
}

// ── Records (ADR 0130) ───────────────────────────────────────────────
// The frames of `CodecZenohNetworkEnvelope` laid one after the other, read one record
// at a time: `next` peeks the tag of a record and hands out a handle of the arm
// it names, and the arm's view is read only when the handle is, so the stack
// under the call that reads it holds that arm's view and no other. A record
// handed out and not read is skipped as the arm it was handed out as, never as
// the view of every arm.

/// How a record of the arm `CodecZenohInterest` is read: as
/// [`CodecZenohInterestView`], from where the record starts.
#[allow(dead_code)]
pub struct CodecZenohNetworkEnvelopeCodecZenohInterestRecord;

impl ::sce_forge_runtime::codec::RecordRead for CodecZenohNetworkEnvelopeCodecZenohInterestRecord {
    type View<'f> = CodecZenohInterestView<'f>;

    #[inline]
    fn read<'f>(reader: &mut SceReader<'f>) -> Self::View<'f> {
        CodecZenohInterestView::read_with(reader, &mut ())
    }
}

impl<'f, H: super::codec_zenoh_interest::CodecZenohInterestHook<'f>> ::sce_forge_runtime::codec::RecordReadWith<'f, H> for CodecZenohNetworkEnvelopeCodecZenohInterestRecord {
    #[inline]
    fn read_with(reader: &mut SceReader<'f>, hook: &mut H) -> Self::View<'f> {
        CodecZenohInterestView::read_with(reader, hook)
    }
}

/// How a record of the arm `CodecZenohResponseFinal` is read: as
/// [`CodecZenohResponseFinalView`], from where the record starts.
#[allow(dead_code)]
pub struct CodecZenohNetworkEnvelopeCodecZenohResponseFinalRecord;

impl ::sce_forge_runtime::codec::RecordRead for CodecZenohNetworkEnvelopeCodecZenohResponseFinalRecord {
    type View<'f> = CodecZenohResponseFinalView<'f>;

    #[inline]
    fn read<'f>(reader: &mut SceReader<'f>) -> Self::View<'f> {
        CodecZenohResponseFinalView::read_with(reader, &mut ())
    }
}

impl<'f, H: super::codec_zenoh_response_final::CodecZenohResponseFinalHook<'f>> ::sce_forge_runtime::codec::RecordReadWith<'f, H> for CodecZenohNetworkEnvelopeCodecZenohResponseFinalRecord {
    #[inline]
    fn read_with(reader: &mut SceReader<'f>, hook: &mut H) -> Self::View<'f> {
        CodecZenohResponseFinalView::read_with(reader, hook)
    }
}

/// How a record of the arm `CodecZenohResponse` is read: as
/// [`CodecZenohResponseView`], from where the record starts.
#[allow(dead_code)]
pub struct CodecZenohNetworkEnvelopeCodecZenohResponseRecord;

impl ::sce_forge_runtime::codec::RecordRead for CodecZenohNetworkEnvelopeCodecZenohResponseRecord {
    type View<'f> = CodecZenohResponseView<'f>;

    #[inline]
    fn read<'f>(reader: &mut SceReader<'f>) -> Self::View<'f> {
        CodecZenohResponseView::read_with(reader, &mut ())
    }
}

impl<'f, H: super::codec_zenoh_response::CodecZenohResponseHook<'f>> ::sce_forge_runtime::codec::RecordReadWith<'f, H> for CodecZenohNetworkEnvelopeCodecZenohResponseRecord {
    #[inline]
    fn read_with(reader: &mut SceReader<'f>, hook: &mut H) -> Self::View<'f> {
        CodecZenohResponseView::read_with(reader, hook)
    }
}

/// How a record of the arm `CodecZenohRequest` is read: as
/// [`CodecZenohRequestView`], from where the record starts.
#[allow(dead_code)]
pub struct CodecZenohNetworkEnvelopeCodecZenohRequestRecord;

impl ::sce_forge_runtime::codec::RecordRead for CodecZenohNetworkEnvelopeCodecZenohRequestRecord {
    type View<'f> = CodecZenohRequestView<'f>;

    #[inline]
    fn read<'f>(reader: &mut SceReader<'f>) -> Self::View<'f> {
        CodecZenohRequestView::read_with(reader, &mut ())
    }
}

impl<'f, H: super::codec_zenoh_request::CodecZenohRequestHook<'f>> ::sce_forge_runtime::codec::RecordReadWith<'f, H> for CodecZenohNetworkEnvelopeCodecZenohRequestRecord {
    #[inline]
    fn read_with(reader: &mut SceReader<'f>, hook: &mut H) -> Self::View<'f> {
        CodecZenohRequestView::read_with(reader, hook)
    }
}

/// How a record of the arm `CodecZenohPush` is read: as
/// [`CodecZenohPushView`], from where the record starts.
#[allow(dead_code)]
pub struct CodecZenohNetworkEnvelopeCodecZenohPushRecord;

impl ::sce_forge_runtime::codec::RecordRead for CodecZenohNetworkEnvelopeCodecZenohPushRecord {
    type View<'f> = CodecZenohPushView;

    #[inline]
    fn read<'f>(reader: &mut SceReader<'f>) -> Self::View<'f> {
        CodecZenohPushView::read_with(reader, &mut ())
    }
}

impl<'f, H: super::codec_zenoh_push::CodecZenohPushHook<'f>> ::sce_forge_runtime::codec::RecordReadWith<'f, H> for CodecZenohNetworkEnvelopeCodecZenohPushRecord {
    #[inline]
    fn read_with(reader: &mut SceReader<'f>, hook: &mut H) -> Self::View<'f> {
        CodecZenohPushView::read_with(reader, hook)
    }
}

/// How a record of the arm `CodecZenohDeclare` is read: as
/// [`CodecZenohDeclareView`], from where the record starts.
#[allow(dead_code)]
pub struct CodecZenohNetworkEnvelopeCodecZenohDeclareRecord;

impl ::sce_forge_runtime::codec::RecordRead for CodecZenohNetworkEnvelopeCodecZenohDeclareRecord {
    type View<'f> = CodecZenohDeclareView<'f>;

    #[inline]
    fn read<'f>(reader: &mut SceReader<'f>) -> Self::View<'f> {
        CodecZenohDeclareView::read_with(reader, &mut ())
    }
}

impl<'f, H: super::codec_zenoh_declare::CodecZenohDeclareHook<'f>> ::sce_forge_runtime::codec::RecordReadWith<'f, H> for CodecZenohNetworkEnvelopeCodecZenohDeclareRecord {
    #[inline]
    fn read_with(reader: &mut SceReader<'f>, hook: &mut H) -> Self::View<'f> {
        CodecZenohDeclareView::read_with(reader, hook)
    }
}

/// How a record of the arm `CodecZenohOam` is read: as
/// [`CodecZenohOamView`], from where the record starts.
#[allow(dead_code)]
pub struct CodecZenohNetworkEnvelopeCodecZenohOamRecord;

impl ::sce_forge_runtime::codec::RecordRead for CodecZenohNetworkEnvelopeCodecZenohOamRecord {
    type View<'f> = CodecZenohOamView<'f>;

    #[inline]
    fn read<'f>(reader: &mut SceReader<'f>) -> Self::View<'f> {
        CodecZenohOamView::read_with(reader, &mut ())
    }
}

impl<'f, H: super::codec_zenoh_oam::CodecZenohOamHook<'f>> ::sce_forge_runtime::codec::RecordReadWith<'f, H> for CodecZenohNetworkEnvelopeCodecZenohOamRecord {
    #[inline]
    fn read_with(reader: &mut SceReader<'f>, hook: &mut H) -> Self::View<'f> {
        CodecZenohOamView::read_with(reader, hook)
    }
}

/// One record of a [`CodecZenohNetworkEnvelopeRecords`], of the arm its tag names, not
/// yet read: a borrow of the reader and nothing else. `read()` reads the arm's
/// view and `read_with(hook)` shows `hook` each chain entry as it is read; a
/// record not read is skipped by the next `next`, as its own arm.
// Each arm is named by the codec the document names for it, the name the
// view's variant gives the same arm, so a consumer matches both by one name.
// With no default arm here, those names can share a prefix the generator did
// not choose and may not strip.
#[allow(dead_code, clippy::enum_variant_names)]
pub enum CodecZenohNetworkEnvelopeRecord<'r, 'f> {
    CodecZenohInterest(::sce_forge_runtime::codec::Record<'r, 'f, CodecZenohNetworkEnvelopeCodecZenohInterestRecord>),
    CodecZenohResponseFinal(::sce_forge_runtime::codec::Record<'r, 'f, CodecZenohNetworkEnvelopeCodecZenohResponseFinalRecord>),
    CodecZenohResponse(::sce_forge_runtime::codec::Record<'r, 'f, CodecZenohNetworkEnvelopeCodecZenohResponseRecord>),
    CodecZenohRequest(::sce_forge_runtime::codec::Record<'r, 'f, CodecZenohNetworkEnvelopeCodecZenohRequestRecord>),
    CodecZenohPush(::sce_forge_runtime::codec::Record<'r, 'f, CodecZenohNetworkEnvelopeCodecZenohPushRecord>),
    CodecZenohDeclare(::sce_forge_runtime::codec::Record<'r, 'f, CodecZenohNetworkEnvelopeCodecZenohDeclareRecord>),
    CodecZenohOam(::sce_forge_runtime::codec::Record<'r, 'f, CodecZenohNetworkEnvelopeCodecZenohOamRecord>),
}

// A record is a handle and its arm, whatever the arms' views hold, so handing
// one out costs the consumer two words of stack on every target.
const _: () = assert!(core::mem::size_of::<CodecZenohNetworkEnvelopeRecord<'static, 'static>>() <= 64);

/// The frames of `CodecZenohNetworkEnvelope` laid one after the other in `&'f [u8]`,
/// read one record at a time through one reader (docs/adr/0130). The sequence
/// ends at the end of the bytes, at a tag no arm names (the start of something
/// else, which a single frame's default arm would take), and at the first
/// refusal, which is its verdict.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct CodecZenohNetworkEnvelopeRecords<'f>(::sce_forge_runtime::codec::Records<'f>);

#[allow(dead_code)]
impl<'f> CodecZenohNetworkEnvelopeRecords<'f> {
    /// The records of `bytes`, none read.
    pub const fn new(bytes: &'f [u8]) -> Self {
        Self(::sce_forge_runtime::codec::Records::new(bytes))
    }

    /// The bytes of the records read whole: where a refused record, or the
    /// first byte no arm's tag names, begins.
    pub const fn consumed(&self) -> usize {
        self.0.consumed()
    }

    /// The sequence's verdict: the first refusal of any record read, or `Ok`.
    pub fn verdict(&self) -> Result<(), CodecError> {
        self.0.verdict()
    }

    /// The next record, of the arm its tag names; `None` at the end of the
    /// bytes, at a tag no arm names and once a record was refused.
    // A record borrows the sequence it was read from, which `Iterator::next`
    // cannot say: the consumer reads one record and then asks for the next.
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Option<CodecZenohNetworkEnvelopeRecord<'_, 'f>> {
        let _peek = self.0.head()?;
        match _peek & 0x1F {
            25u8 => Some(CodecZenohNetworkEnvelopeRecord::CodecZenohInterest(self.0.record())),
            26u8 => Some(CodecZenohNetworkEnvelopeRecord::CodecZenohResponseFinal(self.0.record())),
            27u8 => Some(CodecZenohNetworkEnvelopeRecord::CodecZenohResponse(self.0.record())),
            28u8 => Some(CodecZenohNetworkEnvelopeRecord::CodecZenohRequest(self.0.record())),
            29u8 => Some(CodecZenohNetworkEnvelopeRecord::CodecZenohPush(self.0.record())),
            30u8 => Some(CodecZenohNetworkEnvelopeRecord::CodecZenohDeclare(self.0.record())),
            31u8 => Some(CodecZenohNetworkEnvelopeRecord::CodecZenohOam(self.0.record())),
            _ => None,
        }
    }
}

// ── Dispatch (ADR 0202) ──────────────────────────────────────────────
// A frame of `CodecZenohNetworkEnvelope` read as the arm its tag names: that arm's view
// is read from where the frame starts and handed to the arm's method, so the
// stack under the read holds that arm's view and no other.

/// What a read of a frame of `CodecZenohNetworkEnvelope` hands the arm its tag names to
/// (docs/adr/0202): one method per arm, handed the arm's view, read whole, and
/// the hook each chain entry of it was shown to. What the method answers is
/// what [`CodecZenohNetworkEnvelopeView::dispatch_with`] answers.
#[allow(dead_code)]
pub trait CodecZenohNetworkEnvelopeVisitor<'f, H = ()> {
    /// What each method answers.
    type Out;

    /// The frame is the arm `CodecZenohInterest`: its view, read whole.
    fn visit_codec_zenoh_interest(&mut self, view: CodecZenohInterestView<'f>, hook: &mut H) -> Self::Out;

    /// The frame is the arm `CodecZenohResponseFinal`: its view, read whole.
    fn visit_codec_zenoh_response_final(&mut self, view: CodecZenohResponseFinalView<'f>, hook: &mut H) -> Self::Out;

    /// The frame is the arm `CodecZenohResponse`: its view, read whole.
    fn visit_codec_zenoh_response(&mut self, view: CodecZenohResponseView<'f>, hook: &mut H) -> Self::Out;

    /// The frame is the arm `CodecZenohRequest`: its view, read whole.
    fn visit_codec_zenoh_request(&mut self, view: CodecZenohRequestView<'f>, hook: &mut H) -> Self::Out;

    /// The frame is the arm `CodecZenohPush`: its view, read whole.
    fn visit_codec_zenoh_push(&mut self, view: CodecZenohPushView, hook: &mut H) -> Self::Out;

    /// The frame is the arm `CodecZenohDeclare`: its view, read whole.
    fn visit_codec_zenoh_declare(&mut self, view: CodecZenohDeclareView<'f>, hook: &mut H) -> Self::Out;

    /// The frame is the arm `CodecZenohOam`: its view, read whole.
    fn visit_codec_zenoh_oam(&mut self, view: CodecZenohOamView<'f>, hook: &mut H) -> Self::Out;

    /// The frame's tag, `tag`, is one no arm names: the view of the catch-all,
    /// read whole.
    fn other(&mut self, tag: CodecZenohNetworkEnvelopeUnknownTag, view: CodecZenohOamView<'f>, hook: &mut H) -> Self::Out;
}

#[allow(dead_code)]
impl<'a> CodecZenohNetworkEnvelopeView<'a> {
    /// Read the frame at `cursor` as the arm its tag names and hand that arm's
    /// view to the arm's method of `visitor` (docs/adr/0202), every chain entry
    /// admitted: [`Self::dispatch_with`] with `()` as the hook.
    pub fn dispatch<'f, V: CodecZenohNetworkEnvelopeVisitor<'f>>(cursor: &mut SceCursor<'f>, visitor: &mut V) -> Result<V::Out, CodecError> {
        Self::dispatch_with(cursor, &mut (), visitor)
    }

    /// Read the frame at `cursor` as the arm its tag names, each chain entry
    /// shown to `hook` as it is read, and hand that arm's view and `hook` to
    /// the arm's method of `visitor` (docs/adr/0202): its answer is the answer.
    /// The cursor moves past the frame where the arm's view was read whole,
    /// as a decode moves it; a frame the arm's read refuses is answered with
    /// its refusal, no method is handed it, and the cursor stays where the
    /// frame starts.
    pub fn dispatch_with<'f, H: CodecZenohNetworkEnvelopeHook<'f>, V: CodecZenohNetworkEnvelopeVisitor<'f, H>>(cursor: &mut SceCursor<'f>, hook: &mut H, visitor: &mut V) -> Result<V::Out, CodecError> {
        let _peek = cursor.peek_u8()?;
        match _peek & 0x1F {
            25u8 => {
                let view = cursor.read_frame(|reader| CodecZenohInterestView::read_with(reader, hook))?;
                Ok(visitor.visit_codec_zenoh_interest(view, hook))
            }
            26u8 => {
                let view = cursor.read_frame(|reader| CodecZenohResponseFinalView::read_with(reader, hook))?;
                Ok(visitor.visit_codec_zenoh_response_final(view, hook))
            }
            27u8 => {
                let view = cursor.read_frame(|reader| CodecZenohResponseView::read_with(reader, hook))?;
                Ok(visitor.visit_codec_zenoh_response(view, hook))
            }
            28u8 => {
                let view = cursor.read_frame(|reader| CodecZenohRequestView::read_with(reader, hook))?;
                Ok(visitor.visit_codec_zenoh_request(view, hook))
            }
            29u8 => {
                let view = cursor.read_frame(|reader| CodecZenohPushView::read_with(reader, hook))?;
                Ok(visitor.visit_codec_zenoh_push(view, hook))
            }
            30u8 => {
                let view = cursor.read_frame(|reader| CodecZenohDeclareView::read_with(reader, hook))?;
                Ok(visitor.visit_codec_zenoh_declare(view, hook))
            }
            31u8 => {
                let view = cursor.read_frame(|reader| CodecZenohOamView::read_with(reader, hook))?;
                Ok(visitor.visit_codec_zenoh_oam(view, hook))
            }
            other => {
                let view = cursor.read_frame(|reader| CodecZenohOamView::read_with(reader, hook))?;
                Ok(visitor.other(CodecZenohNetworkEnvelopeUnknownTag(other), view, hook))
            }
        }
    }
}

// ── Owned projection (storage-parameterised native form) ─────────────
// `CodecZenohNetworkEnvelope<'a>` above is a zero-copy view borrowing the decode
// buffer. Consumers that persist a decoded value beyond the buffer's
// lifetime — including the self-contained bounded-collection that stores
// elements by value — call `.try_into_owned()` for this lifetime-free
// `CodecZenohNetworkEnvelopeOwned`. The rkyv-style Archived(borrowed) ↔ native
// (owned) split, both generated from the one SCXML source (SSOT).
//
// The owned form is parameterised by a storage profile rather than fixed at
// build-configuration time: `CodecZenohNetworkEnvelopeOwned<Heap>` holds growable
// containers with the declared capacities advisory, `CodecZenohNetworkEnvelopeOwned<Inline>`
// holds every field inline at its declared capacity and never allocates, and
// both exist in the same binary. `CodecZenohNetworkEnvelopeOwned` alone is the build's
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
// `let v: CodecZenohNetworkEnvelopeOwned = CodecZenohNetworkEnvelopeOwned { .. };`
// — because the fields reach the profile through its associated container
// types, which cannot be run backwards to recover the profile from a value.
// Naming it once is also what lets each field's container infer, so no call
// site repeats a capacity. A capacity is not in this file at all except as
// what `Inline` holds: a deployment answers for the same tags from its own.

#[allow(dead_code)]
impl<'a, D> CodecZenohNetworkEnvelopeVariantIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecZenohNetworkEnvelopeLentStorage {
    /// Deep-copy this borrowed variant body into its owned mirror at the
    /// given storage profile. Fallible because a borrowed arm body's own
    /// projection re-checks its declared capacities (the same bounds decode
    /// enforces) — on the growable profile no check can fire.
    pub fn try_into_owned_in<S: CodecZenohNetworkEnvelopeFrom<'a>>(self) -> Result<CodecZenohNetworkEnvelopeOwnedVariant<S>, CodecError> {
        Ok(match self {
            Self::CodecZenohInterest(_b) => CodecZenohNetworkEnvelopeOwnedVariant::CodecZenohInterest(_b.try_into_owned_in::<S>()?),
            Self::CodecZenohResponseFinal(_b) => CodecZenohNetworkEnvelopeOwnedVariant::CodecZenohResponseFinal(_b.try_into_owned_in::<S>()?),
            Self::CodecZenohResponse(_b) => CodecZenohNetworkEnvelopeOwnedVariant::CodecZenohResponse(_b.try_into_owned_in::<S>()?),
            Self::CodecZenohRequest(_b) => CodecZenohNetworkEnvelopeOwnedVariant::CodecZenohRequest(_b.try_into_owned_in::<S>()?),
            Self::CodecZenohPush(_b) => CodecZenohNetworkEnvelopeOwnedVariant::CodecZenohPush(_b),
            Self::CodecZenohDeclare(_b) => CodecZenohNetworkEnvelopeOwnedVariant::CodecZenohDeclare(_b.try_into_owned_in::<S>()?),
            Self::CodecZenohOam(_b) => CodecZenohNetworkEnvelopeOwnedVariant::CodecZenohOam(_b.try_into_owned_in::<S>()?),
            Self::Default { tag, body } => CodecZenohNetworkEnvelopeOwnedVariant::Default { tag, body: body.try_into_owned_in::<S>()? },
        })
    }
}

#[allow(dead_code)]
impl<S: CodecZenohNetworkEnvelopeStorage> CodecZenohNetworkEnvelopeOwnedVariant<S> {
    /// Re-borrow this owned variant body back into its borrowed mirror —
    /// the inverse of the projection above. Reuses the borrowed view's
    /// single `encode`; the owned form deliberately carries no encode of
    /// its own.
    pub fn try_as_borrowed(&self) -> Result<CodecZenohNetworkEnvelopeVariantIn<::sce_forge_runtime::codec::Lent<'_, S>>, CodecError> {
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
    pub fn try_as_borrowed_into<'o>(&'o self, _out: &mut CodecZenohNetworkEnvelopeVariantIn<::sce_forge_runtime::codec::Lent<'o, S>>) -> Result<(), CodecError> {
        match self {
            CodecZenohNetworkEnvelopeOwnedVariant::CodecZenohInterest(_b) => {
                *_out = CodecZenohNetworkEnvelopeVariantIn::CodecZenohInterest(Default::default());
                if let CodecZenohNetworkEnvelopeVariantIn::CodecZenohInterest(_o) = _out {
                    _b.try_as_borrowed_into(_o)?;
                }
            }
            CodecZenohNetworkEnvelopeOwnedVariant::CodecZenohResponseFinal(_b) => {
                *_out = CodecZenohNetworkEnvelopeVariantIn::CodecZenohResponseFinal(Default::default());
                if let CodecZenohNetworkEnvelopeVariantIn::CodecZenohResponseFinal(_o) = _out {
                    _b.try_as_borrowed_into(_o)?;
                }
            }
            CodecZenohNetworkEnvelopeOwnedVariant::CodecZenohResponse(_b) => {
                *_out = CodecZenohNetworkEnvelopeVariantIn::CodecZenohResponse(Default::default());
                if let CodecZenohNetworkEnvelopeVariantIn::CodecZenohResponse(_o) = _out {
                    _b.try_as_borrowed_into(_o)?;
                }
            }
            CodecZenohNetworkEnvelopeOwnedVariant::CodecZenohRequest(_b) => {
                *_out = CodecZenohNetworkEnvelopeVariantIn::CodecZenohRequest(Default::default());
                if let CodecZenohNetworkEnvelopeVariantIn::CodecZenohRequest(_o) = _out {
                    _b.try_as_borrowed_into(_o)?;
                }
            }
            CodecZenohNetworkEnvelopeOwnedVariant::CodecZenohPush(_b) => {
                *_out = CodecZenohNetworkEnvelopeVariantIn::CodecZenohPush(Default::default());
                if let CodecZenohNetworkEnvelopeVariantIn::CodecZenohPush(_o) = _out {
                    *_o = _b.clone();
                }
            }
            CodecZenohNetworkEnvelopeOwnedVariant::CodecZenohDeclare(_b) => {
                *_out = CodecZenohNetworkEnvelopeVariantIn::CodecZenohDeclare(Default::default());
                if let CodecZenohNetworkEnvelopeVariantIn::CodecZenohDeclare(_o) = _out {
                    _b.try_as_borrowed_into(_o)?;
                }
            }
            CodecZenohNetworkEnvelopeOwnedVariant::CodecZenohOam(_b) => {
                *_out = CodecZenohNetworkEnvelopeVariantIn::CodecZenohOam(Default::default());
                if let CodecZenohNetworkEnvelopeVariantIn::CodecZenohOam(_o) = _out {
                    _b.try_as_borrowed_into(_o)?;
                }
            }
            CodecZenohNetworkEnvelopeOwnedVariant::Default { tag, body } => {
                *_out = CodecZenohNetworkEnvelopeVariantIn::Default { tag: *tag, body: Default::default() };
                if let CodecZenohNetworkEnvelopeVariantIn::Default { body: _o, .. } = _out {
                    body.try_as_borrowed_into(_o)?;
                }
            }
        }
        Ok(())
    }
}

// The lent value at any profile `D` that holds its lists: what a decode of a
// frame gives where bytes and text borrow it, `CodecZenohNetworkEnvelope<'a>` being it
// at `Inline` (docs/adr/0077 §7).
#[allow(dead_code)]
impl<'a, D> CodecZenohNetworkEnvelopeIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecZenohNetworkEnvelopeLentStorage {
    /// Deep-copy this borrowed zero-copy view into an owned, lifetime-free
    /// [`CodecZenohNetworkEnvelopeOwned`] held in the given storage profile. Call at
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
    pub fn try_into_owned_in<S: CodecZenohNetworkEnvelopeFrom<'a>>(self) -> Result<CodecZenohNetworkEnvelopeOwned<S>, CodecError> {
        Ok(CodecZenohNetworkEnvelopeOwned {
            body: self.body.try_into_owned_in::<S>()?,
        })
    }

    // No projection at the build's default profile: on the heap-free tier
    // that is `Inline`, which holds no field whose protocol states no bound
    // (docs/adr/0077 §7). Name the profile, `try_into_owned_in::<S>()`.
}

#[allow(dead_code)]
impl<S: CodecZenohNetworkEnvelopeStorage> CodecZenohNetworkEnvelopeOwned<S> {
    /// Re-borrow this owned value back into the zero-copy borrowed view —
    /// the inverse of `try_into_owned_in`. `encode` lives only on the
    /// borrowed view (the owned form is read-only), so an owned consumer
    /// reaches it via `try_as_borrowed` then `encode` / `encode_to_vec`.
    /// Each field is projected by reference — a cheap re-borrow, not a copy.
    /// Fallible: a bounded `<sce:repeat>` / `<sce:tlv-chain>` list holding
    /// more than its declared `N` raises `CodecError::TooManyElements` — the
    /// same bound decode enforces. Only a growable profile can hold such a
    /// list; on the inline profile the source is already within bounds.
    pub fn try_as_borrowed(&self) -> Result<CodecZenohNetworkEnvelopeIn<::sce_forge_runtime::codec::Lent<'_, S>>, CodecError> {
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
    pub fn try_as_borrowed_into<'o>(&'o self, _out: &mut CodecZenohNetworkEnvelopeIn<::sce_forge_runtime::codec::Lent<'o, S>>) -> Result<(), CodecError> {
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
    pub fn transcode_in<D: for<'x> CodecZenohNetworkEnvelopeFrom<'x>>(&self) -> Result<CodecZenohNetworkEnvelopeOwned<D>, CodecError> {
        self.try_as_borrowed()?.try_into_owned_in::<D>()
    }
}
