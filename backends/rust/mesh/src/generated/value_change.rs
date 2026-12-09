// SCE-GENERATED — DO NOT EDIT
// source-hash: 990ac752f2c87823189c9fa9970e05b47d1f3bfef6eedbc96f0ab627580c6fb6
// source: value_change.scxml
#![doc = "SCE-MAP: value_change.scxml:20 :: _forge_body"]
// SCE-MAP: value_change.scxml:20 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec" sce:encoding="cbor")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

use sce_forge_runtime::cbor;
use sce_forge_runtime::codec::{CodecError, SceCursor, SceSink};
// `VecSink` and the heap-backed `encode_to_vec` facade exist where the
// runtime is built with its `alloc` feature, as they do for a positional
// codec: the runtime's `with_alloc!` reads that choice, so this unit names no
// feature of the crate that includes it (docs/adr/0053, amendment of
// 2026-12-07).
sce_forge_runtime::with_alloc! {
    use sce_forge_runtime::__private::Vec;
    use sce_forge_runtime::codec::VecSink;
}

/// One CBOR map (SCE_FORGE.md §4.6.1). Decode takes the keys in any order
/// and skips one this codec does not declare; encode writes the entries
/// present in ascending key order, every head in its shortest form.
// pub API: codecs are intended for cross-crate consumption (SCE_FORGE.md
// §6 codec), so an unused field is not dead code.
#[allow(dead_code)]
#[derive(Default, Debug, Clone, PartialEq)]
pub struct ValueChange<'a> {
    /// Map key 0, required.
    pub version: u64,
    /// Map key 1, required.
    pub moves: ::sce_forge_runtime::codec::Bytes<'a, 16777216>,
}

/// What the codec's wire is written through, as every codec has: a map's value
/// stores nothing and takes no profile, so it is this type (docs/adr/0077 §7).
#[allow(dead_code)]
pub type ValueChangeWire<'a> = ValueChange<'a>;

#[allow(dead_code)]
impl<'a> ValueChange<'a> {
    /// An instance with every entry at its type's [`Default`] and every
    /// optional entry absent — the infallible constructor every codec
    /// offers, as a positional one does.
    pub fn new() -> Self {
        Self::default()
    }

    /// Decode one map from `cursor`. On success the cursor advances past it;
    /// on any refusal the cursor is left untouched.
    pub fn decode(cursor: &mut SceCursor<'a>) -> Result<Self, CodecError> {
        let mut c = *cursor;
        let count = cbor::read_map_len(&mut c)?;
        let mut version: Option<u64> = None;
        let mut moves: Option<::sce_forge_runtime::codec::Bytes<'a, 16777216>> = None;
        for _ in 0..count {
            match cbor::read_uint(&mut c)? {
                0 => {
                    // A key given twice is not one map entry.
                    if version.is_some() {
                        return Err(CodecError::CborDuplicateKey);
                    }
                    version = Some(cbor::read_uint(&mut c)?);
                }
                1 => {
                    // A key given twice is not one map entry.
                    if moves.is_some() {
                        return Err(CodecError::CborDuplicateKey);
                    }
                    moves = Some(
                        ::sce_forge_runtime::codec::Bounded::new(
                            ::sce_forge_runtime::codec::FrameBytes::new(cbor::read_bytes(
                                &mut c,
                                Some(16777216),
                            )?),
                        )
                        .ok_or(CodecError::CborOutOfRange)?,
                    );
                }
                _ => cbor::skip(&mut c)?,
            }
        }
        let value = Self {
            version: version.ok_or(CodecError::CborRequiredKeyMissing)?,
            moves: moves.ok_or(CodecError::CborRequiredKeyMissing)?,
        };
        // Only a map that decoded whole moves the cursor.
        *cursor = c;
        Ok(value)
    }

    /// [`Self::decode`] into a destination the caller owns, the one surface
    /// every codec offers so a codec that embeds this one decodes it where it
    /// will live. A map holds no bounded list to build in place, so this
    /// decodes and stores.
    pub fn decode_into(cursor: &mut SceCursor<'a>, _out: &mut Self) -> Result<(), CodecError> {
        *_out = Self::decode(cursor)?;
        Ok(())
    }

    /// Encode this map into `w`. No entry has a bound a value can break
    /// (docs/adr/0065), so the only error is the sink's own.
    pub fn encode<S: SceSink>(&self, w: &mut S) -> Result<(), S::Error> {
        Self::encode_form(self, w)
    }

    sce_forge_runtime::with_alloc! {
        /// [`encode`](Self::encode) into a new `Vec`, which refuses no value.
        pub fn encode_to_vec(&self) -> Vec<u8> {
            let mut out: Vec<u8> = Vec::new();
            let Ok(()) = self.encode(&mut VecSink::new(&mut out));
            out
        }
    }
}

// ── Owned projection (storage-parameterised native form) ─────────────
// `ValueChange<'a>` above decodes a string or a byte string to a view of
// the buffer it was read from. A consumer that keeps a decoded map past that
// buffer, as a broadcast log does when it hands a read back, calls
// `try_into_owned_in` for this lifetime-free `ValueChangeOwned`, which copies
// each string and byte string into the storage profile's container for it.
//
// The profile is the one a positional codec's owned form takes:
// `ValueChangeOwned<Heap>` grows its containers and treats each declared
// `sce:max-size` as advisory, `ValueChangeOwned<Inline>` holds every entry
// inline at its declared capacity and never allocates, and
// `ValueChangeOwned` alone is the build's default profile. This form exists
// because every string and byte string of the map states a bound (`sce:max-size`,
// or the `sce:length` of an exact byte string): a container needs a capacity to be
// declared at, and an entry with none has no owned form.
//
// Each container is held inside a `Bounded` of its entry's bounds
// (docs/adr/0077 §3), so a value is within them on every profile.
// `try_into_owned_in` copies a view into the profile; `as_borrowed` re-borrows any profile back into
// the view; `transcode_in` moves a value between profiles as a checked
// projection; and `encode` writes the owned value through the source interface,
// without the view.
//
// Decoding picks the profile from the call (`try_into_owned_in::<Inline>()`).
// Hand-assembling a value names the profile on the value or its binding, because
// the fields reach it through its associated container types.
/// The field `moves` of `ValueChange`, which a storage profile
/// answers for by this type.
#[allow(dead_code)]
pub struct ValueChangeMovesField;

impl ::sce_forge_runtime::codec::HoldsBytes<ValueChangeMovesField>
    for ::sce_forge_runtime::codec::Inline
{
    type Bytes =
        ::sce_forge_runtime::codec::SceBytes<16777216, ::sce_forge_runtime::portable::Inline>;
}

/// What `ValueChangeIn` and the codecs it holds ask of a storage profile.
#[allow(dead_code)]
pub trait ValueChangeStorage:
    ::core::fmt::Debug
    + Clone
    + PartialEq
    + ::sce_forge_runtime::codec::HoldsBytes<ValueChangeMovesField>
{
}

impl<
        S: ::core::fmt::Debug
            + Clone
            + PartialEq
            + ::sce_forge_runtime::codec::HoldsBytes<ValueChangeMovesField>,
    > ValueChangeStorage for S
{
}

/// What `ValueChangeIn<Lent<'a, D>>` asks of the profile `D`: how it holds
/// the lists of `ValueChange` and of the codecs it holds, since the lent
/// form borrows every byte string and text from the frame (docs/adr/0077 §7).
#[allow(dead_code)]
pub trait ValueChangeLentStorage: ::core::fmt::Debug + Clone + PartialEq {}

impl<D: ::core::fmt::Debug + Clone + PartialEq> ValueChangeLentStorage for D {}

/// What a decode of a frame of the lifetime `'f` asks of a storage profile
/// beside ValueChangeStorage: how it stores each field of that frame.
#[allow(dead_code)]
pub trait ValueChangeFrom<'f>:
    ValueChangeStorage + ::sce_forge_runtime::codec::StoresBytes<'f, ValueChangeMovesField>
{
}

impl<
        'f,
        S: ValueChangeStorage + ::sce_forge_runtime::codec::StoresBytes<'f, ValueChangeMovesField>,
    > ValueChangeFrom<'f> for S
{
}

/// What a table of `ValueChangeIn`, or of a codec it holds, asks of a
/// storage profile beside ValueChangeStorage: that the profile and the
/// container of each field state their layouts (docs/adr/0180, D2). The impls
/// that read and write a value by its table ask it, and no public signature
/// does; the profile holds every codec its build keeps printed without it.
#[allow(dead_code)]
pub trait ValueChangeStated:
    ValueChangeStorage
    + ::sce_forge_runtime::table::StatedProfile
    + ::sce_forge_runtime::table::StatesBytes<ValueChangeMovesField>
{
}

impl<
        S: ValueChangeStorage
            + ::sce_forge_runtime::table::StatedProfile
            + ::sce_forge_runtime::table::StatesBytes<ValueChangeMovesField>,
    > ValueChangeStated for S
{
}

// Same pub-API policy as the view above: the owned form and its projections are
// cross-crate surface, and which of them a given in-repo fixture calls says
// nothing about their value.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq)]
pub struct ValueChangeOwned<S: ValueChangeStorage = ::sce_forge_runtime::codec::DefaultStorage> {
    /// Map key 0, required.
    pub version: u64,
    /// Map key 1, required.
    pub moves: ::sce_forge_runtime::codec::Bounded<
        <S as ::sce_forge_runtime::codec::HoldsBytes<ValueChangeMovesField>>::Bytes,
        16777216,
    >,
}

#[allow(dead_code)]
impl<'a> ValueChange<'a> {
    /// Deep-copy this view into an owned, lifetime-free [`ValueChangeOwned`]
    /// held in the given storage profile. Call at a decode boundary when the
    /// decoded value must outlive the input buffer.
    ///
    /// Fallible for profile uniformity. Every string and byte string of this
    /// view is within its bounds, which its type holds (docs/adr/0077 §3), and
    /// the inline and growable profiles hold each at its bound, so the copy
    /// does not fail on them; a profile whose capacity is below a bound raises
    /// `CodecError::CapacityExceeded`.
    pub fn try_into_owned_in<S: ValueChangeFrom<'a>>(
        self,
    ) -> Result<ValueChangeOwned<S>, CodecError> {
        Ok(ValueChangeOwned {
            version: self.version,
            moves: self.moves.store::<S, ValueChangeMovesField>()?,
        })
    }

    /// The same projection at the build's default storage profile: growable
    /// where an allocator exists, inline on the heap-free tier.
    pub fn try_into_owned(self) -> Result<ValueChangeOwned, CodecError> {
        self.try_into_owned_in()
    }
}

#[allow(dead_code)]
impl<S: ValueChangeStorage> ValueChangeOwned<S> {
    /// Re-borrow this owned value back into the view: the inverse of
    /// `try_into_owned_in`. Each entry is read through
    /// [`ValueChangeSource`], so a string or a byte string is a re-borrow of
    /// the container that holds it and not a copy.
    pub fn as_borrowed(&self) -> ValueChange<'_> {
        ValueChange {
            version: <Self as ValueChangeSource>::version(self),
            moves: <Self as ValueChangeSource>::moves(self),
        }
    }

    /// Move this value to a different storage profile: growable to inline when
    /// handing it to a path that must not allocate, or inline to growable when it
    /// is leaving that path.
    ///
    /// A checked projection through the view, not a re-decode: the bytes are
    /// copied once and every destination capacity is enforced, so a value that
    /// cannot fit the target profile is rejected here rather than truncated.
    pub fn transcode_in<D: for<'x> ValueChangeFrom<'x>>(
        &self,
    ) -> Result<ValueChangeOwned<D>, CodecError> {
        self.as_borrowed().try_into_owned_in::<D>()
    }

    // Every string and byte string of an owned form is held within its bounds
    // (docs/adr/0077 §3), so the owned encode refuses what the view's does and
    // no more.

    /// Encode `self` into the caller-owned sink, straight from the owned fields:
    /// the bytes [`ValueChange::encode`] writes for the value
    /// [`Self::as_borrowed`] gives, without the projection. The only error is
    /// the sink's own (docs/adr/0065).
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        ValueChange::encode_form(self, w)
    }

    sce_forge_runtime::with_alloc! {
        /// [`encode`](Self::encode) into a new `Vec`, which refuses no value.
        pub fn encode_to_vec(&self) -> Vec<u8> {
            let mut out: Vec<u8> = Vec::new();
            let Ok(()) = self.encode(&mut VecSink::new(&mut out));
            out
        }
    }
}

// ── Source (ADR 0058) ────────────────────────────────────────────────
/// What a value of `ValueChange` says: its entries. The count the map head holds
/// is not among them; `ValueChange` counts the entries present
/// ([`ValueChange::encode_form`]).
pub trait ValueChangeSource {
    /// The entry with key 0, required.
    fn version(&self) -> u64;
    /// The entry with key 1, required.
    fn moves(&self) -> ::sce_forge_runtime::codec::Bytes<'_, 16777216>;
}

impl<T: ValueChangeSource + ?Sized> ValueChangeSource for &T {
    fn version(&self) -> u64 {
        (**self).version()
    }
    fn moves(&self) -> ::sce_forge_runtime::codec::Bytes<'_, 16777216> {
        (**self).moves()
    }
}

impl<'a> ValueChangeSource for ValueChange<'a> {
    fn version(&self) -> u64 {
        self.version
    }
    fn moves(&self) -> ::sce_forge_runtime::codec::Bytes<'_, 16777216> {
        self.moves
    }
}

impl<S: ValueChangeStorage> ValueChangeSource for ValueChangeOwned<S> {
    fn version(&self) -> u64 {
        self.version
    }
    fn moves(&self) -> ::sce_forge_runtime::codec::Bytes<'_, 16777216> {
        ::sce_forge_runtime::codec::Bounded::as_bytes(&self.moves)
    }
}

#[allow(dead_code)]
impl<'a> ValueChange<'a> {
    /// Encode what `src` says as one CBOR map into `w`: the entries present in
    /// ascending key order, every head in its shortest form. An entry past its
    /// declared bound is not one a value of it can break: the only error is
    /// the sink's (docs/adr/0065).
    pub fn encode_form<S: ValueChangeSource + ?Sized, K: SceSink>(
        src: &S,
        w: &mut K,
    ) -> Result<(), K::Error> {
        Self::write_source(src, w)
    }

    /// [`Self::encode_form`] without the pre-pass a parent has already made.
    #[doc(hidden)]
    pub fn write_source<S: ValueChangeSource + ?Sized, K: SceSink>(
        src: &S,
        w: &mut K,
    ) -> Result<(), K::Error> {
        let count: u64 = 2;
        cbor::write_map_head(w, count)?;
        let v = src.version();
        cbor::write_uint(w, 0)?;
        cbor::write_uint(w, v)?;
        let v = src.moves();
        cbor::write_uint(w, 1)?;
        cbor::write_bytes(w, v.into_inner().as_slice())?;
        Ok(())
    }

    /// The bytes [`Self::write_source`] writes for `src`, counted with
    /// nothing written.
    #[doc(hidden)]
    pub fn count_source<S: ValueChangeSource + ?Sized>(src: &S) -> usize {
        let mut _c = ::sce_forge_runtime::codec::CountSink::new();
        let Ok(()) = Self::write_source(src, &mut _c);
        _c.len()
    }
}

impl<'a, S: ValueChangeSource + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S>
    for ValueChange<'a>
{
    type Error<E> = E;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error>
    where
        CodecError: From<K::Error>,
    {
        Self::write_source(src, w)
    }
}

#[allow(dead_code)]
impl<'a> ValueChange<'a> {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: ValueChangeSource + ?Sized>(
        src: &S,
    ) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: ValueChangeSource + ?Sized>(
        src: &S,
        window: &mut [u8],
    ) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        Self::write_source(src, &mut sink)?;
        Ok(sink.position())
    }
}
