// SCE-GENERATED — DO NOT EDIT
// source-hash: bcfbd4fa171d63aeaa93423b03aecab016fe1d90c450e246c88bda2e6e0d9e46
// source: value_subscribe.scxml
#![doc = "SCE-MAP: value_subscribe.scxml:19 :: _forge_body"]
// SCE-MAP: value_subscribe.scxml:19 :: _forge_body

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
pub struct ValueSubscribe<'a> {
    /// Map key 0, required.
    pub number: u64,
    /// Map key 1.
    pub value: Option<::sce_forge_runtime::codec::Text<'a, 262144>>,
    /// Map key 2.
    pub session_key: Option<::sce_forge_runtime::codec::Bytes<'a, 256>>,
    /// Map key 3.
    pub generation: Option<::sce_forge_runtime::codec::Bytes<'a, 16, 16>>,
    /// Map key 4.
    pub version: Option<u64>,
    /// Map key 5.
    pub after: Option<::sce_forge_runtime::codec::Bytes<'a, 16777216>>,
}

/// What the codec's wire is written through, as every codec has: a map's value
/// stores nothing and takes no profile, so it is this type (docs/adr/0077 §7).
#[allow(dead_code)]
pub type ValueSubscribeWire<'a> = ValueSubscribe<'a>;

#[allow(dead_code)]
impl<'a> ValueSubscribe<'a> {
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
        let mut number: Option<u64> = None;
        let mut value: Option<::sce_forge_runtime::codec::Text<'a, 262144>> = None;
        let mut session_key: Option<::sce_forge_runtime::codec::Bytes<'a, 256>> = None;
        let mut generation: Option<::sce_forge_runtime::codec::Bytes<'a, 16, 16>> = None;
        let mut version: Option<u64> = None;
        let mut after: Option<::sce_forge_runtime::codec::Bytes<'a, 16777216>> = None;
        for _ in 0..count {
            match cbor::read_uint(&mut c)? {
                0 => {
                    // A key given twice is not one map entry.
                    if number.is_some() {
                        return Err(CodecError::CborDuplicateKey);
                    }
                    number = Some(cbor::read_uint(&mut c)?);
                }
                1 => {
                    // A key given twice is not one map entry.
                    if value.is_some() {
                        return Err(CodecError::CborDuplicateKey);
                    }
                    value = Some(
                        ::sce_forge_runtime::codec::Bounded::new(
                            ::sce_forge_runtime::codec::FrameText::new(cbor::read_text(
                                &mut c,
                                Some(262144),
                            )?),
                        )
                        .ok_or(CodecError::CborOutOfRange)?,
                    );
                }
                2 => {
                    // A key given twice is not one map entry.
                    if session_key.is_some() {
                        return Err(CodecError::CborDuplicateKey);
                    }
                    session_key = Some(
                        ::sce_forge_runtime::codec::Bounded::new(
                            ::sce_forge_runtime::codec::FrameBytes::new(cbor::read_bytes(
                                &mut c,
                                Some(256),
                            )?),
                        )
                        .ok_or(CodecError::CborOutOfRange)?,
                    );
                }
                3 => {
                    // A key given twice is not one map entry.
                    if generation.is_some() {
                        return Err(CodecError::CborDuplicateKey);
                    }
                    generation = Some(
                        ::sce_forge_runtime::codec::Bounded::new(
                            ::sce_forge_runtime::codec::FrameBytes::new(cbor::read_bytes_exact(
                                &mut c, 16,
                            )?),
                        )
                        .ok_or(CodecError::CborWrongLength)?,
                    );
                }
                4 => {
                    // A key given twice is not one map entry.
                    if version.is_some() {
                        return Err(CodecError::CborDuplicateKey);
                    }
                    version = Some(cbor::read_uint(&mut c)?);
                }
                5 => {
                    // A key given twice is not one map entry.
                    if after.is_some() {
                        return Err(CodecError::CborDuplicateKey);
                    }
                    after = Some(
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
            number: number.ok_or(CodecError::CborRequiredKeyMissing)?,
            value,
            session_key,
            generation,
            version,
            after,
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
// `ValueSubscribe<'a>` above decodes a string or a byte string to a view of
// the buffer it was read from. A consumer that keeps a decoded map past that
// buffer, as a broadcast log does when it hands a read back, calls
// `try_into_owned_in` for this lifetime-free `ValueSubscribeOwned`, which copies
// each string and byte string into the storage profile's container for it.
//
// The profile is the one a positional codec's owned form takes:
// `ValueSubscribeOwned<Heap>` grows its containers and treats each declared
// `sce:max-size` as advisory, `ValueSubscribeOwned<Inline>` holds every entry
// inline at its declared capacity and never allocates, and
// `ValueSubscribeOwned` alone is the build's default profile. This form exists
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
/// The field `value` of `ValueSubscribe`, which a storage profile
/// answers for by this type.
#[allow(dead_code)]
pub struct ValueSubscribeValueField;

impl ::sce_forge_runtime::codec::HoldsStr<ValueSubscribeValueField>
    for ::sce_forge_runtime::codec::Inline
{
    type Str = ::sce_forge_runtime::codec::SceString<262144, ::sce_forge_runtime::portable::Inline>;
}

/// The field `session_key` of `ValueSubscribe`, which a storage profile
/// answers for by this type.
#[allow(dead_code)]
pub struct ValueSubscribeSessionKeyField;

impl ::sce_forge_runtime::codec::HoldsBytes<ValueSubscribeSessionKeyField>
    for ::sce_forge_runtime::codec::Inline
{
    type Bytes = ::sce_forge_runtime::codec::SceBytes<256, ::sce_forge_runtime::portable::Inline>;
}

/// The field `generation` of `ValueSubscribe`, which a storage profile
/// answers for by this type.
#[allow(dead_code)]
pub struct ValueSubscribeGenerationField;

impl ::sce_forge_runtime::codec::HoldsBytes<ValueSubscribeGenerationField>
    for ::sce_forge_runtime::codec::Inline
{
    type Bytes = ::sce_forge_runtime::codec::SceBytes<16, ::sce_forge_runtime::portable::Inline>;
}

/// The field `after` of `ValueSubscribe`, which a storage profile
/// answers for by this type.
#[allow(dead_code)]
pub struct ValueSubscribeAfterField;

impl ::sce_forge_runtime::codec::HoldsBytes<ValueSubscribeAfterField>
    for ::sce_forge_runtime::codec::Inline
{
    type Bytes =
        ::sce_forge_runtime::codec::SceBytes<16777216, ::sce_forge_runtime::portable::Inline>;
}

/// What `ValueSubscribeIn` and the codecs it holds ask of a storage profile.
#[allow(dead_code)]
pub trait ValueSubscribeStorage:
    ::core::fmt::Debug
    + Clone
    + PartialEq
    + ::sce_forge_runtime::codec::HoldsStr<ValueSubscribeValueField>
    + ::sce_forge_runtime::codec::HoldsBytes<ValueSubscribeSessionKeyField>
    + ::sce_forge_runtime::codec::HoldsBytes<ValueSubscribeGenerationField>
    + ::sce_forge_runtime::codec::HoldsBytes<ValueSubscribeAfterField>
{
}

impl<
        S: ::core::fmt::Debug
            + Clone
            + PartialEq
            + ::sce_forge_runtime::codec::HoldsStr<ValueSubscribeValueField>
            + ::sce_forge_runtime::codec::HoldsBytes<ValueSubscribeSessionKeyField>
            + ::sce_forge_runtime::codec::HoldsBytes<ValueSubscribeGenerationField>
            + ::sce_forge_runtime::codec::HoldsBytes<ValueSubscribeAfterField>,
    > ValueSubscribeStorage for S
{
}

/// What `ValueSubscribeIn<Lent<'a, D>>` asks of the profile `D`: how it holds
/// the lists of `ValueSubscribe` and of the codecs it holds, since the lent
/// form borrows every byte string and text from the frame (docs/adr/0077 §7).
#[allow(dead_code)]
pub trait ValueSubscribeLentStorage: ::core::fmt::Debug + Clone + PartialEq {}

impl<D: ::core::fmt::Debug + Clone + PartialEq> ValueSubscribeLentStorage for D {}

/// What a decode of a frame of the lifetime `'f` asks of a storage profile
/// beside ValueSubscribeStorage: how it stores each field of that frame.
#[allow(dead_code)]
pub trait ValueSubscribeFrom<'f>:
    ValueSubscribeStorage
    + ::sce_forge_runtime::codec::StoresStr<'f, ValueSubscribeValueField>
    + ::sce_forge_runtime::codec::StoresBytes<'f, ValueSubscribeSessionKeyField>
    + ::sce_forge_runtime::codec::StoresBytes<'f, ValueSubscribeGenerationField>
    + ::sce_forge_runtime::codec::StoresBytes<'f, ValueSubscribeAfterField>
{
}

impl<
        'f,
        S: ValueSubscribeStorage
            + ::sce_forge_runtime::codec::StoresStr<'f, ValueSubscribeValueField>
            + ::sce_forge_runtime::codec::StoresBytes<'f, ValueSubscribeSessionKeyField>
            + ::sce_forge_runtime::codec::StoresBytes<'f, ValueSubscribeGenerationField>
            + ::sce_forge_runtime::codec::StoresBytes<'f, ValueSubscribeAfterField>,
    > ValueSubscribeFrom<'f> for S
{
}

/// What a table of `ValueSubscribeIn`, or of a codec it holds, asks of a
/// storage profile beside ValueSubscribeStorage: that the profile and the
/// container of each field state their layouts (docs/adr/0180, D2). The impls
/// that read and write a value by its table ask it, and no public signature
/// does; the profile holds every codec its build keeps printed without it.
#[allow(dead_code)]
pub trait ValueSubscribeStated:
    ValueSubscribeStorage
    + ::sce_forge_runtime::table::StatedProfile
    + ::sce_forge_runtime::table::StatesStr<ValueSubscribeValueField>
    + ::sce_forge_runtime::table::StatesBytes<ValueSubscribeSessionKeyField>
    + ::sce_forge_runtime::table::StatesBytes<ValueSubscribeGenerationField>
    + ::sce_forge_runtime::table::StatesBytes<ValueSubscribeAfterField>
{
}

impl<
        S: ValueSubscribeStorage
            + ::sce_forge_runtime::table::StatedProfile
            + ::sce_forge_runtime::table::StatesStr<ValueSubscribeValueField>
            + ::sce_forge_runtime::table::StatesBytes<ValueSubscribeSessionKeyField>
            + ::sce_forge_runtime::table::StatesBytes<ValueSubscribeGenerationField>
            + ::sce_forge_runtime::table::StatesBytes<ValueSubscribeAfterField>,
    > ValueSubscribeStated for S
{
}

// Same pub-API policy as the view above: the owned form and its projections are
// cross-crate surface, and which of them a given in-repo fixture calls says
// nothing about their value.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq)]
pub struct ValueSubscribeOwned<
    S: ValueSubscribeStorage = ::sce_forge_runtime::codec::DefaultStorage,
> {
    /// Map key 0, required.
    pub number: u64,
    /// Map key 1.
    pub value: Option<
        ::sce_forge_runtime::codec::Bounded<
            <S as ::sce_forge_runtime::codec::HoldsStr<ValueSubscribeValueField>>::Str,
            262144,
        >,
    >,
    /// Map key 2.
    pub session_key: Option<
        ::sce_forge_runtime::codec::Bounded<
            <S as ::sce_forge_runtime::codec::HoldsBytes<ValueSubscribeSessionKeyField>>::Bytes,
            256,
        >,
    >,
    /// Map key 3.
    pub generation: Option<
        ::sce_forge_runtime::codec::Bounded<
            <S as ::sce_forge_runtime::codec::HoldsBytes<ValueSubscribeGenerationField>>::Bytes,
            16,
            16,
        >,
    >,
    /// Map key 4.
    pub version: Option<u64>,
    /// Map key 5.
    pub after: Option<
        ::sce_forge_runtime::codec::Bounded<
            <S as ::sce_forge_runtime::codec::HoldsBytes<ValueSubscribeAfterField>>::Bytes,
            16777216,
        >,
    >,
}

#[allow(dead_code)]
impl<'a> ValueSubscribe<'a> {
    /// Deep-copy this view into an owned, lifetime-free [`ValueSubscribeOwned`]
    /// held in the given storage profile. Call at a decode boundary when the
    /// decoded value must outlive the input buffer.
    ///
    /// Fallible for profile uniformity. Every string and byte string of this
    /// view is within its bounds, which its type holds (docs/adr/0077 §3), and
    /// the inline and growable profiles hold each at its bound, so the copy
    /// does not fail on them; a profile whose capacity is below a bound raises
    /// `CodecError::CapacityExceeded`.
    pub fn try_into_owned_in<S: ValueSubscribeFrom<'a>>(
        self,
    ) -> Result<ValueSubscribeOwned<S>, CodecError> {
        Ok(ValueSubscribeOwned {
            number: self.number,
            value: self
                .value
                .map(|held| held.store::<S, ValueSubscribeValueField>())
                .transpose()?,
            session_key: self
                .session_key
                .map(|held| held.store::<S, ValueSubscribeSessionKeyField>())
                .transpose()?,
            generation: self
                .generation
                .map(|held| held.store::<S, ValueSubscribeGenerationField>())
                .transpose()?,
            version: self.version,
            after: self
                .after
                .map(|held| held.store::<S, ValueSubscribeAfterField>())
                .transpose()?,
        })
    }

    /// The same projection at the build's default storage profile: growable
    /// where an allocator exists, inline on the heap-free tier.
    pub fn try_into_owned(self) -> Result<ValueSubscribeOwned, CodecError> {
        self.try_into_owned_in()
    }
}

#[allow(dead_code)]
impl<S: ValueSubscribeStorage> ValueSubscribeOwned<S> {
    /// Re-borrow this owned value back into the view: the inverse of
    /// `try_into_owned_in`. Each entry is read through
    /// [`ValueSubscribeSource`], so a string or a byte string is a re-borrow of
    /// the container that holds it and not a copy.
    pub fn as_borrowed(&self) -> ValueSubscribe<'_> {
        ValueSubscribe {
            number: <Self as ValueSubscribeSource>::number(self),
            value: <Self as ValueSubscribeSource>::value(self),
            session_key: <Self as ValueSubscribeSource>::session_key(self),
            generation: <Self as ValueSubscribeSource>::generation(self),
            version: <Self as ValueSubscribeSource>::version(self),
            after: <Self as ValueSubscribeSource>::after(self),
        }
    }

    /// Move this value to a different storage profile: growable to inline when
    /// handing it to a path that must not allocate, or inline to growable when it
    /// is leaving that path.
    ///
    /// A checked projection through the view, not a re-decode: the bytes are
    /// copied once and every destination capacity is enforced, so a value that
    /// cannot fit the target profile is rejected here rather than truncated.
    pub fn transcode_in<D: for<'x> ValueSubscribeFrom<'x>>(
        &self,
    ) -> Result<ValueSubscribeOwned<D>, CodecError> {
        self.as_borrowed().try_into_owned_in::<D>()
    }

    // Every string and byte string of an owned form is held within its bounds
    // (docs/adr/0077 §3), so the owned encode refuses what the view's does and
    // no more.

    /// Encode `self` into the caller-owned sink, straight from the owned fields:
    /// the bytes [`ValueSubscribe::encode`] writes for the value
    /// [`Self::as_borrowed`] gives, without the projection. The only error is
    /// the sink's own (docs/adr/0065).
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        ValueSubscribe::encode_form(self, w)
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
/// What a value of `ValueSubscribe` says: its entries. The count the map head holds
/// is not among them; `ValueSubscribe` counts the entries present
/// ([`ValueSubscribe::encode_form`]).
pub trait ValueSubscribeSource {
    /// The entry with key 0, required.
    fn number(&self) -> u64;
    /// The entry with key 1.
    fn value(&self) -> Option<::sce_forge_runtime::codec::Text<'_, 262144>>;
    /// The entry with key 2.
    fn session_key(&self) -> Option<::sce_forge_runtime::codec::Bytes<'_, 256>>;
    /// The entry with key 3.
    fn generation(&self) -> Option<::sce_forge_runtime::codec::Bytes<'_, 16, 16>>;
    /// The entry with key 4.
    fn version(&self) -> Option<u64>;
    /// The entry with key 5.
    fn after(&self) -> Option<::sce_forge_runtime::codec::Bytes<'_, 16777216>>;
}

impl<T: ValueSubscribeSource + ?Sized> ValueSubscribeSource for &T {
    fn number(&self) -> u64 {
        (**self).number()
    }
    fn value(&self) -> Option<::sce_forge_runtime::codec::Text<'_, 262144>> {
        (**self).value()
    }
    fn session_key(&self) -> Option<::sce_forge_runtime::codec::Bytes<'_, 256>> {
        (**self).session_key()
    }
    fn generation(&self) -> Option<::sce_forge_runtime::codec::Bytes<'_, 16, 16>> {
        (**self).generation()
    }
    fn version(&self) -> Option<u64> {
        (**self).version()
    }
    fn after(&self) -> Option<::sce_forge_runtime::codec::Bytes<'_, 16777216>> {
        (**self).after()
    }
}

impl<'a> ValueSubscribeSource for ValueSubscribe<'a> {
    fn number(&self) -> u64 {
        self.number
    }
    fn value(&self) -> Option<::sce_forge_runtime::codec::Text<'_, 262144>> {
        self.value
    }
    fn session_key(&self) -> Option<::sce_forge_runtime::codec::Bytes<'_, 256>> {
        self.session_key
    }
    fn generation(&self) -> Option<::sce_forge_runtime::codec::Bytes<'_, 16, 16>> {
        self.generation
    }
    fn version(&self) -> Option<u64> {
        self.version
    }
    fn after(&self) -> Option<::sce_forge_runtime::codec::Bytes<'_, 16777216>> {
        self.after
    }
}

impl<S: ValueSubscribeStorage> ValueSubscribeSource for ValueSubscribeOwned<S> {
    fn number(&self) -> u64 {
        self.number
    }
    fn value(&self) -> Option<::sce_forge_runtime::codec::Text<'_, 262144>> {
        self.value
            .as_ref()
            .map(::sce_forge_runtime::codec::Bounded::as_text)
    }
    fn session_key(&self) -> Option<::sce_forge_runtime::codec::Bytes<'_, 256>> {
        self.session_key
            .as_ref()
            .map(::sce_forge_runtime::codec::Bounded::as_bytes)
    }
    fn generation(&self) -> Option<::sce_forge_runtime::codec::Bytes<'_, 16, 16>> {
        self.generation
            .as_ref()
            .map(::sce_forge_runtime::codec::Bounded::as_bytes)
    }
    fn version(&self) -> Option<u64> {
        self.version
    }
    fn after(&self) -> Option<::sce_forge_runtime::codec::Bytes<'_, 16777216>> {
        self.after
            .as_ref()
            .map(::sce_forge_runtime::codec::Bounded::as_bytes)
    }
}

#[allow(dead_code)]
impl<'a> ValueSubscribe<'a> {
    /// Encode what `src` says as one CBOR map into `w`: the entries present in
    /// ascending key order, every head in its shortest form. An entry past its
    /// declared bound is not one a value of it can break: the only error is
    /// the sink's (docs/adr/0065).
    pub fn encode_form<S: ValueSubscribeSource + ?Sized, K: SceSink>(
        src: &S,
        w: &mut K,
    ) -> Result<(), K::Error> {
        Self::write_source(src, w)
    }

    /// [`Self::encode_form`] without the pre-pass a parent has already made.
    #[doc(hidden)]
    pub fn write_source<S: ValueSubscribeSource + ?Sized, K: SceSink>(
        src: &S,
        w: &mut K,
    ) -> Result<(), K::Error> {
        let mut count: u64 = 1;
        if src.value().is_some() {
            count += 1;
        }
        if src.session_key().is_some() {
            count += 1;
        }
        if src.generation().is_some() {
            count += 1;
        }
        if src.version().is_some() {
            count += 1;
        }
        if src.after().is_some() {
            count += 1;
        }
        cbor::write_map_head(w, count)?;
        let v = src.number();
        cbor::write_uint(w, 0)?;
        cbor::write_uint(w, v)?;
        if let Some(v) = src.value() {
            cbor::write_uint(w, 1)?;
            cbor::write_text(w, v.into_inner().as_str())?;
        }
        if let Some(v) = src.session_key() {
            cbor::write_uint(w, 2)?;
            cbor::write_bytes(w, v.into_inner().as_slice())?;
        }
        if let Some(v) = src.generation() {
            cbor::write_uint(w, 3)?;
            cbor::write_bytes(w, v.into_inner().as_slice())?;
        }
        if let Some(v) = src.version() {
            cbor::write_uint(w, 4)?;
            cbor::write_uint(w, v)?;
        }
        if let Some(v) = src.after() {
            cbor::write_uint(w, 5)?;
            cbor::write_bytes(w, v.into_inner().as_slice())?;
        }
        Ok(())
    }

    /// The bytes [`Self::write_source`] writes for `src`, counted with
    /// nothing written.
    #[doc(hidden)]
    pub fn count_source<S: ValueSubscribeSource + ?Sized>(src: &S) -> usize {
        let mut _c = ::sce_forge_runtime::codec::CountSink::new();
        let Ok(()) = Self::write_source(src, &mut _c);
        _c.len()
    }
}

impl<'a, S: ValueSubscribeSource + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S>
    for ValueSubscribe<'a>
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
impl<'a> ValueSubscribe<'a> {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: ValueSubscribeSource + ?Sized>(
        src: &S,
    ) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: ValueSubscribeSource + ?Sized>(
        src: &S,
        window: &mut [u8],
    ) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        Self::write_source(src, &mut sink)?;
        Ok(sink.position())
    }
}
