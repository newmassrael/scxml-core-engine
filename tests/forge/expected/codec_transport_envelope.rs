#![doc = "SCE-MAP: codec_transport_envelope:68 :: _forge_body"]
// SCE-MAP: codec_transport_envelope:68 :: _forge_body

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

use super::codec_zenoh_close::CodecZenohClose;
use super::codec_zenoh_keep_alive::CodecZenohKeepAlive;

/// A tag `CodecTransportEnvelope` names no arm for, which its default arm holds: a
/// value inside the 5 bits the tag is read from and outside
/// every arm's tag (docs/adr/0065 §6 R3). A default arm is written with the tag
/// it holds and read back as the default arm, so no tag it holds is refused.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct CodecTransportEnvelopeUnknownTag(u8);

#[allow(dead_code)]
impl CodecTransportEnvelopeUnknownTag {
    /// `tag` as a tag no arm names, or `None` when it is past the tag's bits or
    /// is an arm's.
    pub const fn new(tag: u8) -> Option<Self> {
        match tag {
            1..=7 => None,
            _ if tag > 31 => None,
            _ => Some(Self(tag)),
        }
    }

    /// The tag.
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl ::sce_forge_runtime::codec::UnknownTag for CodecTransportEnvelopeUnknownTag {
    const SPACE: ::sce_forge_runtime::codec::TagSpace =
        ::sce_forge_runtime::codec::TagSpace::new(31, &[(1, 7)]);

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
use super::codec_zenoh_init_body::CodecZenohInitBodyOwned;
use super::codec_zenoh_open_body::CodecZenohOpenBodyOwned;
use super::codec_zenoh_frame::CodecZenohFrameOwned;
use super::codec_zenoh_fragment::CodecZenohFragmentOwned;
use super::codec_zenoh_join::CodecZenohJoinOwned;
/// What `CodecTransportEnvelopeIn` and the codecs it holds ask of a storage profile.
#[allow(dead_code)]
pub trait CodecTransportEnvelopeStorage: ::core::fmt::Debug + Clone + PartialEq + super::codec_zenoh_init_body::CodecZenohInitBodyStorage + super::codec_zenoh_open_body::CodecZenohOpenBodyStorage + super::codec_zenoh_frame::CodecZenohFrameStorage + super::codec_zenoh_fragment::CodecZenohFragmentStorage + super::codec_zenoh_join::CodecZenohJoinStorage {}

impl<S: ::core::fmt::Debug + Clone + PartialEq + super::codec_zenoh_init_body::CodecZenohInitBodyStorage + super::codec_zenoh_open_body::CodecZenohOpenBodyStorage + super::codec_zenoh_frame::CodecZenohFrameStorage + super::codec_zenoh_fragment::CodecZenohFragmentStorage + super::codec_zenoh_join::CodecZenohJoinStorage> CodecTransportEnvelopeStorage for S {}

/// What `CodecTransportEnvelopeIn<Lent<'a, D>>` asks of the profile `D`: how it holds
/// the lists of `CodecTransportEnvelope` and of the codecs it holds, since the lent
/// form borrows every byte string and text from the frame (docs/adr/0077 §7).
#[allow(dead_code)]
pub trait CodecTransportEnvelopeLentStorage: ::core::fmt::Debug + Clone + PartialEq + super::codec_zenoh_init_body::CodecZenohInitBodyLentStorage + super::codec_zenoh_open_body::CodecZenohOpenBodyLentStorage + super::codec_zenoh_frame::CodecZenohFrameLentStorage + super::codec_zenoh_fragment::CodecZenohFragmentLentStorage + super::codec_zenoh_join::CodecZenohJoinLentStorage {}

impl<D: ::core::fmt::Debug + Clone + PartialEq + super::codec_zenoh_init_body::CodecZenohInitBodyLentStorage + super::codec_zenoh_open_body::CodecZenohOpenBodyLentStorage + super::codec_zenoh_frame::CodecZenohFrameLentStorage + super::codec_zenoh_fragment::CodecZenohFragmentLentStorage + super::codec_zenoh_join::CodecZenohJoinLentStorage> CodecTransportEnvelopeLentStorage for D {}

/// What a decode of a frame of the lifetime `'f` asks of a storage profile
/// beside CodecTransportEnvelopeStorage: how it stores each field of that frame.
/// Where the build reads the value by its table, the profile also states
/// itself (CodecTransportEnvelopeStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecTransportEnvelopeFrom<'f>: CodecTransportEnvelopeStorage + super::codec_zenoh_init_body::CodecZenohInitBodyFrom<'f> + super::codec_zenoh_open_body::CodecZenohOpenBodyFrom<'f> + super::codec_zenoh_frame::CodecZenohFrameFrom<'f> + super::codec_zenoh_fragment::CodecZenohFragmentFrom<'f> + super::codec_zenoh_join::CodecZenohJoinFrom<'f> {
    /// Read a `CodecTransportEnvelopeIn` through `cursor` in the form the build
    /// gives it: by its table, or by its printed body.
    #[doc(hidden)]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecTransportEnvelopeIn<Self>
    where
        Self: Sized;

    /// [`Self::read_by_form`] into `out`, which the read writes over.
    #[doc(hidden)]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecTransportEnvelopeIn<Self>)
    where
        Self: Sized;
}

impl<'f, S: CodecTransportEnvelopeStorage + super::codec_zenoh_init_body::CodecZenohInitBodyFrom<'f> + super::codec_zenoh_open_body::CodecZenohOpenBodyFrom<'f> + super::codec_zenoh_frame::CodecZenohFrameFrom<'f> + super::codec_zenoh_fragment::CodecZenohFragmentFrom<'f> + super::codec_zenoh_join::CodecZenohJoinFrom<'f>> CodecTransportEnvelopeFrom<'f> for S {
    #[inline]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecTransportEnvelopeIn<S> {
        CodecTransportEnvelopeIn::<S>::read(cursor)
    }

    #[inline]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecTransportEnvelopeIn<S>) {
        CodecTransportEnvelopeIn::<S>::read_into(cursor, out);
    }
}

/// What a table of `CodecTransportEnvelopeIn`, or of a codec it holds, asks of a
/// storage profile beside CodecTransportEnvelopeStorage: that the profile and the
/// container of each field state their layouts (docs/adr/0180, D2). The impls
/// that read and write a value by its table ask it, and no public signature
/// does; the profile holds every codec its build keeps printed without it.
#[allow(dead_code)]
pub trait CodecTransportEnvelopeStated: CodecTransportEnvelopeStorage + ::sce_forge_runtime::table::StatedProfile + super::codec_zenoh_init_body::CodecZenohInitBodyStated + super::codec_zenoh_open_body::CodecZenohOpenBodyStated + super::codec_zenoh_frame::CodecZenohFrameStated + super::codec_zenoh_fragment::CodecZenohFragmentStated + super::codec_zenoh_join::CodecZenohJoinStated {}

impl<S: CodecTransportEnvelopeStorage + ::sce_forge_runtime::table::StatedProfile + super::codec_zenoh_init_body::CodecZenohInitBodyStated + super::codec_zenoh_open_body::CodecZenohOpenBodyStated + super::codec_zenoh_frame::CodecZenohFrameStated + super::codec_zenoh_fragment::CodecZenohFragmentStated + super::codec_zenoh_join::CodecZenohJoinStated> CodecTransportEnvelopeStated for S {}

/// What an encode of `CodecTransportEnvelopeIn` asks of a storage profile beside
/// CodecTransportEnvelopeStorage: that each codec it holds is written at the profile
/// too, and where the build writes the value by its table, that the profile
/// states itself (CodecTransportEnvelopeStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecTransportEnvelopeWrite: CodecTransportEnvelopeStorage + super::codec_zenoh_init_body::CodecZenohInitBodyWrite + super::codec_zenoh_open_body::CodecZenohOpenBodyWrite + super::codec_zenoh_frame::CodecZenohFrameWrite + super::codec_zenoh_fragment::CodecZenohFragmentWrite + super::codec_zenoh_join::CodecZenohJoinWrite {
    /// Write `value` into `w` in the form the build gives it: by its table,
    /// or by its printed body, with the flags a parent sets where the codec
    /// has any (docs/adr/0180, D5).
    #[doc(hidden)]
    fn write_by_form<K: SceSink>(value: &CodecTransportEnvelopeIn<Self>, w: &mut K, over: &CodecTransportEnvelopeOverrides) -> Result<(), K::Error>
    where
        Self: Sized;
}

impl<S: CodecTransportEnvelopeStorage + super::codec_zenoh_init_body::CodecZenohInitBodyWrite + super::codec_zenoh_open_body::CodecZenohOpenBodyWrite + super::codec_zenoh_frame::CodecZenohFrameWrite + super::codec_zenoh_fragment::CodecZenohFragmentWrite + super::codec_zenoh_join::CodecZenohJoinWrite> CodecTransportEnvelopeWrite for S {
    #[inline]
    fn write_by_form<K: SceSink>(value: &CodecTransportEnvelopeIn<S>, w: &mut K, over: &CodecTransportEnvelopeOverrides) -> Result<(), K::Error> {
        CodecTransportEnvelopeWire::write_printed_in(value, w, over)
    }
}
// `CodecTransportEnvelopeIn<S>` is the one value this codec has, at the storage
// profile `S` (docs/adr/0077 §7). `CodecTransportEnvelope<'a>` is it on `Lent`, which
// borrows bytes and text from the frame, and `CodecTransportEnvelopeOwned<S>` names it
// at a profile that holds them.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
pub struct CodecTransportEnvelopeIn<S: CodecTransportEnvelopeStorage> {
    pub header: u8,
    pub body: CodecTransportEnvelopeVariantIn<S>,
}

/// The eager form: bytes and text borrowed from the frame, lists held inline.
#[allow(dead_code)]
pub type CodecTransportEnvelope<'a> = CodecTransportEnvelopeIn<::sce_forge_runtime::codec::Lent<'a>>;

/// The value at a profile that holds its bytes and text, named
/// with the profile: the build's default on the heap-free tier is `Inline`, which
/// holds no field whose protocol states no bound (docs/adr/0077 §7).
#[allow(dead_code)]
pub type CodecTransportEnvelopeOwned<S> = CodecTransportEnvelopeIn<S>;

impl<S: CodecTransportEnvelopeStorage> Default for CodecTransportEnvelopeIn<S> {
    fn default() -> Self {
        Self {
            header: Default::default(),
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
pub enum CodecTransportEnvelopeVariantIn<S: CodecTransportEnvelopeStorage> {
    CodecZenohInitBody(CodecZenohInitBodyOwned<S>),
    CodecZenohOpenBody(CodecZenohOpenBodyOwned<S>),
    CodecZenohClose(CodecZenohClose),
    CodecZenohKeepAlive(CodecZenohKeepAlive),
    CodecZenohFrame(CodecZenohFrameOwned<S>),
    CodecZenohFragment(CodecZenohFragmentOwned<S>),
    CodecZenohJoin(CodecZenohJoinOwned<S>),
    Default {
        tag: CodecTransportEnvelopeUnknownTag,
        body: CodecZenohClose,
    },
}

#[allow(dead_code)]
pub type CodecTransportEnvelopeVariant<'a> = CodecTransportEnvelopeVariantIn<::sce_forge_runtime::codec::Lent<'a>>;

#[allow(dead_code)]
pub type CodecTransportEnvelopeOwnedVariant<S> = CodecTransportEnvelopeVariantIn<S>;

impl<S: CodecTransportEnvelopeStorage> Default for CodecTransportEnvelopeVariantIn<S> {
    fn default() -> Self {
        // RFC variant-default-uniformity: pick the declared default
        // arm (`<sce:arm default="true"/>`) so a freshly-constructed
        // envelope round-trips byte-exactly through `encode() ->
        // decode()` — pairs with the inner codec's `<sce:flag value=>`
        // -baked `Default::default()` to close the dispatch loop.
        Self::CodecZenohClose(CodecZenohClose::default())
    }
}

// `CodecTransportEnvelope` is not a table of its value's layout (docs/adr/0180, D1):
// the number `header.A` is an input a held codec says, which no table derives, so every build reads and writes it by its printed body.

#[allow(dead_code)]
impl<S: CodecTransportEnvelopeStorage> CodecTransportEnvelopeIn<S> {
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
    pub fn decode<'f>(cursor: &mut SceCursor<'f>) -> Result<Self, CodecError> where S: CodecTransportEnvelopeFrom<'f> {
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
    pub fn decode_into<'f>(cursor: &mut SceCursor<'f>, _out: &mut Self) -> Result<(), CodecError> where S: CodecTransportEnvelopeFrom<'f> {
        cursor.read_frame(|cursor| Self::read_into(cursor, _out))
    }

    /// Read the frame through `cursor`, the frame's reader, into `_out`: every
    /// read total, each refusal recorded in the reader and the first of them
    /// the frame's verdict, which the reader says once the frame is read
    /// (docs/adr/0128). A codec that embeds or dispatches to this one reads it
    /// through its own reader, so one frame has one verdict, and through this
    /// one function, out of line where the set reads it from two sites or more
    /// so that no site holds a copy (docs/adr/0136, docs/adr/0137).
    pub fn read_into<'f>(cursor: &mut SceReader<'f>, _out: &mut Self) where S: CodecTransportEnvelopeFrom<'f> {
        // Decode fixed prefix (RFC §synth-5-B variant primitive: fields
        // sit before the variant suffix on the wire).
        let raw = cursor.take_array::<1>();
        let header = raw[0];
        // Dispatch on the tag field; each arm reads its body codec from the
        // reader where `_out.body` holds it, so no arm body is returned up
        // through the variant wrapper (docs/adr/0049). An arm is installed,
        // holding its body's default, only where `_out.body` holds another
        // arm: a destination that holds the arm already, as one a caller
        // reads frame after frame into does, is read into as it is, every
        // field of the body written by its read (docs/adr/0128). The default
        // arm (when declared) carries the runtime tag value so encode can
        // round-trip it back onto the wire.
        match header & 0x1F {
            1u8 => {
                if !matches!(_out.body, CodecTransportEnvelopeVariantIn::CodecZenohInitBody(_)) {
                    _out.body = CodecTransportEnvelopeVariantIn::CodecZenohInitBody(CodecZenohInitBodyOwned::<S>::default());
                }
                if let CodecTransportEnvelopeVariantIn::CodecZenohInitBody(_b) = &mut _out.body {
                    CodecZenohInitBodyOwned::<S>::read_into(cursor, _b, (header >> 6) & 0x1, (header >> 5) & 0x1);
                }
            }
            2u8 => {
                if !matches!(_out.body, CodecTransportEnvelopeVariantIn::CodecZenohOpenBody(_)) {
                    _out.body = CodecTransportEnvelopeVariantIn::CodecZenohOpenBody(CodecZenohOpenBodyOwned::<S>::default());
                }
                if let CodecTransportEnvelopeVariantIn::CodecZenohOpenBody(_b) = &mut _out.body {
                    CodecZenohOpenBodyOwned::<S>::read_into(cursor, _b, (header >> 5) & 0x1);
                }
            }
            3u8 => {
                if !matches!(_out.body, CodecTransportEnvelopeVariantIn::CodecZenohClose(_)) {
                    _out.body = CodecTransportEnvelopeVariantIn::CodecZenohClose(CodecZenohClose::default());
                }
                if let CodecTransportEnvelopeVariantIn::CodecZenohClose(_b) = &mut _out.body {
                    CodecZenohClose::read_into(cursor, _b);
                }
            }
            4u8 => {
                if !matches!(_out.body, CodecTransportEnvelopeVariantIn::CodecZenohKeepAlive(_)) {
                    _out.body = CodecTransportEnvelopeVariantIn::CodecZenohKeepAlive(CodecZenohKeepAlive::default());
                }
                if let CodecTransportEnvelopeVariantIn::CodecZenohKeepAlive(_b) = &mut _out.body {
                    CodecZenohKeepAlive::read_into(cursor, _b);
                }
            }
            5u8 => {
                if !matches!(_out.body, CodecTransportEnvelopeVariantIn::CodecZenohFrame(_)) {
                    _out.body = CodecTransportEnvelopeVariantIn::CodecZenohFrame(CodecZenohFrameOwned::<S>::default());
                }
                if let CodecTransportEnvelopeVariantIn::CodecZenohFrame(_b) = &mut _out.body {
                    CodecZenohFrameOwned::<S>::read_into(cursor, _b);
                }
            }
            6u8 => {
                if !matches!(_out.body, CodecTransportEnvelopeVariantIn::CodecZenohFragment(_)) {
                    _out.body = CodecTransportEnvelopeVariantIn::CodecZenohFragment(CodecZenohFragmentOwned::<S>::default());
                }
                if let CodecTransportEnvelopeVariantIn::CodecZenohFragment(_b) = &mut _out.body {
                    CodecZenohFragmentOwned::<S>::read_into(cursor, _b);
                }
            }
            7u8 => {
                if !matches!(_out.body, CodecTransportEnvelopeVariantIn::CodecZenohJoin(_)) {
                    _out.body = CodecTransportEnvelopeVariantIn::CodecZenohJoin(CodecZenohJoinOwned::<S>::default());
                }
                if let CodecTransportEnvelopeVariantIn::CodecZenohJoin(_b) = &mut _out.body {
                    CodecZenohJoinOwned::<S>::read_into(cursor, _b, (header >> 6) & 0x1);
                }
            }
            other => {
                if let CodecTransportEnvelopeVariantIn::Default { tag, .. } = &mut _out.body {
                    *tag = CodecTransportEnvelopeUnknownTag(other);
                } else {
                    _out.body = CodecTransportEnvelopeVariantIn::Default {
                        tag: CodecTransportEnvelopeUnknownTag(other),
                        body: CodecZenohClose::default(),
                    };
                }
                if let CodecTransportEnvelopeVariantIn::Default { body: _b, .. } = &mut _out.body {
                    CodecZenohClose::read_into(cursor, _b);
                }
            }
        }
        _out.header = header;

    }

    /// [`Self::read_into`] of a value of its own: a list's entry, which the
    /// list then holds.
    pub fn read<'f>(cursor: &mut SceReader<'f>) -> Self where S: CodecTransportEnvelopeFrom<'f> {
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

    pub fn a(&self) -> bool {
        (self.header & 0x20) != 0
    }

    pub fn set_a(&mut self, v: bool) {
        if v {
            self.header |= 0x20;
        } else {
            self.header &= !0x20;
        }
    }

    pub fn s(&self) -> bool {
        (self.header & 0x40) != 0
    }

    pub fn set_s(&mut self, v: bool) {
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
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> where S: CodecTransportEnvelopeWrite {
        CodecTransportEnvelopeWire::encode_form(self, w)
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
        pub fn encode_to_vec(&self) -> Vec<u8> where S: CodecTransportEnvelopeWrite {
            let mut _sce_v: Vec<u8> = Vec::new();
            let Ok(()) = self.encode(&mut VecSink::new(&mut _sce_v));
            _sce_v
        }
    }
}

/// The arm of `CodecTransportEnvelope`'s variant a value holds, each arm's body as the
/// source it says. The tag is not among them: `CodecTransportEnvelope` derives it from
/// the arm, as it derives a length, and a default arm presents the tag
/// it could not name.
// A default arm's tag is read by the codec that embeds this one and
// derives its own carrier bits from the arm, which not every build uses.
#[allow(dead_code)]
pub enum CodecTransportEnvelopeVariantForm<'s, A0: ?Sized, A1: ?Sized, A2: ?Sized, A3: ?Sized, A4: ?Sized, A5: ?Sized, A6: ?Sized, D: ?Sized> {
    CodecZenohInitBody(&'s A0),
    CodecZenohOpenBody(&'s A1),
    CodecZenohClose(&'s A2),
    CodecZenohKeepAlive(&'s A3),
    CodecZenohFrame(&'s A4),
    CodecZenohFragment(&'s A5),
    CodecZenohJoin(&'s A6),
    Default { tag: CodecTransportEnvelopeUnknownTag, body: &'s D },
}

impl<'s, A0: ?Sized, A1: ?Sized, A2: ?Sized, A3: ?Sized, A4: ?Sized, A5: ?Sized, A6: ?Sized, D: ?Sized> CodecTransportEnvelopeVariantForm<'s, A0, A1, A2, A3, A4, A5, A6, D> {
    /// The tag of the arm this is: the value the document gives a known
    /// arm, and the tag a default arm holds. It is the tag the encode
    /// writes, or the one a caller hands the decode for a variant whose
    /// wire form carries none.
    pub fn tag(&self) -> u8 {
        match self {
            Self::CodecZenohInitBody(_) => 1,
            Self::CodecZenohOpenBody(_) => 2,
            Self::CodecZenohClose(_) => 3,
            Self::CodecZenohKeepAlive(_) => 4,
            Self::CodecZenohFrame(_) => 5,
            Self::CodecZenohFragment(_) => 6,
            Self::CodecZenohJoin(_) => 7,
            Self::Default { tag, .. } => tag.get(),
        }
    }
}

/// Flags of `CodecTransportEnvelope` a parent sets in place of the ones a value presents:
/// the end flag of a chain whose entries are `CodecTransportEnvelope`, which the chain
/// derives from where an entry stands.
#[doc(hidden)]
#[derive(Debug, Default, Clone, Copy)]
pub struct CodecTransportEnvelopeOverrides {
    /// The `Z` flag of `header`, when a parent sets it.
    pub header_z: Option<bool>,
}

#[allow(dead_code)]
impl CodecTransportEnvelopeOverrides {
    /// Sets `Z` of `header` and nothing else.
    #[allow(clippy::needless_update)]
    pub fn header_z(value: bool) -> Self {
        Self { header_z: Some(value), ..Self::default() }
    }
}

// ── Form (docs/adr/0180, D5) ─────────────────────────────────────────
/// What a form of `CodecTransportEnvelope` says beside the arm of its variant: its presented
/// fields, which the entry of an arm (`CodecTransportEnvelopeWire::encode_{arm}`) reads
/// apart from the arm's body (docs/adr/0171).
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecTransportEnvelopeSource`], by filling the
/// parts ([`CodecTransportEnvelopeParts::of`]).
#[doc(hidden)]
pub trait CodecTransportEnvelopeEnvelopeForm: ::sce_forge_runtime::__private::Form {
    /// The `header` field.
    fn header(&self) -> u8;
}

/// The forms of `CodecTransportEnvelope` its printed body writes: their fields
/// ([`CodecTransportEnvelopeEnvelopeForm`]) and the arm of the variant each holds, written by the
/// form the build gives the codec.
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecTransportEnvelopeSource`], by filling the
/// parts ([`CodecTransportEnvelopeParts::of`]).
#[doc(hidden)]
pub trait CodecTransportEnvelopeForm: CodecTransportEnvelopeEnvelopeForm {
    /// The arm of the variant this value holds.
    fn body(&self) -> CodecTransportEnvelopeVariantForm<'_, impl super::codec_zenoh_init_body::CodecZenohInitBodyForm, impl super::codec_zenoh_open_body::CodecZenohOpenBodyForm, impl super::codec_zenoh_close::CodecZenohCloseForm, impl super::codec_zenoh_keep_alive::CodecZenohKeepAliveForm, impl super::codec_zenoh_frame::CodecZenohFrameForm, impl super::codec_zenoh_fragment::CodecZenohFragmentForm, impl super::codec_zenoh_join::CodecZenohJoinForm, impl super::codec_zenoh_close::CodecZenohCloseForm>;

    /// [`Self::write_form`] with the flags a parent sets in place of the
    /// ones the value holds.
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecTransportEnvelopeOverrides) -> Result<(), K::Error>;

    /// Write the value into `w` by the form the build gives the codec: its
    /// printed body, or its table. A parent writes a value it holds
    /// through this, whatever form the value is in.
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        self.write_form_in(w, &CodecTransportEnvelopeOverrides::default())
    }
}

impl<T: CodecTransportEnvelopeEnvelopeForm + ?Sized> CodecTransportEnvelopeEnvelopeForm for &T {
    fn header(&self) -> u8 {
        (**self).header()
    }
}

impl<T: CodecTransportEnvelopeForm + ?Sized> CodecTransportEnvelopeForm for &T {
    fn body(&self) -> CodecTransportEnvelopeVariantForm<'_, impl super::codec_zenoh_init_body::CodecZenohInitBodyForm, impl super::codec_zenoh_open_body::CodecZenohOpenBodyForm, impl super::codec_zenoh_close::CodecZenohCloseForm, impl super::codec_zenoh_keep_alive::CodecZenohKeepAliveForm, impl super::codec_zenoh_frame::CodecZenohFrameForm, impl super::codec_zenoh_fragment::CodecZenohFragmentForm, impl super::codec_zenoh_join::CodecZenohJoinForm, impl super::codec_zenoh_close::CodecZenohCloseForm> {
        (**self).body()
    }
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecTransportEnvelopeOverrides) -> Result<(), K::Error> {
        (**self).write_form_in(w, over)
    }
}

// ── Source (ADR 0058) ────────────────────────────────────────────────
/// What a value of `CodecTransportEnvelope` says beside the arm of its variant: its presented
/// fields, each in the type its parts hold it in.
/// A consumer's type implements it, and its value reaches the encode through
/// the parts it fills ([`CodecTransportEnvelopeParts::of`]), the one way in. A length, a count or
/// the flag a gated field is announced by is not among them; the encode
/// computes those from what is.
pub trait CodecTransportEnvelopeEnvelopeSource {
    /// The `header` field.
    fn header(&self) -> u8;
}

/// What a value of `CodecTransportEnvelope` says: its presented fields ([`CodecTransportEnvelopeEnvelopeSource`]) and
/// the arm of its variant it holds, as its parts hold it.
pub trait CodecTransportEnvelopeSource: CodecTransportEnvelopeEnvelopeSource {
    /// The arm of the variant this value holds.
    fn body(&self) -> CodecTransportEnvelopePartsBody<'_>;
}

/// The arm of `CodecTransportEnvelope`'s variant that [`CodecTransportEnvelopeParts`] holds, its body in place.
// The arms hold bodies of different sizes in place, as the value's enum
// does, which a table reads by its layout.
#[allow(dead_code, clippy::large_enum_variant)]
#[repr(C, u8)]
#[derive(Debug, Clone)]
pub enum CodecTransportEnvelopePartsBody<'a> {
    CodecZenohInitBody(super::codec_zenoh_init_body::CodecZenohInitBodyParts<'a>) = 0,
    CodecZenohOpenBody(super::codec_zenoh_open_body::CodecZenohOpenBodyParts<'a>) = 1,
    CodecZenohClose(super::codec_zenoh_close::CodecZenohCloseParts) = 2,
    CodecZenohKeepAlive(super::codec_zenoh_keep_alive::CodecZenohKeepAliveParts) = 3,
    CodecZenohFrame(super::codec_zenoh_frame::CodecZenohFrameParts<'a>) = 4,
    CodecZenohFragment(super::codec_zenoh_fragment::CodecZenohFragmentParts<'a>) = 5,
    CodecZenohJoin(super::codec_zenoh_join::CodecZenohJoinParts<'a>) = 6,
    /// The tag the grammar could not name, and the body it holds.
    Default { tag: CodecTransportEnvelopeUnknownTag, body: super::codec_zenoh_close::CodecZenohCloseParts } = 7,
}

/// A value of `CodecTransportEnvelope` held in the types a caller already has, which the
/// encode alone reads (docs/adr/0180, D5): each list a slice of its
/// entries' parts within its bound, each body its own parts in place and
/// each byte string a run of slices. A consumer's value is read into it
/// by [`Self::of`], the one way it reaches the encode.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecTransportEnvelopeParts<'a> {
    /// The `header` field.
    pub header: u8,
    /// The arm of the variant this value holds.
    pub body: CodecTransportEnvelopePartsBody<'a>,
}

/// The fields of [`CodecTransportEnvelopeParts`] beside the arm of the variant, in the same
/// types: what the entry of an arm is handed with that arm's body
/// (docs/adr/0171).
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecTransportEnvelopeEnvelopeParts {
    /// The `header` field.
    pub header: u8,
}

impl<'a> ::sce_forge_runtime::__private::Form for CodecTransportEnvelopeParts<'a> {}

impl ::sce_forge_runtime::__private::Form for CodecTransportEnvelopeEnvelopeParts {}

impl<'a> CodecTransportEnvelopeEnvelopeForm for CodecTransportEnvelopeParts<'a> {
    fn header(&self) -> u8 {
        self.header
    }
}

impl<'a> CodecTransportEnvelopeForm for CodecTransportEnvelopeParts<'a> {
    fn body(&self) -> CodecTransportEnvelopeVariantForm<'_, impl super::codec_zenoh_init_body::CodecZenohInitBodyForm, impl super::codec_zenoh_open_body::CodecZenohOpenBodyForm, impl super::codec_zenoh_close::CodecZenohCloseForm, impl super::codec_zenoh_keep_alive::CodecZenohKeepAliveForm, impl super::codec_zenoh_frame::CodecZenohFrameForm, impl super::codec_zenoh_fragment::CodecZenohFragmentForm, impl super::codec_zenoh_join::CodecZenohJoinForm, impl super::codec_zenoh_close::CodecZenohCloseForm> {
        match &self.body {
            CodecTransportEnvelopePartsBody::CodecZenohInitBody(_b) => CodecTransportEnvelopeVariantForm::CodecZenohInitBody(_b),
            CodecTransportEnvelopePartsBody::CodecZenohOpenBody(_b) => CodecTransportEnvelopeVariantForm::CodecZenohOpenBody(_b),
            CodecTransportEnvelopePartsBody::CodecZenohClose(_b) => CodecTransportEnvelopeVariantForm::CodecZenohClose(_b),
            CodecTransportEnvelopePartsBody::CodecZenohKeepAlive(_b) => CodecTransportEnvelopeVariantForm::CodecZenohKeepAlive(_b),
            CodecTransportEnvelopePartsBody::CodecZenohFrame(_b) => CodecTransportEnvelopeVariantForm::CodecZenohFrame(_b),
            CodecTransportEnvelopePartsBody::CodecZenohFragment(_b) => CodecTransportEnvelopeVariantForm::CodecZenohFragment(_b),
            CodecTransportEnvelopePartsBody::CodecZenohJoin(_b) => CodecTransportEnvelopeVariantForm::CodecZenohJoin(_b),
            CodecTransportEnvelopePartsBody::Default { tag, body } => CodecTransportEnvelopeVariantForm::Default { tag: *tag, body },
        }
    }
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecTransportEnvelopeOverrides) -> Result<(), K::Error> {
        CodecTransportEnvelopeWire::write_printed_in(self, w, over)
    }
}

impl CodecTransportEnvelopeEnvelopeForm for CodecTransportEnvelopeEnvelopeParts {
    fn header(&self) -> u8 {
        self.header
    }
}

#[allow(dead_code)]
impl<'a> CodecTransportEnvelopeParts<'a> {
    /// The parts of what `src` says, each accessor of [`CodecTransportEnvelopeSource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecTransportEnvelopeSource + ?Sized>(src: &'a S) -> Self {
        Self {
            header: src.header(),
            body: src.body(),
        }
    }

    /// Encode the parts into the caller-owned sink: the bytes the codec's
    /// `encode` writes for the value they hold, by the form the build gives
    /// the codec.
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecTransportEnvelopeWire::encode_form(self, w)
    }
}

#[allow(dead_code)]
impl CodecTransportEnvelopeEnvelopeParts {
    /// The parts of what `src` says, each accessor of [`CodecTransportEnvelopeEnvelopeSource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecTransportEnvelopeEnvelopeSource + ?Sized>(src: &S) -> Self {
        Self {
            header: src.header(),
        }
    }
}

#[allow(dead_code)]
impl<'a> CodecTransportEnvelopeParts<'a> {
    /// The least value of `CodecTransportEnvelope`'s parts: every number zero, every
    /// element a gate decides absent, every list, byte string and text
    /// empty, each body its own least value and the arm of the variant
    /// whose body has one (docs/adr/0180, amendment of 2026-12-13). A
    /// constant, which a writer fills a place no read reads with, as a
    /// slot of a list it stages: the build decided each fact a
    /// constructor of it would check.
    pub const VACANT: Self = Self {
        header: 0,
        body: CodecTransportEnvelopePartsBody::CodecZenohClose(<super::codec_zenoh_close::CodecZenohCloseParts>::VACANT),
    };
}

impl<S: CodecTransportEnvelopeWrite> ::sce_forge_runtime::__private::Form for CodecTransportEnvelopeOwned<S> {}

impl<S: CodecTransportEnvelopeWrite> CodecTransportEnvelopeEnvelopeForm for CodecTransportEnvelopeOwned<S> {
    fn header(&self) -> u8 {
        self.header
    }
}

impl<S: CodecTransportEnvelopeWrite> CodecTransportEnvelopeForm for CodecTransportEnvelopeOwned<S> {
    fn body(&self) -> CodecTransportEnvelopeVariantForm<'_, impl super::codec_zenoh_init_body::CodecZenohInitBodyForm, impl super::codec_zenoh_open_body::CodecZenohOpenBodyForm, impl super::codec_zenoh_close::CodecZenohCloseForm, impl super::codec_zenoh_keep_alive::CodecZenohKeepAliveForm, impl super::codec_zenoh_frame::CodecZenohFrameForm, impl super::codec_zenoh_fragment::CodecZenohFragmentForm, impl super::codec_zenoh_join::CodecZenohJoinForm, impl super::codec_zenoh_close::CodecZenohCloseForm> {
        match &self.body {
            CodecTransportEnvelopeOwnedVariant::CodecZenohInitBody(_b) => CodecTransportEnvelopeVariantForm::CodecZenohInitBody(_b),
            CodecTransportEnvelopeOwnedVariant::CodecZenohOpenBody(_b) => CodecTransportEnvelopeVariantForm::CodecZenohOpenBody(_b),
            CodecTransportEnvelopeOwnedVariant::CodecZenohClose(_b) => CodecTransportEnvelopeVariantForm::CodecZenohClose(_b),
            CodecTransportEnvelopeOwnedVariant::CodecZenohKeepAlive(_b) => CodecTransportEnvelopeVariantForm::CodecZenohKeepAlive(_b),
            CodecTransportEnvelopeOwnedVariant::CodecZenohFrame(_b) => CodecTransportEnvelopeVariantForm::CodecZenohFrame(_b),
            CodecTransportEnvelopeOwnedVariant::CodecZenohFragment(_b) => CodecTransportEnvelopeVariantForm::CodecZenohFragment(_b),
            CodecTransportEnvelopeOwnedVariant::CodecZenohJoin(_b) => CodecTransportEnvelopeVariantForm::CodecZenohJoin(_b),
            CodecTransportEnvelopeOwnedVariant::Default { tag, body } => CodecTransportEnvelopeVariantForm::Default { tag: *tag, body },
        }
    }
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecTransportEnvelopeOverrides) -> Result<(), K::Error> {
        CodecTransportEnvelopeWire::write_printed_in(self, w, over)
    }
}

/// The codec `CodecTransportEnvelope` itself: what writes a form of its value (its value,
/// its view or its parts, [`CodecTransportEnvelopeParts`]), holding no value and naming no
/// storage profile. A parent and every form write through it, so a
/// profile that cannot hold some field is never asked for here
/// (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecTransportEnvelopeWire;

#[allow(dead_code)]
impl CodecTransportEnvelopeWire {
    /// Encode the value `src` holds into the caller-owned sink: the bytes
    /// `CodecTransportEnvelope::encode` writes for it. A length, a count or a gate flag is
    /// computed from what
    /// `src` holds. Every value `src` can hold has a frame, so the
    /// only error is the sink's (docs/adr/0065).
    pub fn encode_form<S: CodecTransportEnvelopeForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed(src, w)
    }

    /// The tag of the arm `src` holds ([`CodecTransportEnvelopeVariantForm::tag`]).
    pub fn tag_of<S: CodecTransportEnvelopeForm + ?Sized>(src: &S) -> u8 {
        src.body().tag()
    }

    /// [`Self::encode_form`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_printed<S: CodecTransportEnvelopeForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed_in(src, w, &CodecTransportEnvelopeOverrides::default())
    }

    /// [`Self::write_printed`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_printed_in<S: CodecTransportEnvelopeForm + ?Sized, K: SceSink>(src: &S, w: &mut K, over: &CodecTransportEnvelopeOverrides) -> Result<(), K::Error> {
        let _d_header_mid: u8 = src.body().tag();
        let _o_d_header_a_arm: Option<usize> = match src.body() {
            CodecTransportEnvelopeVariantForm::CodecZenohInitBody(_b) => Some(usize::from(super::codec_zenoh_init_body::CodecZenohInitBodyWire::input_a(_b))),
            CodecTransportEnvelopeVariantForm::CodecZenohOpenBody(_b) => Some(usize::from(super::codec_zenoh_open_body::CodecZenohOpenBodyWire::input_a(_b))),
            _ => None,
        };
        let _f_d_header_a: Option<usize> = if _o_d_header_a_arm.is_some() { Some(_o_d_header_a_arm.unwrap_or(0)) } else { None };
        let _o_d_header_s_arm: Option<usize> = match src.body() {
            CodecTransportEnvelopeVariantForm::CodecZenohInitBody(_b) => Some(usize::from(super::codec_zenoh_init_body::CodecZenohInitBodyWire::input_s(_b))),
            CodecTransportEnvelopeVariantForm::CodecZenohJoin(_b) => Some(usize::from(super::codec_zenoh_join::CodecZenohJoinWire::input_s(_b))),
            _ => None,
        };
        let _f_d_header_s: Option<usize> = if _o_d_header_s_arm.is_some() { Some(_o_d_header_s_arm.unwrap_or(0)) } else { None };
        let mut _c_header: u8 = (src.header() & !0x1F) | _d_header_mid;
        if let Some(_n) = _f_d_header_a {
            _c_header = (_c_header & !0x20) | ((_n as u8) << 5);
        }
        if let Some(_n) = _f_d_header_s {
            _c_header = (_c_header & !0x40) | ((_n as u8) << 6);
        }
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        w.write_u8(_c_header)?;
        match src.body() {
            CodecTransportEnvelopeVariantForm::CodecZenohInitBody(_b) => super::codec_zenoh_init_body::CodecZenohInitBodyForm::write_form(_b, w)?,
            CodecTransportEnvelopeVariantForm::CodecZenohOpenBody(_b) => super::codec_zenoh_open_body::CodecZenohOpenBodyForm::write_form(_b, w)?,
            CodecTransportEnvelopeVariantForm::CodecZenohClose(_b) => super::codec_zenoh_close::CodecZenohCloseForm::write_form(_b, w)?,
            CodecTransportEnvelopeVariantForm::CodecZenohKeepAlive(_b) => super::codec_zenoh_keep_alive::CodecZenohKeepAliveForm::write_form(_b, w)?,
            CodecTransportEnvelopeVariantForm::CodecZenohFrame(_b) => super::codec_zenoh_frame::CodecZenohFrameForm::write_form(_b, w)?,
            CodecTransportEnvelopeVariantForm::CodecZenohFragment(_b) => super::codec_zenoh_fragment::CodecZenohFragmentForm::write_form(_b, w)?,
            CodecTransportEnvelopeVariantForm::CodecZenohJoin(_b) => super::codec_zenoh_join::CodecZenohJoinForm::write_form(_b, w)?,
            CodecTransportEnvelopeVariantForm::Default { body: _b, .. } => super::codec_zenoh_close::CodecZenohCloseForm::write_form(_b, w)?,
        }
        Ok(())
    }

    /// The bytes [`Self::encode_form`] writes for `src`, found without
    /// writing them: the sum of the widths of its fields, each codec it
    /// holds by its own `size_of` (docs/adr/0200).
    #[inline]
    pub fn size_of<S: CodecTransportEnvelopeForm + ?Sized>(src: &S) -> usize {
        Self::size_of_in(src, &CodecTransportEnvelopeOverrides::default())
    }

    /// [`Self::size_of`] with the flags a parent sets in place of the
    /// ones `src` holds, the size of `write_printed_in`.
    #[allow(unused_variables, unused_assignments)]
    pub fn size_of_in<S: CodecTransportEnvelopeForm + ?Sized>(src: &S, over: &CodecTransportEnvelopeOverrides) -> usize {
        let mut _n: usize = 0;
        let _d_header_mid: u8 = src.body().tag();
        let _o_d_header_a_arm: Option<usize> = match src.body() {
            CodecTransportEnvelopeVariantForm::CodecZenohInitBody(_b) => Some(usize::from(super::codec_zenoh_init_body::CodecZenohInitBodyWire::input_a(_b))),
            CodecTransportEnvelopeVariantForm::CodecZenohOpenBody(_b) => Some(usize::from(super::codec_zenoh_open_body::CodecZenohOpenBodyWire::input_a(_b))),
            _ => None,
        };
        let _f_d_header_a: Option<usize> = if _o_d_header_a_arm.is_some() { Some(_o_d_header_a_arm.unwrap_or(0)) } else { None };
        let _o_d_header_s_arm: Option<usize> = match src.body() {
            CodecTransportEnvelopeVariantForm::CodecZenohInitBody(_b) => Some(usize::from(super::codec_zenoh_init_body::CodecZenohInitBodyWire::input_s(_b))),
            CodecTransportEnvelopeVariantForm::CodecZenohJoin(_b) => Some(usize::from(super::codec_zenoh_join::CodecZenohJoinWire::input_s(_b))),
            _ => None,
        };
        let _f_d_header_s: Option<usize> = if _o_d_header_s_arm.is_some() { Some(_o_d_header_s_arm.unwrap_or(0)) } else { None };
        let mut _c_header: u8 = (src.header() & !0x1F) | _d_header_mid;
        if let Some(_n) = _f_d_header_a {
            _c_header = (_c_header & !0x20) | ((_n as u8) << 5);
        }
        if let Some(_n) = _f_d_header_s {
            _c_header = (_c_header & !0x40) | ((_n as u8) << 6);
        }
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        _n += 1;
        _n += match src.body() {
            CodecTransportEnvelopeVariantForm::CodecZenohInitBody(_b) => super::codec_zenoh_init_body::CodecZenohInitBodyWire::size_of(_b),
            CodecTransportEnvelopeVariantForm::CodecZenohOpenBody(_b) => super::codec_zenoh_open_body::CodecZenohOpenBodyWire::size_of(_b),
            CodecTransportEnvelopeVariantForm::CodecZenohClose(_b) => super::codec_zenoh_close::CodecZenohCloseWire::size_of(_b),
            CodecTransportEnvelopeVariantForm::CodecZenohKeepAlive(_b) => super::codec_zenoh_keep_alive::CodecZenohKeepAliveWire::size_of(_b),
            CodecTransportEnvelopeVariantForm::CodecZenohFrame(_b) => super::codec_zenoh_frame::CodecZenohFrameWire::size_of(_b),
            CodecTransportEnvelopeVariantForm::CodecZenohFragment(_b) => super::codec_zenoh_fragment::CodecZenohFragmentWire::size_of(_b),
            CodecTransportEnvelopeVariantForm::CodecZenohJoin(_b) => super::codec_zenoh_join::CodecZenohJoinWire::size_of(_b),
            CodecTransportEnvelopeVariantForm::Default { body: _b, .. } => super::codec_zenoh_close::CodecZenohCloseWire::size_of(_b),
        };
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecTransportEnvelopePartsBody::CodecZenohInitBody`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_init_body<K: SceSink>(src: &CodecTransportEnvelopeEnvelopeParts, body: &super::codec_zenoh_init_body::CodecZenohInitBodyParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_init_body(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_init_body`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_init_body<K: SceSink>(src: &CodecTransportEnvelopeEnvelopeParts, body: &super::codec_zenoh_init_body::CodecZenohInitBodyParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_init_body_in(src, body, w, &CodecTransportEnvelopeOverrides::default())
    }

    /// [`Self::write_codec_zenoh_init_body`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_zenoh_init_body_in<K: SceSink>(src: &CodecTransportEnvelopeEnvelopeParts, body: &super::codec_zenoh_init_body::CodecZenohInitBodyParts<'_>, w: &mut K, over: &CodecTransportEnvelopeOverrides) -> Result<(), K::Error> {
        let _d_header_mid: u8 = 1;
        let _n_d_header_a_arm: usize = usize::from(super::codec_zenoh_init_body::CodecZenohInitBodyWire::input_a(body));
        let _n_d_header_s_arm: usize = usize::from(super::codec_zenoh_init_body::CodecZenohInitBodyWire::input_s(body));
        let _v_header_a: u8 = _n_d_header_a_arm as u8;
        let _v_header_s: u8 = _n_d_header_s_arm as u8;
        let mut _c_header: u8 = (((((src.header() & !0x1F) | _d_header_mid) & !0x20) | (_v_header_a << 5)) & !0x40) | (_v_header_s << 6);
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        w.write_u8(_c_header)?;
        super::codec_zenoh_init_body::CodecZenohInitBodyForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_init_body`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_init_body(src: &CodecTransportEnvelopeEnvelopeParts, body: &super::codec_zenoh_init_body::CodecZenohInitBodyParts<'_>) -> usize {
        let over = &CodecTransportEnvelopeOverrides::default();
        let mut _n: usize = 0;
        let _d_header_mid: u8 = 1;
        let _n_d_header_a_arm: usize = usize::from(super::codec_zenoh_init_body::CodecZenohInitBodyWire::input_a(body));
        let _n_d_header_s_arm: usize = usize::from(super::codec_zenoh_init_body::CodecZenohInitBodyWire::input_s(body));
        let _v_header_a: u8 = _n_d_header_a_arm as u8;
        let _v_header_s: u8 = _n_d_header_s_arm as u8;
        let mut _c_header: u8 = (((((src.header() & !0x1F) | _d_header_mid) & !0x20) | (_v_header_a << 5)) & !0x40) | (_v_header_s << 6);
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        _n += 1;
        _n += super::codec_zenoh_init_body::CodecZenohInitBodyWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecTransportEnvelopePartsBody::CodecZenohOpenBody`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_open_body<K: SceSink>(src: &CodecTransportEnvelopeEnvelopeParts, body: &super::codec_zenoh_open_body::CodecZenohOpenBodyParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_open_body(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_open_body`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_open_body<K: SceSink>(src: &CodecTransportEnvelopeEnvelopeParts, body: &super::codec_zenoh_open_body::CodecZenohOpenBodyParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_open_body_in(src, body, w, &CodecTransportEnvelopeOverrides::default())
    }

    /// [`Self::write_codec_zenoh_open_body`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_zenoh_open_body_in<K: SceSink>(src: &CodecTransportEnvelopeEnvelopeParts, body: &super::codec_zenoh_open_body::CodecZenohOpenBodyParts<'_>, w: &mut K, over: &CodecTransportEnvelopeOverrides) -> Result<(), K::Error> {
        let _d_header_mid: u8 = 2;
        let _n_d_header_a_arm: usize = usize::from(super::codec_zenoh_open_body::CodecZenohOpenBodyWire::input_a(body));
        let _v_header_a: u8 = _n_d_header_a_arm as u8;
        let mut _c_header: u8 = (((src.header() & !0x1F) | _d_header_mid) & !0x20) | (_v_header_a << 5);
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        w.write_u8(_c_header)?;
        super::codec_zenoh_open_body::CodecZenohOpenBodyForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_open_body`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_open_body(src: &CodecTransportEnvelopeEnvelopeParts, body: &super::codec_zenoh_open_body::CodecZenohOpenBodyParts<'_>) -> usize {
        let over = &CodecTransportEnvelopeOverrides::default();
        let mut _n: usize = 0;
        let _d_header_mid: u8 = 2;
        let _n_d_header_a_arm: usize = usize::from(super::codec_zenoh_open_body::CodecZenohOpenBodyWire::input_a(body));
        let _v_header_a: u8 = _n_d_header_a_arm as u8;
        let mut _c_header: u8 = (((src.header() & !0x1F) | _d_header_mid) & !0x20) | (_v_header_a << 5);
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        _n += 1;
        _n += super::codec_zenoh_open_body::CodecZenohOpenBodyWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecTransportEnvelopePartsBody::CodecZenohClose`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_close<K: SceSink>(src: &CodecTransportEnvelopeEnvelopeParts, body: &super::codec_zenoh_close::CodecZenohCloseParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_close(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_close`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_close<K: SceSink>(src: &CodecTransportEnvelopeEnvelopeParts, body: &super::codec_zenoh_close::CodecZenohCloseParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_close_in(src, body, w, &CodecTransportEnvelopeOverrides::default())
    }

    /// [`Self::write_codec_zenoh_close`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_zenoh_close_in<K: SceSink>(src: &CodecTransportEnvelopeEnvelopeParts, body: &super::codec_zenoh_close::CodecZenohCloseParts, w: &mut K, over: &CodecTransportEnvelopeOverrides) -> Result<(), K::Error> {
        let _d_header_mid: u8 = 3;
        let mut _c_header: u8 = (src.header() & !0x1F) | _d_header_mid;
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        w.write_u8(_c_header)?;
        super::codec_zenoh_close::CodecZenohCloseForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_close`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_close(src: &CodecTransportEnvelopeEnvelopeParts, body: &super::codec_zenoh_close::CodecZenohCloseParts) -> usize {
        let over = &CodecTransportEnvelopeOverrides::default();
        let mut _n: usize = 0;
        let _d_header_mid: u8 = 3;
        let mut _c_header: u8 = (src.header() & !0x1F) | _d_header_mid;
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        _n += 1;
        _n += super::codec_zenoh_close::CodecZenohCloseWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecTransportEnvelopePartsBody::CodecZenohKeepAlive`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_keep_alive<K: SceSink>(src: &CodecTransportEnvelopeEnvelopeParts, body: &super::codec_zenoh_keep_alive::CodecZenohKeepAliveParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_keep_alive(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_keep_alive`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_keep_alive<K: SceSink>(src: &CodecTransportEnvelopeEnvelopeParts, body: &super::codec_zenoh_keep_alive::CodecZenohKeepAliveParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_keep_alive_in(src, body, w, &CodecTransportEnvelopeOverrides::default())
    }

    /// [`Self::write_codec_zenoh_keep_alive`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_zenoh_keep_alive_in<K: SceSink>(src: &CodecTransportEnvelopeEnvelopeParts, body: &super::codec_zenoh_keep_alive::CodecZenohKeepAliveParts, w: &mut K, over: &CodecTransportEnvelopeOverrides) -> Result<(), K::Error> {
        let _d_header_mid: u8 = 4;
        let mut _c_header: u8 = (src.header() & !0x1F) | _d_header_mid;
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        w.write_u8(_c_header)?;
        super::codec_zenoh_keep_alive::CodecZenohKeepAliveForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_keep_alive`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_keep_alive(src: &CodecTransportEnvelopeEnvelopeParts, body: &super::codec_zenoh_keep_alive::CodecZenohKeepAliveParts) -> usize {
        let over = &CodecTransportEnvelopeOverrides::default();
        let mut _n: usize = 0;
        let _d_header_mid: u8 = 4;
        let mut _c_header: u8 = (src.header() & !0x1F) | _d_header_mid;
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        _n += 1;
        _n += super::codec_zenoh_keep_alive::CodecZenohKeepAliveWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecTransportEnvelopePartsBody::CodecZenohFrame`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_frame<K: SceSink>(src: &CodecTransportEnvelopeEnvelopeParts, body: &super::codec_zenoh_frame::CodecZenohFrameParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_frame(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_frame`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_frame<K: SceSink>(src: &CodecTransportEnvelopeEnvelopeParts, body: &super::codec_zenoh_frame::CodecZenohFrameParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_frame_in(src, body, w, &CodecTransportEnvelopeOverrides::default())
    }

    /// [`Self::write_codec_zenoh_frame`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_zenoh_frame_in<K: SceSink>(src: &CodecTransportEnvelopeEnvelopeParts, body: &super::codec_zenoh_frame::CodecZenohFrameParts<'_>, w: &mut K, over: &CodecTransportEnvelopeOverrides) -> Result<(), K::Error> {
        let _d_header_mid: u8 = 5;
        let mut _c_header: u8 = (src.header() & !0x1F) | _d_header_mid;
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        w.write_u8(_c_header)?;
        super::codec_zenoh_frame::CodecZenohFrameForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_frame`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_frame(src: &CodecTransportEnvelopeEnvelopeParts, body: &super::codec_zenoh_frame::CodecZenohFrameParts<'_>) -> usize {
        let over = &CodecTransportEnvelopeOverrides::default();
        let mut _n: usize = 0;
        let _d_header_mid: u8 = 5;
        let mut _c_header: u8 = (src.header() & !0x1F) | _d_header_mid;
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        _n += 1;
        _n += super::codec_zenoh_frame::CodecZenohFrameWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecTransportEnvelopePartsBody::CodecZenohFragment`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_fragment<K: SceSink>(src: &CodecTransportEnvelopeEnvelopeParts, body: &super::codec_zenoh_fragment::CodecZenohFragmentParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_fragment(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_fragment`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_fragment<K: SceSink>(src: &CodecTransportEnvelopeEnvelopeParts, body: &super::codec_zenoh_fragment::CodecZenohFragmentParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_fragment_in(src, body, w, &CodecTransportEnvelopeOverrides::default())
    }

    /// [`Self::write_codec_zenoh_fragment`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_zenoh_fragment_in<K: SceSink>(src: &CodecTransportEnvelopeEnvelopeParts, body: &super::codec_zenoh_fragment::CodecZenohFragmentParts<'_>, w: &mut K, over: &CodecTransportEnvelopeOverrides) -> Result<(), K::Error> {
        let _d_header_mid: u8 = 6;
        let mut _c_header: u8 = (src.header() & !0x1F) | _d_header_mid;
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        w.write_u8(_c_header)?;
        super::codec_zenoh_fragment::CodecZenohFragmentForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_fragment`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_fragment(src: &CodecTransportEnvelopeEnvelopeParts, body: &super::codec_zenoh_fragment::CodecZenohFragmentParts<'_>) -> usize {
        let over = &CodecTransportEnvelopeOverrides::default();
        let mut _n: usize = 0;
        let _d_header_mid: u8 = 6;
        let mut _c_header: u8 = (src.header() & !0x1F) | _d_header_mid;
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        _n += 1;
        _n += super::codec_zenoh_fragment::CodecZenohFragmentWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecTransportEnvelopePartsBody::CodecZenohJoin`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_join<K: SceSink>(src: &CodecTransportEnvelopeEnvelopeParts, body: &super::codec_zenoh_join::CodecZenohJoinParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_join(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_join`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_join<K: SceSink>(src: &CodecTransportEnvelopeEnvelopeParts, body: &super::codec_zenoh_join::CodecZenohJoinParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_join_in(src, body, w, &CodecTransportEnvelopeOverrides::default())
    }

    /// [`Self::write_codec_zenoh_join`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_zenoh_join_in<K: SceSink>(src: &CodecTransportEnvelopeEnvelopeParts, body: &super::codec_zenoh_join::CodecZenohJoinParts<'_>, w: &mut K, over: &CodecTransportEnvelopeOverrides) -> Result<(), K::Error> {
        let _d_header_mid: u8 = 7;
        let _n_d_header_s_arm: usize = usize::from(super::codec_zenoh_join::CodecZenohJoinWire::input_s(body));
        let _v_header_s: u8 = _n_d_header_s_arm as u8;
        let mut _c_header: u8 = (((src.header() & !0x1F) | _d_header_mid) & !0x40) | (_v_header_s << 6);
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        w.write_u8(_c_header)?;
        super::codec_zenoh_join::CodecZenohJoinForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_join`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_join(src: &CodecTransportEnvelopeEnvelopeParts, body: &super::codec_zenoh_join::CodecZenohJoinParts<'_>) -> usize {
        let over = &CodecTransportEnvelopeOverrides::default();
        let mut _n: usize = 0;
        let _d_header_mid: u8 = 7;
        let _n_d_header_s_arm: usize = usize::from(super::codec_zenoh_join::CodecZenohJoinWire::input_s(body));
        let _v_header_s: u8 = _n_d_header_s_arm as u8;
        let mut _c_header: u8 = (((src.header() & !0x1F) | _d_header_mid) & !0x40) | (_v_header_s << 6);
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        _n += 1;
        _n += super::codec_zenoh_join::CodecZenohJoinWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the default arm, whose tag is `tag`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_default<K: SceSink>(src: &CodecTransportEnvelopeEnvelopeParts, tag: CodecTransportEnvelopeUnknownTag, body: &super::codec_zenoh_close::CodecZenohCloseParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_default(src, tag, body, w)
    }

    /// [`Self::encode_default`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_default<K: SceSink>(src: &CodecTransportEnvelopeEnvelopeParts, tag: CodecTransportEnvelopeUnknownTag, body: &super::codec_zenoh_close::CodecZenohCloseParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_default_in(src, tag, body, w, &CodecTransportEnvelopeOverrides::default())
    }

    /// [`Self::write_default`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_default_in<K: SceSink>(src: &CodecTransportEnvelopeEnvelopeParts, tag: CodecTransportEnvelopeUnknownTag, body: &super::codec_zenoh_close::CodecZenohCloseParts, w: &mut K, over: &CodecTransportEnvelopeOverrides) -> Result<(), K::Error> {
        let _d_header_mid: u8 = tag.get();
        let mut _c_header: u8 = (src.header() & !0x1F) | _d_header_mid;
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        w.write_u8(_c_header)?;
        super::codec_zenoh_close::CodecZenohCloseForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_default`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_default(src: &CodecTransportEnvelopeEnvelopeParts, tag: CodecTransportEnvelopeUnknownTag, body: &super::codec_zenoh_close::CodecZenohCloseParts) -> usize {
        let over = &CodecTransportEnvelopeOverrides::default();
        let mut _n: usize = 0;
        let _d_header_mid: u8 = tag.get();
        let mut _c_header: u8 = (src.header() & !0x1F) | _d_header_mid;
        if let Some(_o) = over.header_z {
            _c_header = (_c_header & !0x80) | (u8::from(_o) << 7);
        }
        _n += 1;
        _n += super::codec_zenoh_close::CodecZenohCloseWire::size_of(body);
        _n
    }
}

impl<S: CodecTransportEnvelopeForm + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S> for CodecTransportEnvelopeWire {
    type Error<E> = E;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> where CodecError: From<K::Error> {
        <S as CodecTransportEnvelopeForm>::write_form(src, w)
    }

    #[inline]
    fn size(src: &S) -> Result<usize, Self::Error<::core::convert::Infallible>> {
        Ok(Self::size_of(src))
    }
}

#[allow(dead_code)]
impl CodecTransportEnvelopeWire {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: CodecTransportEnvelopeForm + ?Sized>(src: &S) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: CodecTransportEnvelopeForm + ?Sized>(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        <S as CodecTransportEnvelopeForm>::write_form(src, &mut sink)?;
        Ok(sink.position())
    }
}


// ── Owned projection (storage-parameterised native form) ─────────────
// `CodecTransportEnvelope<'a>` above is a zero-copy view borrowing the decode
// buffer. Consumers that persist a decoded value beyond the buffer's
// lifetime — including the self-contained bounded-collection that stores
// elements by value — call `.try_into_owned()` for this lifetime-free
// `CodecTransportEnvelopeOwned`. The rkyv-style Archived(borrowed) ↔ native
// (owned) split, both generated from the one SCXML source (SSOT).
//
// The owned form is parameterised by a storage profile rather than fixed at
// build-configuration time: `CodecTransportEnvelopeOwned<Heap>` holds growable
// containers with the declared capacities advisory, `CodecTransportEnvelopeOwned<Inline>`
// holds every field inline at its declared capacity and never allocates, and
// both exist in the same binary. `CodecTransportEnvelopeOwned` alone is the build's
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
// `let v: CodecTransportEnvelopeOwned = CodecTransportEnvelopeOwned { .. };`
// — because the fields reach the profile through its associated container
// types, which cannot be run backwards to recover the profile from a value.
// Naming it once is also what lets each field's container infer, so no call
// site repeats a capacity. A capacity is not in this file at all except as
// what `Inline` holds: a deployment answers for the same tags from its own.

#[allow(dead_code)]
impl<'a, D> CodecTransportEnvelopeVariantIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecTransportEnvelopeLentStorage {
    /// Deep-copy this borrowed variant body into its owned mirror at the
    /// given storage profile. Fallible because a borrowed arm body's own
    /// projection re-checks its declared capacities (the same bounds decode
    /// enforces) — on the growable profile no check can fire.
    pub fn try_into_owned_in<S: CodecTransportEnvelopeFrom<'a>>(self) -> Result<CodecTransportEnvelopeOwnedVariant<S>, CodecError> {
        Ok(match self {
            Self::CodecZenohInitBody(_b) => CodecTransportEnvelopeOwnedVariant::CodecZenohInitBody(_b.try_into_owned_in::<S>()?),
            Self::CodecZenohOpenBody(_b) => CodecTransportEnvelopeOwnedVariant::CodecZenohOpenBody(_b.try_into_owned_in::<S>()?),
            Self::CodecZenohClose(_b) => CodecTransportEnvelopeOwnedVariant::CodecZenohClose(_b),
            Self::CodecZenohKeepAlive(_b) => CodecTransportEnvelopeOwnedVariant::CodecZenohKeepAlive(_b),
            Self::CodecZenohFrame(_b) => CodecTransportEnvelopeOwnedVariant::CodecZenohFrame(_b.try_into_owned_in::<S>()?),
            Self::CodecZenohFragment(_b) => CodecTransportEnvelopeOwnedVariant::CodecZenohFragment(_b.try_into_owned_in::<S>()?),
            Self::CodecZenohJoin(_b) => CodecTransportEnvelopeOwnedVariant::CodecZenohJoin(_b.try_into_owned_in::<S>()?),
            Self::Default { tag, body } => CodecTransportEnvelopeOwnedVariant::Default { tag, body },
        })
    }
}

#[allow(dead_code)]
impl<S: CodecTransportEnvelopeStorage> CodecTransportEnvelopeOwnedVariant<S> {
    /// Re-borrow this owned variant body back into its borrowed mirror —
    /// the inverse of the projection above. Reuses the borrowed view's
    /// single `encode`; the owned form deliberately carries no encode of
    /// its own.
    pub fn as_borrowed(&self) -> CodecTransportEnvelopeVariantIn<::sce_forge_runtime::codec::Lent<'_, S>> {
        let mut _out = Default::default();
        self.as_borrowed_into(&mut _out);
        _out
    }

    /// [`Self::as_borrowed`] into a destination the caller
    /// owns: the active arm is installed in `_out` holding its body's default
    /// and that body is projected where it sits, so the arm body is never
    /// returned up through the variant wrapper.
    ///
    /// A bounded list moves by copying its whole declared capacity, so a
    /// projection that returns one copies the declared maximum at every layer
    /// it passes through. A caller on a path where that shows projects into a
    /// destination it owns. On `Err`, `_out` holds what was projected so far.
    pub fn as_borrowed_into<'o>(&'o self, _out: &mut CodecTransportEnvelopeVariantIn<::sce_forge_runtime::codec::Lent<'o, S>>) {
        match self {
            CodecTransportEnvelopeOwnedVariant::CodecZenohInitBody(_b) => {
                *_out = CodecTransportEnvelopeVariantIn::CodecZenohInitBody(Default::default());
                if let CodecTransportEnvelopeVariantIn::CodecZenohInitBody(_o) = _out {
                    _b.as_borrowed_into(_o);
                }
            }
            CodecTransportEnvelopeOwnedVariant::CodecZenohOpenBody(_b) => {
                *_out = CodecTransportEnvelopeVariantIn::CodecZenohOpenBody(Default::default());
                if let CodecTransportEnvelopeVariantIn::CodecZenohOpenBody(_o) = _out {
                    _b.as_borrowed_into(_o);
                }
            }
            CodecTransportEnvelopeOwnedVariant::CodecZenohClose(_b) => {
                *_out = CodecTransportEnvelopeVariantIn::CodecZenohClose(Default::default());
                if let CodecTransportEnvelopeVariantIn::CodecZenohClose(_o) = _out {
                    *_o = _b.clone();
                }
            }
            CodecTransportEnvelopeOwnedVariant::CodecZenohKeepAlive(_b) => {
                *_out = CodecTransportEnvelopeVariantIn::CodecZenohKeepAlive(Default::default());
                if let CodecTransportEnvelopeVariantIn::CodecZenohKeepAlive(_o) = _out {
                    *_o = _b.clone();
                }
            }
            CodecTransportEnvelopeOwnedVariant::CodecZenohFrame(_b) => {
                *_out = CodecTransportEnvelopeVariantIn::CodecZenohFrame(Default::default());
                if let CodecTransportEnvelopeVariantIn::CodecZenohFrame(_o) = _out {
                    _b.as_borrowed_into(_o);
                }
            }
            CodecTransportEnvelopeOwnedVariant::CodecZenohFragment(_b) => {
                *_out = CodecTransportEnvelopeVariantIn::CodecZenohFragment(Default::default());
                if let CodecTransportEnvelopeVariantIn::CodecZenohFragment(_o) = _out {
                    _b.as_borrowed_into(_o);
                }
            }
            CodecTransportEnvelopeOwnedVariant::CodecZenohJoin(_b) => {
                *_out = CodecTransportEnvelopeVariantIn::CodecZenohJoin(Default::default());
                if let CodecTransportEnvelopeVariantIn::CodecZenohJoin(_o) = _out {
                    _b.as_borrowed_into(_o);
                }
            }
            CodecTransportEnvelopeOwnedVariant::Default { tag, body } => {
                *_out = CodecTransportEnvelopeVariantIn::Default { tag: *tag, body: Default::default() };
                if let CodecTransportEnvelopeVariantIn::Default { body: _o, .. } = _out {
                    *_o = body.clone();
                }
            }
        }
        
    }
}

// The lent value at any profile `D` that holds its lists: what a decode of a
// frame gives where bytes and text borrow it, `CodecTransportEnvelope<'a>` being it
// at `Inline` (docs/adr/0077 §7).
#[allow(dead_code)]
impl<'a, D> CodecTransportEnvelopeIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecTransportEnvelopeLentStorage {
    /// Deep-copy this borrowed zero-copy view into an owned, lifetime-free
    /// [`CodecTransportEnvelopeOwned`] held in the given storage profile. Call at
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
    pub fn try_into_owned_in<S: CodecTransportEnvelopeFrom<'a>>(self) -> Result<CodecTransportEnvelopeOwned<S>, CodecError> {
        Ok(CodecTransportEnvelopeOwned {
            header: self.header,
            body: self.body.try_into_owned_in::<S>()?,
        })
    }

    // No projection at the build's default profile: on the heap-free tier
    // that is `Inline`, which holds no field whose protocol states no bound
    // (docs/adr/0077 §7). Name the profile, `try_into_owned_in::<S>()`.
}

#[allow(dead_code)]
impl<S: CodecTransportEnvelopeStorage> CodecTransportEnvelopeOwned<S> {
    /// Re-borrow this owned value back into the zero-copy borrowed view —
    /// the inverse of `try_into_owned_in`. `encode` lives only on the
    /// borrowed view (the owned form is read-only), so an owned consumer
    /// reaches it via `as_borrowed` then `encode` / `encode_to_vec`.
    /// Each field is projected by reference — a cheap re-borrow, not a copy.
    pub fn as_borrowed(&self) -> CodecTransportEnvelopeIn<::sce_forge_runtime::codec::Lent<'_, S>> {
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
    pub fn as_borrowed_into<'o>(&'o self, _out: &mut CodecTransportEnvelopeIn<::sce_forge_runtime::codec::Lent<'o, S>>) {
        _out.header = self.header;
        self.body.as_borrowed_into(&mut _out.body);
        
    }

    /// Move this value to a different storage profile — growable to inline
    /// when handing it to a path that must not allocate, or inline to
    /// growable when it is leaving that path.
    ///
    /// A checked projection through the borrowed view, not a re-decode: the
    /// bytes are copied once and every destination capacity is enforced, so
    /// a value that cannot fit the target profile is rejected here rather
    /// than truncated.
    pub fn transcode_in<D: for<'x> CodecTransportEnvelopeFrom<'x>>(&self) -> Result<CodecTransportEnvelopeOwned<D>, CodecError> {
        self.as_borrowed().try_into_owned_in::<D>()
    }
}
