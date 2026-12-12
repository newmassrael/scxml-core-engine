#![doc = "SCE-MAP: codec_zenoh_declaration:54 :: _forge_body"]
// SCE-MAP: codec_zenoh_declaration:54 :: _forge_body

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

use super::codec_zenoh_undecl_kexpr::CodecZenohUndeclKexpr;
use super::codec_zenoh_decl_final::CodecZenohDeclFinal;

use super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprView;
use super::codec_zenoh_undecl_kexpr::CodecZenohUndeclKexprView;
use super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberView;
use super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberView;
use super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableView;
use super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableView;
use super::codec_zenoh_decl_token::CodecZenohDeclTokenView;
use super::codec_zenoh_undecl_token::CodecZenohUndeclTokenView;
use super::codec_zenoh_decl_final::CodecZenohDeclFinalView;

/// A tag `CodecZenohDeclaration` names no arm for, which its default arm holds: a
/// value inside the 5 bits the tag is read from and outside
/// every arm's tag (docs/adr/0065 §6 R3). A default arm is written with the tag
/// it holds and read back as the default arm, so no tag it holds is refused.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct CodecZenohDeclarationUnknownTag(u8);

#[allow(dead_code)]
impl CodecZenohDeclarationUnknownTag {
    /// `tag` as a tag no arm names, or `None` when it is past the tag's bits or
    /// is an arm's.
    pub const fn new(tag: u8) -> Option<Self> {
        match tag {
            0..=7 | 26 => None,
            _ if tag > 31 => None,
            _ => Some(Self(tag)),
        }
    }

    /// The tag.
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl ::sce_forge_runtime::codec::UnknownTag for CodecZenohDeclarationUnknownTag {
    const SPACE: ::sce_forge_runtime::codec::TagSpace =
        ::sce_forge_runtime::codec::TagSpace::new(31, &[(0, 7), (26, 26)]);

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
use super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprOwned;
use super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberOwned;
use super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberOwned;
use super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableOwned;
use super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableOwned;
use super::codec_zenoh_decl_token::CodecZenohDeclTokenOwned;
use super::codec_zenoh_undecl_token::CodecZenohUndeclTokenOwned;
/// What `CodecZenohDeclarationIn` and the codecs it holds ask of a storage profile.
#[allow(dead_code)]
pub trait CodecZenohDeclarationStorage: ::core::fmt::Debug + Clone + PartialEq + super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprStorage + super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberStorage + super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberStorage + super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableStorage + super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableStorage + super::codec_zenoh_decl_token::CodecZenohDeclTokenStorage + super::codec_zenoh_undecl_token::CodecZenohUndeclTokenStorage {}

impl<S: ::core::fmt::Debug + Clone + PartialEq + super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprStorage + super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberStorage + super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberStorage + super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableStorage + super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableStorage + super::codec_zenoh_decl_token::CodecZenohDeclTokenStorage + super::codec_zenoh_undecl_token::CodecZenohUndeclTokenStorage> CodecZenohDeclarationStorage for S {}

/// What `CodecZenohDeclarationIn<Lent<'a, D>>` asks of the profile `D`: how it holds
/// the lists of `CodecZenohDeclaration` and of the codecs it holds, since the lent
/// form borrows every byte string and text from the frame (docs/adr/0077 §7).
#[allow(dead_code)]
pub trait CodecZenohDeclarationLentStorage: ::core::fmt::Debug + Clone + PartialEq + super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprLentStorage + super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberLentStorage + super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberLentStorage + super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableLentStorage + super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableLentStorage + super::codec_zenoh_decl_token::CodecZenohDeclTokenLentStorage + super::codec_zenoh_undecl_token::CodecZenohUndeclTokenLentStorage {}

impl<D: ::core::fmt::Debug + Clone + PartialEq + super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprLentStorage + super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberLentStorage + super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberLentStorage + super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableLentStorage + super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableLentStorage + super::codec_zenoh_decl_token::CodecZenohDeclTokenLentStorage + super::codec_zenoh_undecl_token::CodecZenohUndeclTokenLentStorage> CodecZenohDeclarationLentStorage for D {}

/// What a decode of a frame of the lifetime `'f` asks of a storage profile
/// beside CodecZenohDeclarationStorage: how it stores each field of that frame.
/// Where the build reads the value by its table, the profile also states
/// itself (CodecZenohDeclarationStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecZenohDeclarationFrom<'f>: CodecZenohDeclarationStorage + super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprFrom<'f> + super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberFrom<'f> + super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberFrom<'f> + super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableFrom<'f> + super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableFrom<'f> + super::codec_zenoh_decl_token::CodecZenohDeclTokenFrom<'f> + super::codec_zenoh_undecl_token::CodecZenohUndeclTokenFrom<'f> {
    /// Read a `CodecZenohDeclarationIn` through `cursor` in the form the build
    /// gives it: by its table, or by its printed body.
    #[doc(hidden)]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecZenohDeclarationIn<Self>
    where
        Self: Sized;

    /// [`Self::read_by_form`] into `out`, which the read writes over.
    #[doc(hidden)]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecZenohDeclarationIn<Self>)
    where
        Self: Sized;
}

impl<'f, S: CodecZenohDeclarationStorage + super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprFrom<'f> + super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberFrom<'f> + super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberFrom<'f> + super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableFrom<'f> + super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableFrom<'f> + super::codec_zenoh_decl_token::CodecZenohDeclTokenFrom<'f> + super::codec_zenoh_undecl_token::CodecZenohUndeclTokenFrom<'f>> CodecZenohDeclarationFrom<'f> for S {
    #[inline]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>) -> CodecZenohDeclarationIn<S> {
        CodecZenohDeclarationIn::<S>::read(cursor)
    }

    #[inline]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecZenohDeclarationIn<S>) {
        CodecZenohDeclarationIn::<S>::read_into(cursor, out);
    }
}

/// What a table of `CodecZenohDeclarationIn`, or of a codec it holds, asks of a
/// storage profile beside CodecZenohDeclarationStorage: that the profile and the
/// container of each field state their layouts (docs/adr/0180, D2). The impls
/// that read and write a value by its table ask it, and no public signature
/// does; the profile holds every codec its build keeps printed without it.
#[allow(dead_code)]
pub trait CodecZenohDeclarationStated: CodecZenohDeclarationStorage + ::sce_forge_runtime::table::StatedProfile + super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprStated + super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberStated + super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberStated + super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableStated + super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableStated + super::codec_zenoh_decl_token::CodecZenohDeclTokenStated + super::codec_zenoh_undecl_token::CodecZenohUndeclTokenStated {}

impl<S: CodecZenohDeclarationStorage + ::sce_forge_runtime::table::StatedProfile + super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprStated + super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberStated + super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberStated + super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableStated + super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableStated + super::codec_zenoh_decl_token::CodecZenohDeclTokenStated + super::codec_zenoh_undecl_token::CodecZenohUndeclTokenStated> CodecZenohDeclarationStated for S {}

/// What an encode of `CodecZenohDeclarationIn` asks of a storage profile beside
/// CodecZenohDeclarationStorage: that each codec it holds is written at the profile
/// too, and where the build writes the value by its table, that the profile
/// states itself (CodecZenohDeclarationStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecZenohDeclarationWrite: CodecZenohDeclarationStorage + super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprWrite + super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberWrite + super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberWrite + super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableWrite + super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableWrite + super::codec_zenoh_decl_token::CodecZenohDeclTokenWrite + super::codec_zenoh_undecl_token::CodecZenohUndeclTokenWrite {
    /// Write `value` into `w` in the form the build gives it: by its table,
    /// or by its printed body, with the flags a parent sets where the codec
    /// has any (docs/adr/0180, D5).
    #[doc(hidden)]
    fn write_by_form<K: SceSink>(value: &CodecZenohDeclarationIn<Self>, w: &mut K, over: &CodecZenohDeclarationOverrides) -> Result<(), K::Error>
    where
        Self: Sized;
}

impl<S: CodecZenohDeclarationStorage + super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprWrite + super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberWrite + super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberWrite + super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableWrite + super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableWrite + super::codec_zenoh_decl_token::CodecZenohDeclTokenWrite + super::codec_zenoh_undecl_token::CodecZenohUndeclTokenWrite> CodecZenohDeclarationWrite for S {
    #[inline]
    fn write_by_form<K: SceSink>(value: &CodecZenohDeclarationIn<S>, w: &mut K, over: &CodecZenohDeclarationOverrides) -> Result<(), K::Error> {
        CodecZenohDeclarationWire::write_printed_in(value, w, over)
    }
}
// `CodecZenohDeclarationIn<S>` is the one value this codec has, at the storage
// profile `S` (docs/adr/0077 §7). `CodecZenohDeclaration<'a>` is it on `Lent`, which
// borrows bytes and text from the frame, and `CodecZenohDeclarationOwned<S>` names it
// at a profile that holds them.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
pub struct CodecZenohDeclarationIn<S: CodecZenohDeclarationStorage> {
    pub header: u8,
    pub body: CodecZenohDeclarationVariantIn<S>,
}

/// The eager form: bytes and text borrowed from the frame, lists held inline.
#[allow(dead_code)]
pub type CodecZenohDeclaration<'a> = CodecZenohDeclarationIn<::sce_forge_runtime::codec::Lent<'a>>;

/// The value at a profile that holds its bytes and text.
#[allow(dead_code)]
pub type CodecZenohDeclarationOwned<S = ::sce_forge_runtime::codec::DefaultStorage> = CodecZenohDeclarationIn<S>;

impl<S: CodecZenohDeclarationStorage> Default for CodecZenohDeclarationIn<S> {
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
pub enum CodecZenohDeclarationVariantIn<S: CodecZenohDeclarationStorage> {
    CodecZenohDeclKexpr(CodecZenohDeclKexprOwned<S>),
    CodecZenohUndeclKexpr(CodecZenohUndeclKexpr),
    CodecZenohDeclSubscriber(CodecZenohDeclSubscriberOwned<S>),
    CodecZenohUndeclSubscriber(CodecZenohUndeclSubscriberOwned<S>),
    CodecZenohDeclQueryable(CodecZenohDeclQueryableOwned<S>),
    CodecZenohUndeclQueryable(CodecZenohUndeclQueryableOwned<S>),
    CodecZenohDeclToken(CodecZenohDeclTokenOwned<S>),
    CodecZenohUndeclToken(CodecZenohUndeclTokenOwned<S>),
    CodecZenohDeclFinal(CodecZenohDeclFinal),
    Default {
        tag: CodecZenohDeclarationUnknownTag,
        body: CodecZenohDeclFinal,
    },
}

#[allow(dead_code)]
pub type CodecZenohDeclarationVariant<'a> = CodecZenohDeclarationVariantIn<::sce_forge_runtime::codec::Lent<'a>>;

#[allow(dead_code)]
pub type CodecZenohDeclarationOwnedVariant<S = ::sce_forge_runtime::codec::DefaultStorage> = CodecZenohDeclarationVariantIn<S>;

impl<S: CodecZenohDeclarationStorage> Default for CodecZenohDeclarationVariantIn<S> {
    fn default() -> Self {
        // RFC variant-default-uniformity: pick the declared default
        // arm (`<sce:arm default="true"/>`) so a freshly-constructed
        // envelope round-trips byte-exactly through `encode() ->
        // decode()` — pairs with the inner codec's `<sce:flag value=>`
        // -baked `Default::default()` to close the dispatch loop.
        Self::CodecZenohDeclFinal(CodecZenohDeclFinal::default())
    }
}

// `CodecZenohDeclaration` is not a table of its value's layout (docs/adr/0180, D1):
// the number `header.N` is an input a held codec says, which no table derives, so every build reads and writes it by its printed body.

#[allow(dead_code)]
impl<S: CodecZenohDeclarationStorage> CodecZenohDeclarationIn<S> {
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
    pub fn decode<'f>(cursor: &mut SceCursor<'f>) -> Result<Self, CodecError> where S: CodecZenohDeclarationFrom<'f> {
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
    pub fn decode_into<'f>(cursor: &mut SceCursor<'f>, _out: &mut Self) -> Result<(), CodecError> where S: CodecZenohDeclarationFrom<'f> {
        cursor.read_frame(|cursor| Self::read_into(cursor, _out))
    }

    /// Read the frame through `cursor`, the frame's reader, into `_out`: every
    /// read total, each refusal recorded in the reader and the first of them
    /// the frame's verdict, which the reader says once the frame is read
    /// (docs/adr/0128). A codec that embeds or dispatches to this one reads it
    /// through its own reader, so one frame has one verdict, and through this
    /// one function, out of line where the set reads it from two sites or more
    /// so that no site holds a copy (docs/adr/0136, docs/adr/0137).
    pub fn read_into<'f>(cursor: &mut SceReader<'f>, _out: &mut Self) where S: CodecZenohDeclarationFrom<'f> {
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
            0u8 => {
                if !matches!(_out.body, CodecZenohDeclarationVariantIn::CodecZenohDeclKexpr(_)) {
                    _out.body = CodecZenohDeclarationVariantIn::CodecZenohDeclKexpr(CodecZenohDeclKexprOwned::<S>::default());
                }
                if let CodecZenohDeclarationVariantIn::CodecZenohDeclKexpr(_b) = &mut _out.body {
                    CodecZenohDeclKexprOwned::<S>::read_into(cursor, _b, (header >> 5) & 0x1);
                }
            }
            1u8 => {
                if !matches!(_out.body, CodecZenohDeclarationVariantIn::CodecZenohUndeclKexpr(_)) {
                    _out.body = CodecZenohDeclarationVariantIn::CodecZenohUndeclKexpr(CodecZenohUndeclKexpr::default());
                }
                if let CodecZenohDeclarationVariantIn::CodecZenohUndeclKexpr(_b) = &mut _out.body {
                    CodecZenohUndeclKexpr::read_into(cursor, _b);
                }
            }
            2u8 => {
                if !matches!(_out.body, CodecZenohDeclarationVariantIn::CodecZenohDeclSubscriber(_)) {
                    _out.body = CodecZenohDeclarationVariantIn::CodecZenohDeclSubscriber(CodecZenohDeclSubscriberOwned::<S>::default());
                }
                if let CodecZenohDeclarationVariantIn::CodecZenohDeclSubscriber(_b) = &mut _out.body {
                    CodecZenohDeclSubscriberOwned::<S>::read_into(cursor, _b, (header >> 5) & 0x1);
                }
            }
            3u8 => {
                if !matches!(_out.body, CodecZenohDeclarationVariantIn::CodecZenohUndeclSubscriber(_)) {
                    _out.body = CodecZenohDeclarationVariantIn::CodecZenohUndeclSubscriber(CodecZenohUndeclSubscriberOwned::<S>::default());
                }
                if let CodecZenohDeclarationVariantIn::CodecZenohUndeclSubscriber(_b) = &mut _out.body {
                    CodecZenohUndeclSubscriberOwned::<S>::read_into(cursor, _b, (header >> 7) & 0x1);
                }
            }
            4u8 => {
                if !matches!(_out.body, CodecZenohDeclarationVariantIn::CodecZenohDeclQueryable(_)) {
                    _out.body = CodecZenohDeclarationVariantIn::CodecZenohDeclQueryable(CodecZenohDeclQueryableOwned::<S>::default());
                }
                if let CodecZenohDeclarationVariantIn::CodecZenohDeclQueryable(_b) = &mut _out.body {
                    CodecZenohDeclQueryableOwned::<S>::read_into(cursor, _b, (header >> 5) & 0x1, (header >> 7) & 0x1);
                }
            }
            5u8 => {
                if !matches!(_out.body, CodecZenohDeclarationVariantIn::CodecZenohUndeclQueryable(_)) {
                    _out.body = CodecZenohDeclarationVariantIn::CodecZenohUndeclQueryable(CodecZenohUndeclQueryableOwned::<S>::default());
                }
                if let CodecZenohDeclarationVariantIn::CodecZenohUndeclQueryable(_b) = &mut _out.body {
                    CodecZenohUndeclQueryableOwned::<S>::read_into(cursor, _b, (header >> 7) & 0x1);
                }
            }
            6u8 => {
                if !matches!(_out.body, CodecZenohDeclarationVariantIn::CodecZenohDeclToken(_)) {
                    _out.body = CodecZenohDeclarationVariantIn::CodecZenohDeclToken(CodecZenohDeclTokenOwned::<S>::default());
                }
                if let CodecZenohDeclarationVariantIn::CodecZenohDeclToken(_b) = &mut _out.body {
                    CodecZenohDeclTokenOwned::<S>::read_into(cursor, _b, (header >> 5) & 0x1);
                }
            }
            7u8 => {
                if !matches!(_out.body, CodecZenohDeclarationVariantIn::CodecZenohUndeclToken(_)) {
                    _out.body = CodecZenohDeclarationVariantIn::CodecZenohUndeclToken(CodecZenohUndeclTokenOwned::<S>::default());
                }
                if let CodecZenohDeclarationVariantIn::CodecZenohUndeclToken(_b) = &mut _out.body {
                    CodecZenohUndeclTokenOwned::<S>::read_into(cursor, _b, (header >> 7) & 0x1);
                }
            }
            26u8 => {
                if !matches!(_out.body, CodecZenohDeclarationVariantIn::CodecZenohDeclFinal(_)) {
                    _out.body = CodecZenohDeclarationVariantIn::CodecZenohDeclFinal(CodecZenohDeclFinal::default());
                }
                if let CodecZenohDeclarationVariantIn::CodecZenohDeclFinal(_b) = &mut _out.body {
                    CodecZenohDeclFinal::read_into(cursor, _b);
                }
            }
            other => {
                if let CodecZenohDeclarationVariantIn::Default { tag, .. } = &mut _out.body {
                    *tag = CodecZenohDeclarationUnknownTag(other);
                } else {
                    _out.body = CodecZenohDeclarationVariantIn::Default {
                        tag: CodecZenohDeclarationUnknownTag(other),
                        body: CodecZenohDeclFinal::default(),
                    };
                }
                if let CodecZenohDeclarationVariantIn::Default { body: _b, .. } = &mut _out.body {
                    CodecZenohDeclFinal::read_into(cursor, _b);
                }
            }
        }
        _out.header = header;

    }

    /// [`Self::read_into`] of a value of its own: a list's entry, which the
    /// list then holds.
    pub fn read<'f>(cursor: &mut SceReader<'f>) -> Self where S: CodecZenohDeclarationFrom<'f> {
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

    /// The largest frame of this codec: no value encodes to more bytes.
    /// What `encode_to_vec` reserves, and the size of a caller-owned
    /// `SliceSink` that holds every frame.
    pub const MAX_ENCODED_BYTES: usize = 65569;

    /// Encode `self` into the caller-owned sink. Every value has a frame
    /// (docs/adr/0065), so the only error is the sink's own:
    /// `CodecError::BufferOverflow` from a bounded sink when the destination
    /// has insufficient remaining capacity, and none from a sink that cannot
    /// refuse (`VecSink`, `CountSink`).
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> where S: CodecZenohDeclarationWrite {
        CodecZenohDeclarationWire::encode_form(self, w)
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
        pub fn encode_to_vec(&self) -> Vec<u8> where S: CodecZenohDeclarationWrite {
            let mut _sce_v: Vec<u8> = Vec::with_capacity(Self::MAX_ENCODED_BYTES);
            let Ok(()) = self.encode(&mut VecSink::new(&mut _sce_v));
            _sce_v
        }
    }
}

/// The arm of `CodecZenohDeclaration`'s variant a value holds, each arm's body as the
/// source it says. The tag is not among them: `CodecZenohDeclaration` derives it from
/// the arm, as it derives a length, and a default arm presents the tag
/// it could not name.
// A default arm's tag is read by the codec that embeds this one and
// derives its own carrier bits from the arm, which not every build uses.
#[allow(dead_code)]
pub enum CodecZenohDeclarationVariantForm<'s, A0: ?Sized, A1: ?Sized, A2: ?Sized, A3: ?Sized, A4: ?Sized, A5: ?Sized, A6: ?Sized, A7: ?Sized, A8: ?Sized, D: ?Sized> {
    CodecZenohDeclKexpr(&'s A0),
    CodecZenohUndeclKexpr(&'s A1),
    CodecZenohDeclSubscriber(&'s A2),
    CodecZenohUndeclSubscriber(&'s A3),
    CodecZenohDeclQueryable(&'s A4),
    CodecZenohUndeclQueryable(&'s A5),
    CodecZenohDeclToken(&'s A6),
    CodecZenohUndeclToken(&'s A7),
    CodecZenohDeclFinal(&'s A8),
    Default { tag: CodecZenohDeclarationUnknownTag, body: &'s D },
}

impl<'s, A0: ?Sized, A1: ?Sized, A2: ?Sized, A3: ?Sized, A4: ?Sized, A5: ?Sized, A6: ?Sized, A7: ?Sized, A8: ?Sized, D: ?Sized> CodecZenohDeclarationVariantForm<'s, A0, A1, A2, A3, A4, A5, A6, A7, A8, D> {
    /// The tag of the arm this is: the value the document gives a known
    /// arm, and the tag a default arm holds. It is the tag the encode
    /// writes, or the one a caller hands the decode for a variant whose
    /// wire form carries none.
    pub fn tag(&self) -> u8 {
        match self {
            Self::CodecZenohDeclKexpr(_) => 0,
            Self::CodecZenohUndeclKexpr(_) => 1,
            Self::CodecZenohDeclSubscriber(_) => 2,
            Self::CodecZenohUndeclSubscriber(_) => 3,
            Self::CodecZenohDeclQueryable(_) => 4,
            Self::CodecZenohUndeclQueryable(_) => 5,
            Self::CodecZenohDeclToken(_) => 6,
            Self::CodecZenohUndeclToken(_) => 7,
            Self::CodecZenohDeclFinal(_) => 26,
            Self::Default { tag, .. } => tag.get(),
        }
    }
}

/// Flags of `CodecZenohDeclaration` a parent sets in place of the ones a value presents:
/// the end flag of a chain whose entries are `CodecZenohDeclaration`, which the chain
/// derives from where an entry stands.
#[doc(hidden)]
#[derive(Debug, Default, Clone, Copy)]
pub struct CodecZenohDeclarationOverrides {
    /// The `M` flag of `header`, when a parent sets it.
    pub header_m: Option<bool>,
}

#[allow(dead_code)]
impl CodecZenohDeclarationOverrides {
    /// Sets `M` of `header` and nothing else.
    #[allow(clippy::needless_update)]
    pub fn header_m(value: bool) -> Self {
        Self { header_m: Some(value), ..Self::default() }
    }
}

// ── Form (docs/adr/0180, D5) ─────────────────────────────────────────
/// What a form of `CodecZenohDeclaration` says beside the arm of its variant: its presented
/// fields, which the entry of an arm (`CodecZenohDeclarationWire::encode_{arm}`) reads
/// apart from the arm's body (docs/adr/0171).
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecZenohDeclarationSource`], by filling the
/// parts ([`CodecZenohDeclarationParts::of`]).
#[doc(hidden)]
pub trait CodecZenohDeclarationEnvelopeForm: ::sce_forge_runtime::__private::Form {
    /// The `header` field.
    fn header(&self) -> u8;
}

/// The forms of `CodecZenohDeclaration` its printed body writes: their fields
/// ([`CodecZenohDeclarationEnvelopeForm`]) and the arm of the variant each holds, written by the
/// form the build gives the codec.
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecZenohDeclarationSource`], by filling the
/// parts ([`CodecZenohDeclarationParts::of`]).
#[doc(hidden)]
pub trait CodecZenohDeclarationForm: CodecZenohDeclarationEnvelopeForm {
    /// The arm of the variant this value holds.
    fn body(&self) -> CodecZenohDeclarationVariantForm<'_, impl super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprForm, impl super::codec_zenoh_undecl_kexpr::CodecZenohUndeclKexprForm, impl super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberForm, impl super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberForm, impl super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableForm, impl super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableForm, impl super::codec_zenoh_decl_token::CodecZenohDeclTokenForm, impl super::codec_zenoh_undecl_token::CodecZenohUndeclTokenForm, impl super::codec_zenoh_decl_final::CodecZenohDeclFinalForm, impl super::codec_zenoh_decl_final::CodecZenohDeclFinalForm>;

    /// [`Self::write_form`] with the flags a parent sets in place of the
    /// ones the value holds.
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecZenohDeclarationOverrides) -> Result<(), K::Error>;

    /// Write the value into `w` by the form the build gives the codec: its
    /// printed body, or its table. A parent writes a value it holds
    /// through this, whatever form the value is in.
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        self.write_form_in(w, &CodecZenohDeclarationOverrides::default())
    }
}

impl<T: CodecZenohDeclarationEnvelopeForm + ?Sized> CodecZenohDeclarationEnvelopeForm for &T {
    fn header(&self) -> u8 {
        (**self).header()
    }
}

impl<T: CodecZenohDeclarationForm + ?Sized> CodecZenohDeclarationForm for &T {
    fn body(&self) -> CodecZenohDeclarationVariantForm<'_, impl super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprForm, impl super::codec_zenoh_undecl_kexpr::CodecZenohUndeclKexprForm, impl super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberForm, impl super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberForm, impl super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableForm, impl super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableForm, impl super::codec_zenoh_decl_token::CodecZenohDeclTokenForm, impl super::codec_zenoh_undecl_token::CodecZenohUndeclTokenForm, impl super::codec_zenoh_decl_final::CodecZenohDeclFinalForm, impl super::codec_zenoh_decl_final::CodecZenohDeclFinalForm> {
        (**self).body()
    }
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecZenohDeclarationOverrides) -> Result<(), K::Error> {
        (**self).write_form_in(w, over)
    }
}

// ── Source (ADR 0058) ────────────────────────────────────────────────
/// What a value of `CodecZenohDeclaration` says beside the arm of its variant: its presented
/// fields, each in the type its parts hold it in.
/// A consumer's type implements it, and its value reaches the encode through
/// the parts it fills ([`CodecZenohDeclarationParts::of`]), the one way in. A length, a count or
/// the flag a gated field is announced by is not among them; the encode
/// computes those from what is.
pub trait CodecZenohDeclarationEnvelopeSource {
    /// The `header` field.
    fn header(&self) -> u8;
}

/// What a value of `CodecZenohDeclaration` says: its presented fields ([`CodecZenohDeclarationEnvelopeSource`]) and
/// the arm of its variant it holds, as its parts hold it.
pub trait CodecZenohDeclarationSource: CodecZenohDeclarationEnvelopeSource {
    /// The arm of the variant this value holds.
    fn body(&self) -> CodecZenohDeclarationPartsBody<'_>;
}

/// The arm of `CodecZenohDeclaration`'s variant that [`CodecZenohDeclarationParts`] holds, its body in place.
// The arms hold bodies of different sizes in place, as the value's enum
// does, which a table reads by its layout.
#[allow(dead_code, clippy::large_enum_variant)]
#[repr(C, u8)]
#[derive(Debug, Clone)]
pub enum CodecZenohDeclarationPartsBody<'a> {
    CodecZenohDeclKexpr(super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprParts<'a>) = 0,
    CodecZenohUndeclKexpr(super::codec_zenoh_undecl_kexpr::CodecZenohUndeclKexprParts) = 1,
    CodecZenohDeclSubscriber(super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberParts<'a>) = 2,
    CodecZenohUndeclSubscriber(super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberParts<'a>) = 3,
    CodecZenohDeclQueryable(super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableParts<'a>) = 4,
    CodecZenohUndeclQueryable(super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableParts<'a>) = 5,
    CodecZenohDeclToken(super::codec_zenoh_decl_token::CodecZenohDeclTokenParts<'a>) = 6,
    CodecZenohUndeclToken(super::codec_zenoh_undecl_token::CodecZenohUndeclTokenParts<'a>) = 7,
    CodecZenohDeclFinal(super::codec_zenoh_decl_final::CodecZenohDeclFinalParts) = 8,
    /// The tag the grammar could not name, and the body it holds.
    Default { tag: CodecZenohDeclarationUnknownTag, body: super::codec_zenoh_decl_final::CodecZenohDeclFinalParts } = 9,
}

/// A value of `CodecZenohDeclaration` held in the types a caller already has, which the
/// encode alone reads (docs/adr/0180, D5): each list a slice of its
/// entries' parts within its bound, each body its own parts in place and
/// each byte string a run of slices. A consumer's value is read into it
/// by [`Self::of`], the one way it reaches the encode.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecZenohDeclarationParts<'a> {
    /// The `header` field.
    pub header: u8,
    /// The arm of the variant this value holds.
    pub body: CodecZenohDeclarationPartsBody<'a>,
}

/// The fields of [`CodecZenohDeclarationParts`] beside the arm of the variant, in the same
/// types: what the entry of an arm is handed with that arm's body
/// (docs/adr/0171).
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecZenohDeclarationEnvelopeParts {
    /// The `header` field.
    pub header: u8,
}

impl<'a> ::sce_forge_runtime::__private::Form for CodecZenohDeclarationParts<'a> {}

impl ::sce_forge_runtime::__private::Form for CodecZenohDeclarationEnvelopeParts {}

impl<'a> CodecZenohDeclarationEnvelopeForm for CodecZenohDeclarationParts<'a> {
    fn header(&self) -> u8 {
        self.header
    }
}

impl<'a> CodecZenohDeclarationForm for CodecZenohDeclarationParts<'a> {
    fn body(&self) -> CodecZenohDeclarationVariantForm<'_, impl super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprForm, impl super::codec_zenoh_undecl_kexpr::CodecZenohUndeclKexprForm, impl super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberForm, impl super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberForm, impl super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableForm, impl super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableForm, impl super::codec_zenoh_decl_token::CodecZenohDeclTokenForm, impl super::codec_zenoh_undecl_token::CodecZenohUndeclTokenForm, impl super::codec_zenoh_decl_final::CodecZenohDeclFinalForm, impl super::codec_zenoh_decl_final::CodecZenohDeclFinalForm> {
        match &self.body {
            CodecZenohDeclarationPartsBody::CodecZenohDeclKexpr(_b) => CodecZenohDeclarationVariantForm::CodecZenohDeclKexpr(_b),
            CodecZenohDeclarationPartsBody::CodecZenohUndeclKexpr(_b) => CodecZenohDeclarationVariantForm::CodecZenohUndeclKexpr(_b),
            CodecZenohDeclarationPartsBody::CodecZenohDeclSubscriber(_b) => CodecZenohDeclarationVariantForm::CodecZenohDeclSubscriber(_b),
            CodecZenohDeclarationPartsBody::CodecZenohUndeclSubscriber(_b) => CodecZenohDeclarationVariantForm::CodecZenohUndeclSubscriber(_b),
            CodecZenohDeclarationPartsBody::CodecZenohDeclQueryable(_b) => CodecZenohDeclarationVariantForm::CodecZenohDeclQueryable(_b),
            CodecZenohDeclarationPartsBody::CodecZenohUndeclQueryable(_b) => CodecZenohDeclarationVariantForm::CodecZenohUndeclQueryable(_b),
            CodecZenohDeclarationPartsBody::CodecZenohDeclToken(_b) => CodecZenohDeclarationVariantForm::CodecZenohDeclToken(_b),
            CodecZenohDeclarationPartsBody::CodecZenohUndeclToken(_b) => CodecZenohDeclarationVariantForm::CodecZenohUndeclToken(_b),
            CodecZenohDeclarationPartsBody::CodecZenohDeclFinal(_b) => CodecZenohDeclarationVariantForm::CodecZenohDeclFinal(_b),
            CodecZenohDeclarationPartsBody::Default { tag, body } => CodecZenohDeclarationVariantForm::Default { tag: *tag, body },
        }
    }
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecZenohDeclarationOverrides) -> Result<(), K::Error> {
        CodecZenohDeclarationWire::write_printed_in(self, w, over)
    }
}

impl CodecZenohDeclarationEnvelopeForm for CodecZenohDeclarationEnvelopeParts {
    fn header(&self) -> u8 {
        self.header
    }
}

#[allow(dead_code)]
impl<'a> CodecZenohDeclarationParts<'a> {
    /// The parts of what `src` says, each accessor of [`CodecZenohDeclarationSource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecZenohDeclarationSource + ?Sized>(src: &'a S) -> Self {
        Self {
            header: src.header(),
            body: src.body(),
        }
    }

    /// Encode the parts into the caller-owned sink: the bytes the codec's
    /// `encode` writes for the value they hold, by the form the build gives
    /// the codec.
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecZenohDeclarationWire::encode_form(self, w)
    }
}

#[allow(dead_code)]
impl CodecZenohDeclarationEnvelopeParts {
    /// The parts of what `src` says, each accessor of [`CodecZenohDeclarationEnvelopeSource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecZenohDeclarationEnvelopeSource + ?Sized>(src: &S) -> Self {
        Self {
            header: src.header(),
        }
    }
}

impl<S: CodecZenohDeclarationWrite> ::sce_forge_runtime::__private::Form for CodecZenohDeclarationOwned<S> {}

impl<S: CodecZenohDeclarationWrite> CodecZenohDeclarationEnvelopeForm for CodecZenohDeclarationOwned<S> {
    fn header(&self) -> u8 {
        self.header
    }
}

impl<S: CodecZenohDeclarationWrite> CodecZenohDeclarationForm for CodecZenohDeclarationOwned<S> {
    fn body(&self) -> CodecZenohDeclarationVariantForm<'_, impl super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprForm, impl super::codec_zenoh_undecl_kexpr::CodecZenohUndeclKexprForm, impl super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberForm, impl super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberForm, impl super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableForm, impl super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableForm, impl super::codec_zenoh_decl_token::CodecZenohDeclTokenForm, impl super::codec_zenoh_undecl_token::CodecZenohUndeclTokenForm, impl super::codec_zenoh_decl_final::CodecZenohDeclFinalForm, impl super::codec_zenoh_decl_final::CodecZenohDeclFinalForm> {
        match &self.body {
            CodecZenohDeclarationOwnedVariant::CodecZenohDeclKexpr(_b) => CodecZenohDeclarationVariantForm::CodecZenohDeclKexpr(_b),
            CodecZenohDeclarationOwnedVariant::CodecZenohUndeclKexpr(_b) => CodecZenohDeclarationVariantForm::CodecZenohUndeclKexpr(_b),
            CodecZenohDeclarationOwnedVariant::CodecZenohDeclSubscriber(_b) => CodecZenohDeclarationVariantForm::CodecZenohDeclSubscriber(_b),
            CodecZenohDeclarationOwnedVariant::CodecZenohUndeclSubscriber(_b) => CodecZenohDeclarationVariantForm::CodecZenohUndeclSubscriber(_b),
            CodecZenohDeclarationOwnedVariant::CodecZenohDeclQueryable(_b) => CodecZenohDeclarationVariantForm::CodecZenohDeclQueryable(_b),
            CodecZenohDeclarationOwnedVariant::CodecZenohUndeclQueryable(_b) => CodecZenohDeclarationVariantForm::CodecZenohUndeclQueryable(_b),
            CodecZenohDeclarationOwnedVariant::CodecZenohDeclToken(_b) => CodecZenohDeclarationVariantForm::CodecZenohDeclToken(_b),
            CodecZenohDeclarationOwnedVariant::CodecZenohUndeclToken(_b) => CodecZenohDeclarationVariantForm::CodecZenohUndeclToken(_b),
            CodecZenohDeclarationOwnedVariant::CodecZenohDeclFinal(_b) => CodecZenohDeclarationVariantForm::CodecZenohDeclFinal(_b),
            CodecZenohDeclarationOwnedVariant::Default { tag, body } => CodecZenohDeclarationVariantForm::Default { tag: *tag, body },
        }
    }
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecZenohDeclarationOverrides) -> Result<(), K::Error> {
        CodecZenohDeclarationWire::write_printed_in(self, w, over)
    }
}

impl<'a> ::sce_forge_runtime::__private::Form for CodecZenohDeclarationView<'a> {}

impl<'a> CodecZenohDeclarationEnvelopeForm for CodecZenohDeclarationView<'a> {
    fn header(&self) -> u8 {
        self.header
    }
}

impl<'a> CodecZenohDeclarationForm for CodecZenohDeclarationView<'a> {
    fn body(&self) -> CodecZenohDeclarationVariantForm<'_, impl super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprForm, impl super::codec_zenoh_undecl_kexpr::CodecZenohUndeclKexprForm, impl super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberForm, impl super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberForm, impl super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableForm, impl super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableForm, impl super::codec_zenoh_decl_token::CodecZenohDeclTokenForm, impl super::codec_zenoh_undecl_token::CodecZenohUndeclTokenForm, impl super::codec_zenoh_decl_final::CodecZenohDeclFinalForm, impl super::codec_zenoh_decl_final::CodecZenohDeclFinalForm> {
        match &self.body {
            CodecZenohDeclarationViewVariant::CodecZenohDeclKexpr(_b) => CodecZenohDeclarationVariantForm::CodecZenohDeclKexpr(_b),
            CodecZenohDeclarationViewVariant::CodecZenohUndeclKexpr(_b) => CodecZenohDeclarationVariantForm::CodecZenohUndeclKexpr(_b),
            CodecZenohDeclarationViewVariant::CodecZenohDeclSubscriber(_b) => CodecZenohDeclarationVariantForm::CodecZenohDeclSubscriber(_b),
            CodecZenohDeclarationViewVariant::CodecZenohUndeclSubscriber(_b) => CodecZenohDeclarationVariantForm::CodecZenohUndeclSubscriber(_b),
            CodecZenohDeclarationViewVariant::CodecZenohDeclQueryable(_b) => CodecZenohDeclarationVariantForm::CodecZenohDeclQueryable(_b),
            CodecZenohDeclarationViewVariant::CodecZenohUndeclQueryable(_b) => CodecZenohDeclarationVariantForm::CodecZenohUndeclQueryable(_b),
            CodecZenohDeclarationViewVariant::CodecZenohDeclToken(_b) => CodecZenohDeclarationVariantForm::CodecZenohDeclToken(_b),
            CodecZenohDeclarationViewVariant::CodecZenohUndeclToken(_b) => CodecZenohDeclarationVariantForm::CodecZenohUndeclToken(_b),
            CodecZenohDeclarationViewVariant::CodecZenohDeclFinal(_b) => CodecZenohDeclarationVariantForm::CodecZenohDeclFinal(_b),
            CodecZenohDeclarationViewVariant::Default { tag, body } => CodecZenohDeclarationVariantForm::Default { tag: *tag, body },
        }
    }
    #[inline]
    fn write_form_in<K: SceSink>(&self, w: &mut K, over: &CodecZenohDeclarationOverrides) -> Result<(), K::Error> {
        CodecZenohDeclarationWire::write_printed_in(self, w, over)
    }
}

/// The codec `CodecZenohDeclaration` itself: what writes a form of its value (its value,
/// its view or its parts, [`CodecZenohDeclarationParts`]), holding no value and naming no
/// storage profile. A parent and every form write through it, so a
/// profile that cannot hold some field is never asked for here
/// (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecZenohDeclarationWire;

#[allow(dead_code)]
impl CodecZenohDeclarationWire {
    /// Encode the value `src` holds into the caller-owned sink: the bytes
    /// `CodecZenohDeclaration::encode` writes for it. A length, a count or a gate flag is
    /// computed from what
    /// `src` holds. Every value `src` can hold has a frame, so the
    /// only error is the sink's (docs/adr/0065).
    pub fn encode_form<S: CodecZenohDeclarationForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed(src, w)
    }

    /// The tag of the arm `src` holds ([`CodecZenohDeclarationVariantForm::tag`]).
    pub fn tag_of<S: CodecZenohDeclarationForm + ?Sized>(src: &S) -> u8 {
        src.body().tag()
    }

    /// [`Self::encode_form`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_printed<S: CodecZenohDeclarationForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed_in(src, w, &CodecZenohDeclarationOverrides::default())
    }

    /// [`Self::write_printed`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_printed_in<S: CodecZenohDeclarationForm + ?Sized, K: SceSink>(src: &S, w: &mut K, over: &CodecZenohDeclarationOverrides) -> Result<(), K::Error> {
        let _d_header_mid: u8 = src.body().tag();
        let _o_d_header_n_arm: Option<usize> = match src.body() {
            CodecZenohDeclarationVariantForm::CodecZenohDeclKexpr(_b) => Some(usize::from(super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprWire::input_n(_b))),
            CodecZenohDeclarationVariantForm::CodecZenohDeclSubscriber(_b) => Some(usize::from(super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberWire::input_n(_b))),
            CodecZenohDeclarationVariantForm::CodecZenohDeclQueryable(_b) => Some(usize::from(super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableWire::input_n(_b))),
            CodecZenohDeclarationVariantForm::CodecZenohDeclToken(_b) => Some(usize::from(super::codec_zenoh_decl_token::CodecZenohDeclTokenWire::input_n(_b))),
            _ => None,
        };
        let _f_d_header_n: Option<usize> = if _o_d_header_n_arm.is_some() { Some(_o_d_header_n_arm.unwrap_or(0)) } else { None };
        let _o_d_header_z_arm: Option<usize> = match src.body() {
            CodecZenohDeclarationVariantForm::CodecZenohUndeclSubscriber(_b) => Some(usize::from(super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberWire::input_z(_b))),
            CodecZenohDeclarationVariantForm::CodecZenohDeclQueryable(_b) => Some(usize::from(super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableWire::input_z(_b))),
            CodecZenohDeclarationVariantForm::CodecZenohUndeclQueryable(_b) => Some(usize::from(super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableWire::input_z(_b))),
            CodecZenohDeclarationVariantForm::CodecZenohUndeclToken(_b) => Some(usize::from(super::codec_zenoh_undecl_token::CodecZenohUndeclTokenWire::input_z(_b))),
            _ => None,
        };
        let _f_d_header_z: Option<usize> = if _o_d_header_z_arm.is_some() { Some(_o_d_header_z_arm.unwrap_or(0)) } else { None };
        let mut _c_header: u8 = (src.header() & !0x1F) | _d_header_mid;
        if let Some(_n) = _f_d_header_n {
            _c_header = (_c_header & !0x20) | ((_n as u8) << 5);
        }
        if let Some(_n) = _f_d_header_z {
            _c_header = (_c_header & !0x80) | ((_n as u8) << 7);
        }
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x40) | (u8::from(_o) << 6);
        }
        w.write_u8(_c_header)?;
        match src.body() {
            CodecZenohDeclarationVariantForm::CodecZenohDeclKexpr(_b) => super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprForm::write_form(_b, w)?,
            CodecZenohDeclarationVariantForm::CodecZenohUndeclKexpr(_b) => super::codec_zenoh_undecl_kexpr::CodecZenohUndeclKexprForm::write_form(_b, w)?,
            CodecZenohDeclarationVariantForm::CodecZenohDeclSubscriber(_b) => super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberForm::write_form(_b, w)?,
            CodecZenohDeclarationVariantForm::CodecZenohUndeclSubscriber(_b) => super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberForm::write_form(_b, w)?,
            CodecZenohDeclarationVariantForm::CodecZenohDeclQueryable(_b) => super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableForm::write_form(_b, w)?,
            CodecZenohDeclarationVariantForm::CodecZenohUndeclQueryable(_b) => super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableForm::write_form(_b, w)?,
            CodecZenohDeclarationVariantForm::CodecZenohDeclToken(_b) => super::codec_zenoh_decl_token::CodecZenohDeclTokenForm::write_form(_b, w)?,
            CodecZenohDeclarationVariantForm::CodecZenohUndeclToken(_b) => super::codec_zenoh_undecl_token::CodecZenohUndeclTokenForm::write_form(_b, w)?,
            CodecZenohDeclarationVariantForm::CodecZenohDeclFinal(_b) => super::codec_zenoh_decl_final::CodecZenohDeclFinalForm::write_form(_b, w)?,
            CodecZenohDeclarationVariantForm::Default { body: _b, .. } => super::codec_zenoh_decl_final::CodecZenohDeclFinalForm::write_form(_b, w)?,
        }
        Ok(())
    }

    /// The bytes [`Self::encode_form`] writes for `src`, found without
    /// writing them: the sum of the widths of its fields, each codec it
    /// holds by its own `size_of` (docs/adr/0200).
    #[inline]
    pub fn size_of<S: CodecZenohDeclarationForm + ?Sized>(src: &S) -> usize {
        Self::size_of_in(src, &CodecZenohDeclarationOverrides::default())
    }

    /// [`Self::size_of`] with the flags a parent sets in place of the
    /// ones `src` holds, the size of `write_printed_in`.
    #[allow(unused_variables, unused_assignments)]
    pub fn size_of_in<S: CodecZenohDeclarationForm + ?Sized>(src: &S, over: &CodecZenohDeclarationOverrides) -> usize {
        let mut _n: usize = 0;
        let _d_header_mid: u8 = src.body().tag();
        let _o_d_header_n_arm: Option<usize> = match src.body() {
            CodecZenohDeclarationVariantForm::CodecZenohDeclKexpr(_b) => Some(usize::from(super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprWire::input_n(_b))),
            CodecZenohDeclarationVariantForm::CodecZenohDeclSubscriber(_b) => Some(usize::from(super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberWire::input_n(_b))),
            CodecZenohDeclarationVariantForm::CodecZenohDeclQueryable(_b) => Some(usize::from(super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableWire::input_n(_b))),
            CodecZenohDeclarationVariantForm::CodecZenohDeclToken(_b) => Some(usize::from(super::codec_zenoh_decl_token::CodecZenohDeclTokenWire::input_n(_b))),
            _ => None,
        };
        let _f_d_header_n: Option<usize> = if _o_d_header_n_arm.is_some() { Some(_o_d_header_n_arm.unwrap_or(0)) } else { None };
        let _o_d_header_z_arm: Option<usize> = match src.body() {
            CodecZenohDeclarationVariantForm::CodecZenohUndeclSubscriber(_b) => Some(usize::from(super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberWire::input_z(_b))),
            CodecZenohDeclarationVariantForm::CodecZenohDeclQueryable(_b) => Some(usize::from(super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableWire::input_z(_b))),
            CodecZenohDeclarationVariantForm::CodecZenohUndeclQueryable(_b) => Some(usize::from(super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableWire::input_z(_b))),
            CodecZenohDeclarationVariantForm::CodecZenohUndeclToken(_b) => Some(usize::from(super::codec_zenoh_undecl_token::CodecZenohUndeclTokenWire::input_z(_b))),
            _ => None,
        };
        let _f_d_header_z: Option<usize> = if _o_d_header_z_arm.is_some() { Some(_o_d_header_z_arm.unwrap_or(0)) } else { None };
        let mut _c_header: u8 = (src.header() & !0x1F) | _d_header_mid;
        if let Some(_n) = _f_d_header_n {
            _c_header = (_c_header & !0x20) | ((_n as u8) << 5);
        }
        if let Some(_n) = _f_d_header_z {
            _c_header = (_c_header & !0x80) | ((_n as u8) << 7);
        }
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x40) | (u8::from(_o) << 6);
        }
        _n += 1;
        _n += match src.body() {
            CodecZenohDeclarationVariantForm::CodecZenohDeclKexpr(_b) => super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprWire::size_of(_b),
            CodecZenohDeclarationVariantForm::CodecZenohUndeclKexpr(_b) => super::codec_zenoh_undecl_kexpr::CodecZenohUndeclKexprWire::size_of(_b),
            CodecZenohDeclarationVariantForm::CodecZenohDeclSubscriber(_b) => super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberWire::size_of(_b),
            CodecZenohDeclarationVariantForm::CodecZenohUndeclSubscriber(_b) => super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberWire::size_of(_b),
            CodecZenohDeclarationVariantForm::CodecZenohDeclQueryable(_b) => super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableWire::size_of(_b),
            CodecZenohDeclarationVariantForm::CodecZenohUndeclQueryable(_b) => super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableWire::size_of(_b),
            CodecZenohDeclarationVariantForm::CodecZenohDeclToken(_b) => super::codec_zenoh_decl_token::CodecZenohDeclTokenWire::size_of(_b),
            CodecZenohDeclarationVariantForm::CodecZenohUndeclToken(_b) => super::codec_zenoh_undecl_token::CodecZenohUndeclTokenWire::size_of(_b),
            CodecZenohDeclarationVariantForm::CodecZenohDeclFinal(_b) => super::codec_zenoh_decl_final::CodecZenohDeclFinalWire::size_of(_b),
            CodecZenohDeclarationVariantForm::Default { body: _b, .. } => super::codec_zenoh_decl_final::CodecZenohDeclFinalWire::size_of(_b),
        };
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecZenohDeclarationPartsBody::CodecZenohDeclKexpr`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_decl_kexpr<K: SceSink>(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_decl_kexpr(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_decl_kexpr`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_decl_kexpr<K: SceSink>(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_decl_kexpr_in(src, body, w, &CodecZenohDeclarationOverrides::default())
    }

    /// [`Self::write_codec_zenoh_decl_kexpr`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_zenoh_decl_kexpr_in<K: SceSink>(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprParts<'_>, w: &mut K, over: &CodecZenohDeclarationOverrides) -> Result<(), K::Error> {
        let _d_header_mid: u8 = 0;
        let _n_d_header_n_arm: usize = usize::from(super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprWire::input_n(body));
        let _v_header_n: u8 = _n_d_header_n_arm as u8;
        let mut _c_header: u8 = (((src.header() & !0x1F) | _d_header_mid) & !0x20) | (_v_header_n << 5);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x40) | (u8::from(_o) << 6);
        }
        w.write_u8(_c_header)?;
        super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_decl_kexpr`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_decl_kexpr(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprParts<'_>) -> usize {
        let over = &CodecZenohDeclarationOverrides::default();
        let mut _n: usize = 0;
        let _d_header_mid: u8 = 0;
        let _n_d_header_n_arm: usize = usize::from(super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprWire::input_n(body));
        let _v_header_n: u8 = _n_d_header_n_arm as u8;
        let mut _c_header: u8 = (((src.header() & !0x1F) | _d_header_mid) & !0x20) | (_v_header_n << 5);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x40) | (u8::from(_o) << 6);
        }
        _n += 1;
        _n += super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecZenohDeclarationPartsBody::CodecZenohUndeclKexpr`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_undecl_kexpr<K: SceSink>(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_undecl_kexpr::CodecZenohUndeclKexprParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_undecl_kexpr(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_undecl_kexpr`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_undecl_kexpr<K: SceSink>(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_undecl_kexpr::CodecZenohUndeclKexprParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_undecl_kexpr_in(src, body, w, &CodecZenohDeclarationOverrides::default())
    }

    /// [`Self::write_codec_zenoh_undecl_kexpr`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_zenoh_undecl_kexpr_in<K: SceSink>(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_undecl_kexpr::CodecZenohUndeclKexprParts, w: &mut K, over: &CodecZenohDeclarationOverrides) -> Result<(), K::Error> {
        let _d_header_mid: u8 = 1;
        let mut _c_header: u8 = (src.header() & !0x1F) | _d_header_mid;
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x40) | (u8::from(_o) << 6);
        }
        w.write_u8(_c_header)?;
        super::codec_zenoh_undecl_kexpr::CodecZenohUndeclKexprForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_undecl_kexpr`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_undecl_kexpr(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_undecl_kexpr::CodecZenohUndeclKexprParts) -> usize {
        let over = &CodecZenohDeclarationOverrides::default();
        let mut _n: usize = 0;
        let _d_header_mid: u8 = 1;
        let mut _c_header: u8 = (src.header() & !0x1F) | _d_header_mid;
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x40) | (u8::from(_o) << 6);
        }
        _n += 1;
        _n += super::codec_zenoh_undecl_kexpr::CodecZenohUndeclKexprWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecZenohDeclarationPartsBody::CodecZenohDeclSubscriber`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_decl_subscriber<K: SceSink>(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_decl_subscriber(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_decl_subscriber`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_decl_subscriber<K: SceSink>(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_decl_subscriber_in(src, body, w, &CodecZenohDeclarationOverrides::default())
    }

    /// [`Self::write_codec_zenoh_decl_subscriber`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_zenoh_decl_subscriber_in<K: SceSink>(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberParts<'_>, w: &mut K, over: &CodecZenohDeclarationOverrides) -> Result<(), K::Error> {
        let _d_header_mid: u8 = 2;
        let _n_d_header_n_arm: usize = usize::from(super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberWire::input_n(body));
        let _v_header_n: u8 = _n_d_header_n_arm as u8;
        let mut _c_header: u8 = (((src.header() & !0x1F) | _d_header_mid) & !0x20) | (_v_header_n << 5);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x40) | (u8::from(_o) << 6);
        }
        w.write_u8(_c_header)?;
        super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_decl_subscriber`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_decl_subscriber(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberParts<'_>) -> usize {
        let over = &CodecZenohDeclarationOverrides::default();
        let mut _n: usize = 0;
        let _d_header_mid: u8 = 2;
        let _n_d_header_n_arm: usize = usize::from(super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberWire::input_n(body));
        let _v_header_n: u8 = _n_d_header_n_arm as u8;
        let mut _c_header: u8 = (((src.header() & !0x1F) | _d_header_mid) & !0x20) | (_v_header_n << 5);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x40) | (u8::from(_o) << 6);
        }
        _n += 1;
        _n += super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecZenohDeclarationPartsBody::CodecZenohUndeclSubscriber`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_undecl_subscriber<K: SceSink>(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_undecl_subscriber(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_undecl_subscriber`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_undecl_subscriber<K: SceSink>(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_undecl_subscriber_in(src, body, w, &CodecZenohDeclarationOverrides::default())
    }

    /// [`Self::write_codec_zenoh_undecl_subscriber`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_zenoh_undecl_subscriber_in<K: SceSink>(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberParts<'_>, w: &mut K, over: &CodecZenohDeclarationOverrides) -> Result<(), K::Error> {
        let _d_header_mid: u8 = 3;
        let _n_d_header_z_arm: usize = usize::from(super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberWire::input_z(body));
        let _v_header_z: u8 = _n_d_header_z_arm as u8;
        let mut _c_header: u8 = (((src.header() & !0x1F) | _d_header_mid) & !0x80) | (_v_header_z << 7);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x40) | (u8::from(_o) << 6);
        }
        w.write_u8(_c_header)?;
        super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_undecl_subscriber`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_undecl_subscriber(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberParts<'_>) -> usize {
        let over = &CodecZenohDeclarationOverrides::default();
        let mut _n: usize = 0;
        let _d_header_mid: u8 = 3;
        let _n_d_header_z_arm: usize = usize::from(super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberWire::input_z(body));
        let _v_header_z: u8 = _n_d_header_z_arm as u8;
        let mut _c_header: u8 = (((src.header() & !0x1F) | _d_header_mid) & !0x80) | (_v_header_z << 7);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x40) | (u8::from(_o) << 6);
        }
        _n += 1;
        _n += super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecZenohDeclarationPartsBody::CodecZenohDeclQueryable`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_decl_queryable<K: SceSink>(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_decl_queryable(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_decl_queryable`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_decl_queryable<K: SceSink>(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_decl_queryable_in(src, body, w, &CodecZenohDeclarationOverrides::default())
    }

    /// [`Self::write_codec_zenoh_decl_queryable`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_zenoh_decl_queryable_in<K: SceSink>(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableParts<'_>, w: &mut K, over: &CodecZenohDeclarationOverrides) -> Result<(), K::Error> {
        let _d_header_mid: u8 = 4;
        let _n_d_header_n_arm: usize = usize::from(super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableWire::input_n(body));
        let _n_d_header_z_arm: usize = usize::from(super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableWire::input_z(body));
        let _v_header_n: u8 = _n_d_header_n_arm as u8;
        let _v_header_z: u8 = _n_d_header_z_arm as u8;
        let mut _c_header: u8 = (((((src.header() & !0x1F) | _d_header_mid) & !0x20) | (_v_header_n << 5)) & !0x80) | (_v_header_z << 7);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x40) | (u8::from(_o) << 6);
        }
        w.write_u8(_c_header)?;
        super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_decl_queryable`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_decl_queryable(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableParts<'_>) -> usize {
        let over = &CodecZenohDeclarationOverrides::default();
        let mut _n: usize = 0;
        let _d_header_mid: u8 = 4;
        let _n_d_header_n_arm: usize = usize::from(super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableWire::input_n(body));
        let _n_d_header_z_arm: usize = usize::from(super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableWire::input_z(body));
        let _v_header_n: u8 = _n_d_header_n_arm as u8;
        let _v_header_z: u8 = _n_d_header_z_arm as u8;
        let mut _c_header: u8 = (((((src.header() & !0x1F) | _d_header_mid) & !0x20) | (_v_header_n << 5)) & !0x80) | (_v_header_z << 7);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x40) | (u8::from(_o) << 6);
        }
        _n += 1;
        _n += super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecZenohDeclarationPartsBody::CodecZenohUndeclQueryable`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_undecl_queryable<K: SceSink>(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_undecl_queryable(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_undecl_queryable`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_undecl_queryable<K: SceSink>(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_undecl_queryable_in(src, body, w, &CodecZenohDeclarationOverrides::default())
    }

    /// [`Self::write_codec_zenoh_undecl_queryable`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_zenoh_undecl_queryable_in<K: SceSink>(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableParts<'_>, w: &mut K, over: &CodecZenohDeclarationOverrides) -> Result<(), K::Error> {
        let _d_header_mid: u8 = 5;
        let _n_d_header_z_arm: usize = usize::from(super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableWire::input_z(body));
        let _v_header_z: u8 = _n_d_header_z_arm as u8;
        let mut _c_header: u8 = (((src.header() & !0x1F) | _d_header_mid) & !0x80) | (_v_header_z << 7);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x40) | (u8::from(_o) << 6);
        }
        w.write_u8(_c_header)?;
        super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_undecl_queryable`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_undecl_queryable(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableParts<'_>) -> usize {
        let over = &CodecZenohDeclarationOverrides::default();
        let mut _n: usize = 0;
        let _d_header_mid: u8 = 5;
        let _n_d_header_z_arm: usize = usize::from(super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableWire::input_z(body));
        let _v_header_z: u8 = _n_d_header_z_arm as u8;
        let mut _c_header: u8 = (((src.header() & !0x1F) | _d_header_mid) & !0x80) | (_v_header_z << 7);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x40) | (u8::from(_o) << 6);
        }
        _n += 1;
        _n += super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecZenohDeclarationPartsBody::CodecZenohDeclToken`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_decl_token<K: SceSink>(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_decl_token::CodecZenohDeclTokenParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_decl_token(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_decl_token`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_decl_token<K: SceSink>(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_decl_token::CodecZenohDeclTokenParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_decl_token_in(src, body, w, &CodecZenohDeclarationOverrides::default())
    }

    /// [`Self::write_codec_zenoh_decl_token`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_zenoh_decl_token_in<K: SceSink>(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_decl_token::CodecZenohDeclTokenParts<'_>, w: &mut K, over: &CodecZenohDeclarationOverrides) -> Result<(), K::Error> {
        let _d_header_mid: u8 = 6;
        let _n_d_header_n_arm: usize = usize::from(super::codec_zenoh_decl_token::CodecZenohDeclTokenWire::input_n(body));
        let _v_header_n: u8 = _n_d_header_n_arm as u8;
        let mut _c_header: u8 = (((src.header() & !0x1F) | _d_header_mid) & !0x20) | (_v_header_n << 5);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x40) | (u8::from(_o) << 6);
        }
        w.write_u8(_c_header)?;
        super::codec_zenoh_decl_token::CodecZenohDeclTokenForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_decl_token`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_decl_token(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_decl_token::CodecZenohDeclTokenParts<'_>) -> usize {
        let over = &CodecZenohDeclarationOverrides::default();
        let mut _n: usize = 0;
        let _d_header_mid: u8 = 6;
        let _n_d_header_n_arm: usize = usize::from(super::codec_zenoh_decl_token::CodecZenohDeclTokenWire::input_n(body));
        let _v_header_n: u8 = _n_d_header_n_arm as u8;
        let mut _c_header: u8 = (((src.header() & !0x1F) | _d_header_mid) & !0x20) | (_v_header_n << 5);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x40) | (u8::from(_o) << 6);
        }
        _n += 1;
        _n += super::codec_zenoh_decl_token::CodecZenohDeclTokenWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecZenohDeclarationPartsBody::CodecZenohUndeclToken`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_undecl_token<K: SceSink>(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_undecl_token::CodecZenohUndeclTokenParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_undecl_token(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_undecl_token`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_undecl_token<K: SceSink>(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_undecl_token::CodecZenohUndeclTokenParts<'_>, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_undecl_token_in(src, body, w, &CodecZenohDeclarationOverrides::default())
    }

    /// [`Self::write_codec_zenoh_undecl_token`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_zenoh_undecl_token_in<K: SceSink>(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_undecl_token::CodecZenohUndeclTokenParts<'_>, w: &mut K, over: &CodecZenohDeclarationOverrides) -> Result<(), K::Error> {
        let _d_header_mid: u8 = 7;
        let _n_d_header_z_arm: usize = usize::from(super::codec_zenoh_undecl_token::CodecZenohUndeclTokenWire::input_z(body));
        let _v_header_z: u8 = _n_d_header_z_arm as u8;
        let mut _c_header: u8 = (((src.header() & !0x1F) | _d_header_mid) & !0x80) | (_v_header_z << 7);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x40) | (u8::from(_o) << 6);
        }
        w.write_u8(_c_header)?;
        super::codec_zenoh_undecl_token::CodecZenohUndeclTokenForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_undecl_token`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_undecl_token(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_undecl_token::CodecZenohUndeclTokenParts<'_>) -> usize {
        let over = &CodecZenohDeclarationOverrides::default();
        let mut _n: usize = 0;
        let _d_header_mid: u8 = 7;
        let _n_d_header_z_arm: usize = usize::from(super::codec_zenoh_undecl_token::CodecZenohUndeclTokenWire::input_z(body));
        let _v_header_z: u8 = _n_d_header_z_arm as u8;
        let mut _c_header: u8 = (((src.header() & !0x1F) | _d_header_mid) & !0x80) | (_v_header_z << 7);
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x40) | (u8::from(_o) << 6);
        }
        _n += 1;
        _n += super::codec_zenoh_undecl_token::CodecZenohUndeclTokenWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the arm `CodecZenohDeclarationPartsBody::CodecZenohDeclFinal`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_codec_zenoh_decl_final<K: SceSink>(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_decl_final::CodecZenohDeclFinalParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_decl_final(src, body, w)
    }

    /// [`Self::encode_codec_zenoh_decl_final`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_codec_zenoh_decl_final<K: SceSink>(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_decl_final::CodecZenohDeclFinalParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_codec_zenoh_decl_final_in(src, body, w, &CodecZenohDeclarationOverrides::default())
    }

    /// [`Self::write_codec_zenoh_decl_final`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_codec_zenoh_decl_final_in<K: SceSink>(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_decl_final::CodecZenohDeclFinalParts, w: &mut K, over: &CodecZenohDeclarationOverrides) -> Result<(), K::Error> {
        let _d_header_mid: u8 = 26;
        let mut _c_header: u8 = (src.header() & !0x1F) | _d_header_mid;
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x40) | (u8::from(_o) << 6);
        }
        w.write_u8(_c_header)?;
        super::codec_zenoh_decl_final::CodecZenohDeclFinalForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_codec_zenoh_decl_final`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_codec_zenoh_decl_final(src: &CodecZenohDeclarationEnvelopeParts, body: &super::codec_zenoh_decl_final::CodecZenohDeclFinalParts) -> usize {
        let over = &CodecZenohDeclarationOverrides::default();
        let mut _n: usize = 0;
        let _d_header_mid: u8 = 26;
        let mut _c_header: u8 = (src.header() & !0x1F) | _d_header_mid;
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x40) | (u8::from(_o) << 6);
        }
        _n += 1;
        _n += super::codec_zenoh_decl_final::CodecZenohDeclFinalWire::size_of(body);
        _n
    }

    /// Encode the fields `src` holds beside the arm and `body`, the body of
    /// the default arm, whose tag is `tag`, into the caller-owned sink: the bytes
    /// [`Self::encode_form`] writes for a value that holds that arm,
    /// written by this arm's entry, which reaches no other arm's codec
    /// (docs/adr/0171).
    pub fn encode_default<K: SceSink>(src: &CodecZenohDeclarationEnvelopeParts, tag: CodecZenohDeclarationUnknownTag, body: &super::codec_zenoh_decl_final::CodecZenohDeclFinalParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_default(src, tag, body, w)
    }

    /// [`Self::encode_default`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_default<K: SceSink>(src: &CodecZenohDeclarationEnvelopeParts, tag: CodecZenohDeclarationUnknownTag, body: &super::codec_zenoh_decl_final::CodecZenohDeclFinalParts, w: &mut K) -> Result<(), K::Error> {
        Self::write_default_in(src, tag, body, w, &CodecZenohDeclarationOverrides::default())
    }

    /// [`Self::write_default`] with the flags a parent sets in place of the
    /// ones `src` holds.
    #[doc(hidden)]
    pub fn write_default_in<K: SceSink>(src: &CodecZenohDeclarationEnvelopeParts, tag: CodecZenohDeclarationUnknownTag, body: &super::codec_zenoh_decl_final::CodecZenohDeclFinalParts, w: &mut K, over: &CodecZenohDeclarationOverrides) -> Result<(), K::Error> {
        let _d_header_mid: u8 = tag.get();
        let mut _c_header: u8 = (src.header() & !0x1F) | _d_header_mid;
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x40) | (u8::from(_o) << 6);
        }
        w.write_u8(_c_header)?;
        super::codec_zenoh_decl_final::CodecZenohDeclFinalForm::write_form(body, w)?;
        Ok(())
    }

    /// The bytes [`Self::write_default`] writes for `src` and `body`,
    /// found without writing them: the sum of their widths
    /// (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    #[doc(hidden)]
    pub fn count_default(src: &CodecZenohDeclarationEnvelopeParts, tag: CodecZenohDeclarationUnknownTag, body: &super::codec_zenoh_decl_final::CodecZenohDeclFinalParts) -> usize {
        let over = &CodecZenohDeclarationOverrides::default();
        let mut _n: usize = 0;
        let _d_header_mid: u8 = tag.get();
        let mut _c_header: u8 = (src.header() & !0x1F) | _d_header_mid;
        if let Some(_o) = over.header_m {
            _c_header = (_c_header & !0x40) | (u8::from(_o) << 6);
        }
        _n += 1;
        _n += super::codec_zenoh_decl_final::CodecZenohDeclFinalWire::size_of(body);
        _n
    }
}

impl<S: CodecZenohDeclarationForm + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S> for CodecZenohDeclarationWire {
    type Error<E> = E;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> where CodecError: From<K::Error> {
        <S as CodecZenohDeclarationForm>::write_form(src, w)
    }

    #[inline]
    fn size(src: &S) -> Result<usize, Self::Error<::core::convert::Infallible>> {
        Ok(Self::size_of(src))
    }
}

#[allow(dead_code)]
impl CodecZenohDeclarationWire {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: CodecZenohDeclarationForm + ?Sized>(src: &S) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: CodecZenohDeclarationForm + ?Sized>(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        <S as CodecZenohDeclarationForm>::write_form(src, &mut sink)?;
        Ok(sink.position())
    }
}


// ── View (ADR 0049) ──────────────────────────────────────────────────
/// What a read of `CodecZenohDeclarationView` asks of the hook it shows each chain entry to
/// (docs/adr/0171): a `ChainHook` of the entry of every chain the read reaches, this
/// codec's and those of every codec it reads. Every type that is all of them is one,
/// `()` among them. The view's table shows each entry it reads to the `ChainHook` of
/// the entry's type, which the trait answers (docs/adr/0180, D4).
#[allow(dead_code)]
pub trait CodecZenohDeclarationHook<'f>: super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprHook<'f> + super::codec_zenoh_undecl_kexpr::CodecZenohUndeclKexprHook<'f> + super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberHook<'f> + super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberHook<'f> + super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableHook<'f> + super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableHook<'f> + super::codec_zenoh_decl_token::CodecZenohDeclTokenHook<'f> + super::codec_zenoh_undecl_token::CodecZenohUndeclTokenHook<'f> + super::codec_zenoh_decl_final::CodecZenohDeclFinalHook<'f> {
    /// Whether the `ChainHook` of the type of `entry`, an entry the view's table
    /// reads, judges the entries of a chain by what it admits; `None` for an entry
    /// of a type no chain the read reaches holds.
    #[doc(hidden)]
    fn table_admits(&self, entry: &'static ::sce_forge_runtime::table::TableKey) -> Option<bool> {
        if let Some(admits) = <Self as super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprHook<'f>>::table_admits(self, entry) {
            return Some(admits);
        }
        if let Some(admits) = <Self as super::codec_zenoh_undecl_kexpr::CodecZenohUndeclKexprHook<'f>>::table_admits(self, entry) {
            return Some(admits);
        }
        if let Some(admits) = <Self as super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberHook<'f>>::table_admits(self, entry) {
            return Some(admits);
        }
        if let Some(admits) = <Self as super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberHook<'f>>::table_admits(self, entry) {
            return Some(admits);
        }
        if let Some(admits) = <Self as super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableHook<'f>>::table_admits(self, entry) {
            return Some(admits);
        }
        if let Some(admits) = <Self as super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableHook<'f>>::table_admits(self, entry) {
            return Some(admits);
        }
        if let Some(admits) = <Self as super::codec_zenoh_decl_token::CodecZenohDeclTokenHook<'f>>::table_admits(self, entry) {
            return Some(admits);
        }
        if let Some(admits) = <Self as super::codec_zenoh_undecl_token::CodecZenohUndeclTokenHook<'f>>::table_admits(self, entry) {
            return Some(admits);
        }
        if let Some(admits) = <Self as super::codec_zenoh_decl_final::CodecZenohDeclFinalHook<'f>>::table_admits(self, entry) {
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
        if let Some(shown) = <Self as super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprHook<'f>>::show_table_entry(self, site, bytes, entry) {
            return Some(shown);
        }
        if let Some(shown) = <Self as super::codec_zenoh_undecl_kexpr::CodecZenohUndeclKexprHook<'f>>::show_table_entry(self, site, bytes, entry) {
            return Some(shown);
        }
        if let Some(shown) = <Self as super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberHook<'f>>::show_table_entry(self, site, bytes, entry) {
            return Some(shown);
        }
        if let Some(shown) = <Self as super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberHook<'f>>::show_table_entry(self, site, bytes, entry) {
            return Some(shown);
        }
        if let Some(shown) = <Self as super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableHook<'f>>::show_table_entry(self, site, bytes, entry) {
            return Some(shown);
        }
        if let Some(shown) = <Self as super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableHook<'f>>::show_table_entry(self, site, bytes, entry) {
            return Some(shown);
        }
        if let Some(shown) = <Self as super::codec_zenoh_decl_token::CodecZenohDeclTokenHook<'f>>::show_table_entry(self, site, bytes, entry) {
            return Some(shown);
        }
        if let Some(shown) = <Self as super::codec_zenoh_undecl_token::CodecZenohUndeclTokenHook<'f>>::show_table_entry(self, site, bytes, entry) {
            return Some(shown);
        }
        if let Some(shown) = <Self as super::codec_zenoh_decl_final::CodecZenohDeclFinalHook<'f>>::show_table_entry(self, site, bytes, entry) {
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
        if let Some(set) = <Self as super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprHook<'f>>::table_admission(self, entry, site) {
            return Some(set);
        }
        if let Some(set) = <Self as super::codec_zenoh_undecl_kexpr::CodecZenohUndeclKexprHook<'f>>::table_admission(self, entry, site) {
            return Some(set);
        }
        if let Some(set) = <Self as super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberHook<'f>>::table_admission(self, entry, site) {
            return Some(set);
        }
        if let Some(set) = <Self as super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberHook<'f>>::table_admission(self, entry, site) {
            return Some(set);
        }
        if let Some(set) = <Self as super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableHook<'f>>::table_admission(self, entry, site) {
            return Some(set);
        }
        if let Some(set) = <Self as super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableHook<'f>>::table_admission(self, entry, site) {
            return Some(set);
        }
        if let Some(set) = <Self as super::codec_zenoh_decl_token::CodecZenohDeclTokenHook<'f>>::table_admission(self, entry, site) {
            return Some(set);
        }
        if let Some(set) = <Self as super::codec_zenoh_undecl_token::CodecZenohUndeclTokenHook<'f>>::table_admission(self, entry, site) {
            return Some(set);
        }
        if let Some(set) = <Self as super::codec_zenoh_decl_final::CodecZenohDeclFinalHook<'f>>::table_admission(self, entry, site) {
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
        <Self as super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprHook<'f>>::table_refused(self, entry, site, refused)
            || <Self as super::codec_zenoh_undecl_kexpr::CodecZenohUndeclKexprHook<'f>>::table_refused(self, entry, site, refused)
            || <Self as super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberHook<'f>>::table_refused(self, entry, site, refused)
            || <Self as super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberHook<'f>>::table_refused(self, entry, site, refused)
            || <Self as super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableHook<'f>>::table_refused(self, entry, site, refused)
            || <Self as super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableHook<'f>>::table_refused(self, entry, site, refused)
            || <Self as super::codec_zenoh_decl_token::CodecZenohDeclTokenHook<'f>>::table_refused(self, entry, site, refused)
            || <Self as super::codec_zenoh_undecl_token::CodecZenohUndeclTokenHook<'f>>::table_refused(self, entry, site, refused)
            || <Self as super::codec_zenoh_decl_final::CodecZenohDeclFinalHook<'f>>::table_refused(self, entry, site, refused)
    }
}

impl<'f, H: ?Sized> CodecZenohDeclarationHook<'f> for H where H: super::codec_zenoh_decl_kexpr::CodecZenohDeclKexprHook<'f> + super::codec_zenoh_undecl_kexpr::CodecZenohUndeclKexprHook<'f> + super::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberHook<'f> + super::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberHook<'f> + super::codec_zenoh_decl_queryable::CodecZenohDeclQueryableHook<'f> + super::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableHook<'f> + super::codec_zenoh_decl_token::CodecZenohDeclTokenHook<'f> + super::codec_zenoh_undecl_token::CodecZenohUndeclTokenHook<'f> + super::codec_zenoh_decl_final::CodecZenohDeclFinalHook<'f> {}

/// A `CodecZenohDeclarationHook` as the hook the table of `CodecZenohDeclarationView` shows each chain entry to
/// (docs/adr/0180, D4): each entry is shown to the `ChainHook` of its type, as the
/// printed read shows it, and judged by what its chain admits where that hook reads
/// as a participant.
#[allow(dead_code)]
pub struct CodecZenohDeclarationTableHook<'h, H: ?Sized>(pub &'h mut H);

impl<'f, H: ?Sized + CodecZenohDeclarationHook<'f>> ::sce_forge_runtime::table::TableHook<'f> for CodecZenohDeclarationTableHook<'_, H> {
    fn admits(&self, entry: &'static ::sce_forge_runtime::table::TableKey) -> bool {
        <H as CodecZenohDeclarationHook<'f>>::table_admits(self.0, entry).unwrap_or(true)
    }

    fn entry(
        &mut self,
        site: ::sce_forge_runtime::codec::ChainSite,
        bytes: &'f [u8],
        entry: ::sce_forge_runtime::table::ShownEntry<'_, 'f>,
    ) -> Result<(), ::sce_forge_runtime::codec::EntryRefused> {
        <H as CodecZenohDeclarationHook<'f>>::show_table_entry(self.0, site, bytes, entry).unwrap_or(Ok(()))
    }

    fn admission(
        &self,
        entry: &'static ::sce_forge_runtime::table::TableKey,
        site: ::sce_forge_runtime::codec::ChainSite,
    ) -> &'static ::sce_forge_runtime::codec::AdmissionSet {
        <H as CodecZenohDeclarationHook<'f>>::table_admission(self.0, entry, site)
            .unwrap_or(&::sce_forge_runtime::codec::AdmissionSet::DOCUMENT)
    }

    fn refused(
        &mut self,
        entry: &'static ::sce_forge_runtime::table::TableKey,
        site: ::sce_forge_runtime::codec::ChainSite,
        refused: ::sce_forge_runtime::codec::RefusedEntry,
    ) {
        <H as CodecZenohDeclarationHook<'f>>::table_refused(self.0, entry, site, refused);
    }
}

/// How a list of `CodecZenohDeclaration` reads its entries when it carries nothing from one
/// entry to the next: one walk for every such list of every codec.
#[allow(dead_code)]
pub struct CodecZenohDeclarationWalk;

impl ::sce_forge_runtime::codec::ListWalk<0> for CodecZenohDeclarationWalk {
    type Entry<'b> = CodecZenohDeclarationView<'b>;

    #[inline(always)]
    fn read<'b>(_r: &mut SceReader<'b>, _a: &[u8; 0]) -> Self::Entry<'b> {
        CodecZenohDeclarationView::read_with(_r, &mut ())
    }

    fn advance(_e: &Self::Entry<'_>, _s: &mut [u8; 0]) {  }
}

impl<'f, H: CodecZenohDeclarationHook<'f>> ::sce_forge_runtime::codec::ListWalkWith<'f, H, 0> for CodecZenohDeclarationWalk {
    #[inline(always)]
    fn read_with(_r: &mut SceReader<'f>, _a: &[u8; 0], _h: &mut H) -> Self::Entry<'f> {
        CodecZenohDeclarationView::read_with(_r, _h)
    }
}

/// The number each carrier of `CodecZenohDeclaration` holds, by its place among its
/// fields: what the scan of a chain of it reads its rule's ranges off
/// (docs/adr/0173).
impl<'a> ::sce_forge_runtime::codec::EntryCarriers for CodecZenohDeclarationView<'a> {
    #[inline]
    fn carrier(&self, field: u8) -> u64 {
        match field {
            0 => u64::from(self.header),
            _ => 0,
        }
    }
}
// `CodecZenohDeclarationView` is what a decode of `CodecZenohDeclaration` learned, not a
// copy of what the wire repeated: a scalar, a string or a bytes field is held
// as `CodecZenohDeclaration` holds it, an embedded body or a variant arm as its
// own view, and a bounded list as the frame it was read from, how many entries
// it holds and what a walk needs to read them again (`ListView`). Its size
// depends on the number of fields and not on any `sce:max-count`, so moving
// one copies a few words however long its lists may be. `decode` refuses the
// frames `CodecZenohDeclaration::decode` refuses, with the same error: the entries
// are decoded once to check them, and a walk afterwards cannot fail.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq)]
pub enum CodecZenohDeclarationViewVariant<'a> {
    CodecZenohDeclKexpr(CodecZenohDeclKexprView<'a>),
    CodecZenohUndeclKexpr(CodecZenohUndeclKexprView),
    CodecZenohDeclSubscriber(CodecZenohDeclSubscriberView<'a>),
    CodecZenohUndeclSubscriber(CodecZenohUndeclSubscriberView<'a>),
    CodecZenohDeclQueryable(CodecZenohDeclQueryableView<'a>),
    CodecZenohUndeclQueryable(CodecZenohUndeclQueryableView<'a>),
    CodecZenohDeclToken(CodecZenohDeclTokenView<'a>),
    CodecZenohUndeclToken(CodecZenohUndeclTokenView<'a>),
    CodecZenohDeclFinal(CodecZenohDeclFinalView),
    Default {
        tag: CodecZenohDeclarationUnknownTag,
        body: CodecZenohDeclFinalView,
    },
}

impl<'a> Default for CodecZenohDeclarationViewVariant<'a> {
    fn default() -> Self {
        Self::CodecZenohDeclFinal(CodecZenohDeclFinalView::default())
    }
}

#[allow(dead_code)]
#[repr(C)]
#[derive(Default, Debug, Clone, PartialEq)]
pub struct CodecZenohDeclarationView<'a> {
    pub header: u8,
    pub body: CodecZenohDeclarationViewVariant<'a>,
}

#[allow(dead_code)]
impl<'a> CodecZenohDeclarationView<'a> {
    /// A view with every field at its own type's [`Default`]: the destination
    /// [`Self::decode_into`] fills.
    pub fn new() -> Self {
        Self::default()
    }

    /// Decode the next frame from `cursor`: the bytes, the bounds and the
    /// errors of [`CodecZenohDeclarationIn::decode`], held as a view. On success the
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
        // Decode fixed prefix (RFC §synth-5-B variant primitive: fields
        // sit before the variant suffix on the wire).
        let raw = cursor.take_array::<1>();
        let header = raw[0];
        // Dispatch on the tag field; each arm reads its body's view as a value
        // from the reader and is made of it once, so no arm is installed
        // holding a default body before its body is read (docs/adr/0128). The
        // default arm (when declared) carries the runtime tag value so encode
        // can round-trip it back onto the wire.
        let body = match header & 0x1F {
            0u8 => CodecZenohDeclarationViewVariant::CodecZenohDeclKexpr(CodecZenohDeclKexprView::read_with(cursor, (header >> 5) & 0x1, _hook)),
            1u8 => CodecZenohDeclarationViewVariant::CodecZenohUndeclKexpr(CodecZenohUndeclKexprView::read_with(cursor, _hook)),
            2u8 => CodecZenohDeclarationViewVariant::CodecZenohDeclSubscriber(CodecZenohDeclSubscriberView::read_with(cursor, (header >> 5) & 0x1, _hook)),
            3u8 => CodecZenohDeclarationViewVariant::CodecZenohUndeclSubscriber(CodecZenohUndeclSubscriberView::read_with(cursor, (header >> 7) & 0x1, _hook)),
            4u8 => CodecZenohDeclarationViewVariant::CodecZenohDeclQueryable(CodecZenohDeclQueryableView::read_with(cursor, (header >> 5) & 0x1, (header >> 7) & 0x1, _hook)),
            5u8 => CodecZenohDeclarationViewVariant::CodecZenohUndeclQueryable(CodecZenohUndeclQueryableView::read_with(cursor, (header >> 7) & 0x1, _hook)),
            6u8 => CodecZenohDeclarationViewVariant::CodecZenohDeclToken(CodecZenohDeclTokenView::read_with(cursor, (header >> 5) & 0x1, _hook)),
            7u8 => CodecZenohDeclarationViewVariant::CodecZenohUndeclToken(CodecZenohUndeclTokenView::read_with(cursor, (header >> 7) & 0x1, _hook)),
            26u8 => CodecZenohDeclarationViewVariant::CodecZenohDeclFinal(CodecZenohDeclFinalView::read_with(cursor, _hook)),
            other => CodecZenohDeclarationViewVariant::Default {
                tag: CodecZenohDeclarationUnknownTag(other),
                body: CodecZenohDeclFinalView::read_with(cursor, _hook),
            },
        };
        Self {
            header,
            body,
        }

    }

    /// [`Self::read`], under the name every view reads with a chain hook
    /// (docs/adr/0130): no read of this view reaches a chain, so `_hook` is
    /// shown nothing and the read is one body whatever the hook
    /// (docs/adr/0195).
    #[inline(always)]
    pub fn read_with<H: CodecZenohDeclarationHook<'a>>(cursor: &mut SceReader<'a>, _hook: &mut H) -> Self {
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
        // Decode fixed prefix (RFC §synth-5-B variant primitive: fields
        // sit before the variant suffix on the wire).
        let raw = cursor.take_array::<1>();
        let header = raw[0];
        // Dispatch on the tag field; each arm reads its body's view where
        // `_out.body` holds it (docs/adr/0227): in place where it holds that
        // arm, as a destination read into frame after frame does, and as a
        // value moved in once where it holds another, so no arm is installed
        // holding a default body (docs/adr/0128). The default arm (when
        // declared) carries the runtime tag value so encode can round-trip it
        // back onto the wire.
        match header & 0x1F {
            0u8 => {
                if let CodecZenohDeclarationViewVariant::CodecZenohDeclKexpr(_b) = &mut _out.body {
                    CodecZenohDeclKexprView::read_into_with(cursor, _b, (header >> 5) & 0x1, _hook);
                } else {
                    _out.body = CodecZenohDeclarationViewVariant::CodecZenohDeclKexpr(CodecZenohDeclKexprView::read_with(cursor, (header >> 5) & 0x1, _hook));
                }
            }
            1u8 => {
                if let CodecZenohDeclarationViewVariant::CodecZenohUndeclKexpr(_b) = &mut _out.body {
                    CodecZenohUndeclKexprView::read_into_with(cursor, _b, _hook);
                } else {
                    _out.body = CodecZenohDeclarationViewVariant::CodecZenohUndeclKexpr(CodecZenohUndeclKexprView::read_with(cursor, _hook));
                }
            }
            2u8 => {
                if let CodecZenohDeclarationViewVariant::CodecZenohDeclSubscriber(_b) = &mut _out.body {
                    CodecZenohDeclSubscriberView::read_into_with(cursor, _b, (header >> 5) & 0x1, _hook);
                } else {
                    _out.body = CodecZenohDeclarationViewVariant::CodecZenohDeclSubscriber(CodecZenohDeclSubscriberView::read_with(cursor, (header >> 5) & 0x1, _hook));
                }
            }
            3u8 => {
                if let CodecZenohDeclarationViewVariant::CodecZenohUndeclSubscriber(_b) = &mut _out.body {
                    CodecZenohUndeclSubscriberView::read_into_with(cursor, _b, (header >> 7) & 0x1, _hook);
                } else {
                    _out.body = CodecZenohDeclarationViewVariant::CodecZenohUndeclSubscriber(CodecZenohUndeclSubscriberView::read_with(cursor, (header >> 7) & 0x1, _hook));
                }
            }
            4u8 => {
                if let CodecZenohDeclarationViewVariant::CodecZenohDeclQueryable(_b) = &mut _out.body {
                    CodecZenohDeclQueryableView::read_into_with(cursor, _b, (header >> 5) & 0x1, (header >> 7) & 0x1, _hook);
                } else {
                    _out.body = CodecZenohDeclarationViewVariant::CodecZenohDeclQueryable(CodecZenohDeclQueryableView::read_with(cursor, (header >> 5) & 0x1, (header >> 7) & 0x1, _hook));
                }
            }
            5u8 => {
                if let CodecZenohDeclarationViewVariant::CodecZenohUndeclQueryable(_b) = &mut _out.body {
                    CodecZenohUndeclQueryableView::read_into_with(cursor, _b, (header >> 7) & 0x1, _hook);
                } else {
                    _out.body = CodecZenohDeclarationViewVariant::CodecZenohUndeclQueryable(CodecZenohUndeclQueryableView::read_with(cursor, (header >> 7) & 0x1, _hook));
                }
            }
            6u8 => {
                if let CodecZenohDeclarationViewVariant::CodecZenohDeclToken(_b) = &mut _out.body {
                    CodecZenohDeclTokenView::read_into_with(cursor, _b, (header >> 5) & 0x1, _hook);
                } else {
                    _out.body = CodecZenohDeclarationViewVariant::CodecZenohDeclToken(CodecZenohDeclTokenView::read_with(cursor, (header >> 5) & 0x1, _hook));
                }
            }
            7u8 => {
                if let CodecZenohDeclarationViewVariant::CodecZenohUndeclToken(_b) = &mut _out.body {
                    CodecZenohUndeclTokenView::read_into_with(cursor, _b, (header >> 7) & 0x1, _hook);
                } else {
                    _out.body = CodecZenohDeclarationViewVariant::CodecZenohUndeclToken(CodecZenohUndeclTokenView::read_with(cursor, (header >> 7) & 0x1, _hook));
                }
            }
            26u8 => {
                if let CodecZenohDeclarationViewVariant::CodecZenohDeclFinal(_b) = &mut _out.body {
                    CodecZenohDeclFinalView::read_into_with(cursor, _b, _hook);
                } else {
                    _out.body = CodecZenohDeclarationViewVariant::CodecZenohDeclFinal(CodecZenohDeclFinalView::read_with(cursor, _hook));
                }
            }
            other => {
                if let CodecZenohDeclarationViewVariant::Default { tag: _t, body: _b } = &mut _out.body {
                    *_t = CodecZenohDeclarationUnknownTag(other);
                    CodecZenohDeclFinalView::read_into_with(cursor, _b, _hook);
                } else {
                    _out.body = CodecZenohDeclarationViewVariant::Default {
                        tag: CodecZenohDeclarationUnknownTag(other),
                        body: CodecZenohDeclFinalView::read_with(cursor, _hook),
                    };
                }
            }
        }
        _out.header = header;

    }

    /// [`Self::read_into`], under the name every view reads into its place
    /// with a chain hook: no read of this view reaches a chain, so `_hook` is
    /// shown nothing and the read is one body whatever the hook
    /// (docs/adr/0195, docs/adr/0227).
    #[inline(always)]
    pub fn read_into_with<H: CodecZenohDeclarationHook<'a>>(cursor: &mut SceReader<'a>, _out: &mut Self, _hook: &mut H) {
        Self::read_into(cursor, _out);
    }

    /// [`Self::decode_into`] with each chain entry shown to `hook`
    /// ([`Self::read_into_with`]), read where `_out` stands
    /// (docs/adr/0227); the frame's verdict is the first refusal, the hook's
    /// among them.
    pub fn decode_with<H: CodecZenohDeclarationHook<'a>>(cursor: &mut SceCursor<'a>, _out: &mut Self, hook: &mut H) -> Result<(), CodecError> {
        cursor.read_frame(|cursor| Self::read_into_with(cursor, _out, hook))
    }

    /// Fill `_out`, the builder form [`CodecZenohDeclarationIn`] a sender fills and
    /// encodes, with what this view says: every field, each embedded body, the
    /// variant arm, and each list entry as the walk yields it, built in the
    /// destination where it will live. Fails only where the destination cannot
    /// hold it, which a destination of the same declared bounds does.
    // The name every view's method has (ADR 0049), which borrows because a
    // view is read, not consumed. Clippy leaves an exported method's name
    // alone; a crate that includes this module privately is asked to rename
    // it, and the one name is what lets a codec reach every view it holds.
    #[allow(clippy::wrong_self_convention)]
    pub fn into_builder<D>(&self, _out: &mut CodecZenohDeclarationIn<::sce_forge_runtime::codec::Lent<'a, D>>) -> Result<(), CodecError> where D: CodecZenohDeclarationLentStorage {
        _out.header = self.header;
        match &self.body {
            CodecZenohDeclarationViewVariant::CodecZenohDeclKexpr(_b) => {
                _out.body = CodecZenohDeclarationVariantIn::CodecZenohDeclKexpr(Default::default());
                if let CodecZenohDeclarationVariantIn::CodecZenohDeclKexpr(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecZenohDeclarationViewVariant::CodecZenohUndeclKexpr(_b) => {
                _out.body = CodecZenohDeclarationVariantIn::CodecZenohUndeclKexpr(Default::default());
                if let CodecZenohDeclarationVariantIn::CodecZenohUndeclKexpr(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecZenohDeclarationViewVariant::CodecZenohDeclSubscriber(_b) => {
                _out.body = CodecZenohDeclarationVariantIn::CodecZenohDeclSubscriber(Default::default());
                if let CodecZenohDeclarationVariantIn::CodecZenohDeclSubscriber(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecZenohDeclarationViewVariant::CodecZenohUndeclSubscriber(_b) => {
                _out.body = CodecZenohDeclarationVariantIn::CodecZenohUndeclSubscriber(Default::default());
                if let CodecZenohDeclarationVariantIn::CodecZenohUndeclSubscriber(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecZenohDeclarationViewVariant::CodecZenohDeclQueryable(_b) => {
                _out.body = CodecZenohDeclarationVariantIn::CodecZenohDeclQueryable(Default::default());
                if let CodecZenohDeclarationVariantIn::CodecZenohDeclQueryable(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecZenohDeclarationViewVariant::CodecZenohUndeclQueryable(_b) => {
                _out.body = CodecZenohDeclarationVariantIn::CodecZenohUndeclQueryable(Default::default());
                if let CodecZenohDeclarationVariantIn::CodecZenohUndeclQueryable(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecZenohDeclarationViewVariant::CodecZenohDeclToken(_b) => {
                _out.body = CodecZenohDeclarationVariantIn::CodecZenohDeclToken(Default::default());
                if let CodecZenohDeclarationVariantIn::CodecZenohDeclToken(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecZenohDeclarationViewVariant::CodecZenohUndeclToken(_b) => {
                _out.body = CodecZenohDeclarationVariantIn::CodecZenohUndeclToken(Default::default());
                if let CodecZenohDeclarationVariantIn::CodecZenohUndeclToken(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecZenohDeclarationViewVariant::CodecZenohDeclFinal(_b) => {
                _out.body = CodecZenohDeclarationVariantIn::CodecZenohDeclFinal(Default::default());
                if let CodecZenohDeclarationVariantIn::CodecZenohDeclFinal(_o) = &mut _out.body {
                    _b.into_builder(_o)?;
                }
            }
            CodecZenohDeclarationViewVariant::Default { tag, body } => {
                _out.body = CodecZenohDeclarationVariantIn::Default {
                    tag: *tag,
                    body: Default::default(),
                };
                if let CodecZenohDeclarationVariantIn::Default { body: _o, .. } = &mut _out.body {
                    body.into_builder(_o)?;
                }
            }
        }
        Ok(())
    }

    /// Worst-case encoded byte count for this codec, as
    /// [`CodecZenohDeclarationIn::MAX_ENCODED_BYTES`].
    pub const MAX_ENCODED_BYTES: usize = 65569;

    /// Encode what this view says into the caller-owned sink: the bytes
    /// [`CodecZenohDeclarationIn::encode`] writes for the value [`Self::into_builder`]
    /// fills, written straight from the view, walking each list, without the
    /// builder. It writes the canonical wire, not the frame the view was decoded
    /// from, so a frame `decode` accepted in a form that is not canonical is
    /// not passed on as it came.
    pub fn encode<S: SceSink>(&self, w: &mut S) -> Result<(), S::Error> {
        CodecZenohDeclarationWire::encode_form(self, w)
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
// `CodecZenohDeclaration<'a>` above is a zero-copy view borrowing the decode
// buffer. Consumers that persist a decoded value beyond the buffer's
// lifetime — including the self-contained bounded-collection that stores
// elements by value — call `.try_into_owned()` for this lifetime-free
// `CodecZenohDeclarationOwned`. The rkyv-style Archived(borrowed) ↔ native
// (owned) split, both generated from the one SCXML source (SSOT).
//
// The owned form is parameterised by a storage profile rather than fixed at
// build-configuration time: `CodecZenohDeclarationOwned<Heap>` holds growable
// containers with the declared capacities advisory, `CodecZenohDeclarationOwned<Inline>`
// holds every field inline at its declared capacity and never allocates, and
// both exist in the same binary. `CodecZenohDeclarationOwned` alone is the build's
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
// `let v: CodecZenohDeclarationOwned = CodecZenohDeclarationOwned { .. };`
// — because the fields reach the profile through its associated container
// types, which cannot be run backwards to recover the profile from a value.
// Naming it once is also what lets each field's container infer, so no call
// site repeats a capacity. A capacity is not in this file at all except as
// what `Inline` holds: a deployment answers for the same tags from its own.

#[allow(dead_code)]
impl<'a, D> CodecZenohDeclarationVariantIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecZenohDeclarationLentStorage {
    /// Deep-copy this borrowed variant body into its owned mirror at the
    /// given storage profile. Fallible because a borrowed arm body's own
    /// projection re-checks its declared capacities (the same bounds decode
    /// enforces) — on the growable profile no check can fire.
    pub fn try_into_owned_in<S: CodecZenohDeclarationFrom<'a>>(self) -> Result<CodecZenohDeclarationOwnedVariant<S>, CodecError> {
        Ok(match self {
            Self::CodecZenohDeclKexpr(_b) => CodecZenohDeclarationOwnedVariant::CodecZenohDeclKexpr(_b.try_into_owned_in::<S>()?),
            Self::CodecZenohUndeclKexpr(_b) => CodecZenohDeclarationOwnedVariant::CodecZenohUndeclKexpr(_b),
            Self::CodecZenohDeclSubscriber(_b) => CodecZenohDeclarationOwnedVariant::CodecZenohDeclSubscriber(_b.try_into_owned_in::<S>()?),
            Self::CodecZenohUndeclSubscriber(_b) => CodecZenohDeclarationOwnedVariant::CodecZenohUndeclSubscriber(_b.try_into_owned_in::<S>()?),
            Self::CodecZenohDeclQueryable(_b) => CodecZenohDeclarationOwnedVariant::CodecZenohDeclQueryable(_b.try_into_owned_in::<S>()?),
            Self::CodecZenohUndeclQueryable(_b) => CodecZenohDeclarationOwnedVariant::CodecZenohUndeclQueryable(_b.try_into_owned_in::<S>()?),
            Self::CodecZenohDeclToken(_b) => CodecZenohDeclarationOwnedVariant::CodecZenohDeclToken(_b.try_into_owned_in::<S>()?),
            Self::CodecZenohUndeclToken(_b) => CodecZenohDeclarationOwnedVariant::CodecZenohUndeclToken(_b.try_into_owned_in::<S>()?),
            Self::CodecZenohDeclFinal(_b) => CodecZenohDeclarationOwnedVariant::CodecZenohDeclFinal(_b),
            Self::Default { tag, body } => CodecZenohDeclarationOwnedVariant::Default { tag, body },
        })
    }

    /// The same projection at the build's default storage profile.
    pub fn try_into_owned(self) -> Result<CodecZenohDeclarationOwnedVariant, CodecError> {
        self.try_into_owned_in()
    }
}

#[allow(dead_code)]
impl<S: CodecZenohDeclarationStorage> CodecZenohDeclarationOwnedVariant<S> {
    /// Re-borrow this owned variant body back into its borrowed mirror —
    /// the inverse of the projection above. Reuses the borrowed view's
    /// single `encode`; the owned form deliberately carries no encode of
    /// its own.
    pub fn as_borrowed(&self) -> CodecZenohDeclarationVariantIn<::sce_forge_runtime::codec::Lent<'_, S>> {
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
    pub fn as_borrowed_into<'o>(&'o self, _out: &mut CodecZenohDeclarationVariantIn<::sce_forge_runtime::codec::Lent<'o, S>>) {
        match self {
            CodecZenohDeclarationOwnedVariant::CodecZenohDeclKexpr(_b) => {
                *_out = CodecZenohDeclarationVariantIn::CodecZenohDeclKexpr(Default::default());
                if let CodecZenohDeclarationVariantIn::CodecZenohDeclKexpr(_o) = _out {
                    _b.as_borrowed_into(_o);
                }
            }
            CodecZenohDeclarationOwnedVariant::CodecZenohUndeclKexpr(_b) => {
                *_out = CodecZenohDeclarationVariantIn::CodecZenohUndeclKexpr(Default::default());
                if let CodecZenohDeclarationVariantIn::CodecZenohUndeclKexpr(_o) = _out {
                    *_o = _b.clone();
                }
            }
            CodecZenohDeclarationOwnedVariant::CodecZenohDeclSubscriber(_b) => {
                *_out = CodecZenohDeclarationVariantIn::CodecZenohDeclSubscriber(Default::default());
                if let CodecZenohDeclarationVariantIn::CodecZenohDeclSubscriber(_o) = _out {
                    _b.as_borrowed_into(_o);
                }
            }
            CodecZenohDeclarationOwnedVariant::CodecZenohUndeclSubscriber(_b) => {
                *_out = CodecZenohDeclarationVariantIn::CodecZenohUndeclSubscriber(Default::default());
                if let CodecZenohDeclarationVariantIn::CodecZenohUndeclSubscriber(_o) = _out {
                    _b.as_borrowed_into(_o);
                }
            }
            CodecZenohDeclarationOwnedVariant::CodecZenohDeclQueryable(_b) => {
                *_out = CodecZenohDeclarationVariantIn::CodecZenohDeclQueryable(Default::default());
                if let CodecZenohDeclarationVariantIn::CodecZenohDeclQueryable(_o) = _out {
                    _b.as_borrowed_into(_o);
                }
            }
            CodecZenohDeclarationOwnedVariant::CodecZenohUndeclQueryable(_b) => {
                *_out = CodecZenohDeclarationVariantIn::CodecZenohUndeclQueryable(Default::default());
                if let CodecZenohDeclarationVariantIn::CodecZenohUndeclQueryable(_o) = _out {
                    _b.as_borrowed_into(_o);
                }
            }
            CodecZenohDeclarationOwnedVariant::CodecZenohDeclToken(_b) => {
                *_out = CodecZenohDeclarationVariantIn::CodecZenohDeclToken(Default::default());
                if let CodecZenohDeclarationVariantIn::CodecZenohDeclToken(_o) = _out {
                    _b.as_borrowed_into(_o);
                }
            }
            CodecZenohDeclarationOwnedVariant::CodecZenohUndeclToken(_b) => {
                *_out = CodecZenohDeclarationVariantIn::CodecZenohUndeclToken(Default::default());
                if let CodecZenohDeclarationVariantIn::CodecZenohUndeclToken(_o) = _out {
                    _b.as_borrowed_into(_o);
                }
            }
            CodecZenohDeclarationOwnedVariant::CodecZenohDeclFinal(_b) => {
                *_out = CodecZenohDeclarationVariantIn::CodecZenohDeclFinal(Default::default());
                if let CodecZenohDeclarationVariantIn::CodecZenohDeclFinal(_o) = _out {
                    *_o = _b.clone();
                }
            }
            CodecZenohDeclarationOwnedVariant::Default { tag, body } => {
                *_out = CodecZenohDeclarationVariantIn::Default { tag: *tag, body: Default::default() };
                if let CodecZenohDeclarationVariantIn::Default { body: _o, .. } = _out {
                    *_o = body.clone();
                }
            }
        }
        
    }
}

// The lent value at any profile `D` that holds its lists: what a decode of a
// frame gives where bytes and text borrow it, `CodecZenohDeclaration<'a>` being it
// at `Inline` (docs/adr/0077 §7).
#[allow(dead_code)]
impl<'a, D> CodecZenohDeclarationIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecZenohDeclarationLentStorage {
    /// Deep-copy this borrowed zero-copy view into an owned, lifetime-free
    /// [`CodecZenohDeclarationOwned`] held in the given storage profile. Call at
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
    pub fn try_into_owned_in<S: CodecZenohDeclarationFrom<'a>>(self) -> Result<CodecZenohDeclarationOwned<S>, CodecError> {
        Ok(CodecZenohDeclarationOwned {
            header: self.header,
            body: self.body.try_into_owned_in::<S>()?,
        })
    }

    /// The same projection at the build's default storage profile — growable
    /// where an allocator exists, inline on the heap-free tier.
    pub fn try_into_owned(self) -> Result<CodecZenohDeclarationOwned, CodecError> {
        self.try_into_owned_in()
    }
}

#[allow(dead_code)]
impl<S: CodecZenohDeclarationStorage> CodecZenohDeclarationOwned<S> {
    /// Re-borrow this owned value back into the zero-copy borrowed view —
    /// the inverse of `try_into_owned_in`. `encode` lives only on the
    /// borrowed view (the owned form is read-only), so an owned consumer
    /// reaches it via `as_borrowed` then `encode` / `encode_to_vec`.
    /// Each field is projected by reference — a cheap re-borrow, not a copy.
    pub fn as_borrowed(&self) -> CodecZenohDeclarationIn<::sce_forge_runtime::codec::Lent<'_, S>> {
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
    pub fn as_borrowed_into<'o>(&'o self, _out: &mut CodecZenohDeclarationIn<::sce_forge_runtime::codec::Lent<'o, S>>) {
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
    pub fn transcode_in<D: for<'x> CodecZenohDeclarationFrom<'x>>(&self) -> Result<CodecZenohDeclarationOwned<D>, CodecError> {
        self.as_borrowed().try_into_owned_in::<D>()
    }
}
