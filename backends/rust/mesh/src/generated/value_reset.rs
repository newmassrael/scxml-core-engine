// SCE-GENERATED — DO NOT EDIT
// source-hash: 1d7facf733aaf564d6d0db8214cbc748e5634938f39ddd56520700c9faaada5a
// source: value_reset.scxml
#![doc = "SCE-MAP: value_reset.scxml:17 :: _forge_body"]
// SCE-MAP: value_reset.scxml:17 :: _forge_body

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

use super::value_page;

/// One CBOR map (SCE_FORGE.md §4.6.1). Decode takes the keys in any order
/// and skips one this codec does not declare; encode writes the entries
/// present in ascending key order, every head in its shortest form.
// pub API: codecs are intended for cross-crate consumption (SCE_FORGE.md
// §6 codec), so an unused field is not dead code.
#[allow(dead_code)]
#[derive(Default, Debug, Clone, PartialEq)]
pub struct ValueReset<'a> {
    /// Map key 0, required.
    pub number: u64,
    /// Map key 1, required.
    pub generation: ::sce_forge_runtime::codec::Bytes<'a, 16, 16>,
    /// Map key 2, required.
    pub version: u64,
    /// Map key 3, required.
    pub first: u64,
    /// Map key 4.
    pub after: Option<::sce_forge_runtime::codec::Bytes<'a, 16777216>>,
    /// Map key 5.
    pub through: Option<::sce_forge_runtime::codec::Bytes<'a, 16777216>>,
    /// Map key 6, required.
    pub rows: ::sce_forge_runtime::codec::Bytes<'a, 16777216>,
    /// Map key 7, required.
    pub page: value_page::ValuePage,
}

/// What the codec's wire is written through, as every codec has: a map's value
/// stores nothing and takes no profile, so it is this type (docs/adr/0077 §7).
#[allow(dead_code)]
pub type ValueResetWire<'a> = ValueReset<'a>;

#[allow(dead_code)]
impl<'a> ValueReset<'a> {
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
        let mut generation: Option<::sce_forge_runtime::codec::Bytes<'a, 16, 16>> = None;
        let mut version: Option<u64> = None;
        let mut first: Option<u64> = None;
        let mut after: Option<::sce_forge_runtime::codec::Bytes<'a, 16777216>> = None;
        let mut through: Option<::sce_forge_runtime::codec::Bytes<'a, 16777216>> = None;
        let mut rows: Option<::sce_forge_runtime::codec::Bytes<'a, 16777216>> = None;
        let mut page: Option<value_page::ValuePage> = None;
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
                2 => {
                    // A key given twice is not one map entry.
                    if version.is_some() {
                        return Err(CodecError::CborDuplicateKey);
                    }
                    version = Some(cbor::read_uint(&mut c)?);
                }
                3 => {
                    // A key given twice is not one map entry.
                    if first.is_some() {
                        return Err(CodecError::CborDuplicateKey);
                    }
                    first = Some(cbor::read_uint(&mut c)?);
                }
                4 => {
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
                5 => {
                    // A key given twice is not one map entry.
                    if through.is_some() {
                        return Err(CodecError::CborDuplicateKey);
                    }
                    through = Some(
                        ::sce_forge_runtime::codec::Bounded::new(
                            ::sce_forge_runtime::codec::FrameBytes::new(cbor::read_bytes(
                                &mut c,
                                Some(16777216),
                            )?),
                        )
                        .ok_or(CodecError::CborOutOfRange)?,
                    );
                }
                6 => {
                    // A key given twice is not one map entry.
                    if rows.is_some() {
                        return Err(CodecError::CborDuplicateKey);
                    }
                    rows = Some(
                        ::sce_forge_runtime::codec::Bounded::new(
                            ::sce_forge_runtime::codec::FrameBytes::new(cbor::read_bytes(
                                &mut c,
                                Some(16777216),
                            )?),
                        )
                        .ok_or(CodecError::CborOutOfRange)?,
                    );
                }
                7 => {
                    // A key given twice is not one map entry.
                    if page.is_some() {
                        return Err(CodecError::CborDuplicateKey);
                    }
                    page = Some(
                        value_page::ValuePage::from_underlying(
                            cbor::read_uint(&mut c)?
                                .try_into()
                                .map_err(|_| CodecError::CborOutOfRange)?,
                        )
                        .ok_or(CodecError::UndeclaredEnumValue)?,
                    );
                }
                _ => cbor::skip(&mut c)?,
            }
        }
        let value = Self {
            number: number.ok_or(CodecError::CborRequiredKeyMissing)?,
            generation: generation.ok_or(CodecError::CborRequiredKeyMissing)?,
            version: version.ok_or(CodecError::CborRequiredKeyMissing)?,
            first: first.ok_or(CodecError::CborRequiredKeyMissing)?,
            after,
            through,
            rows: rows.ok_or(CodecError::CborRequiredKeyMissing)?,
            page: page.ok_or(CodecError::CborRequiredKeyMissing)?,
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
// `ValueReset<'a>` above decodes a string or a byte string to a view of
// the buffer it was read from. A consumer that keeps a decoded map past that
// buffer, as a broadcast log does when it hands a read back, calls
// `try_into_owned_in` for this lifetime-free `ValueResetOwned`, which copies
// each string and byte string into the storage profile's container for it.
//
// The profile is the one a positional codec's owned form takes:
// `ValueResetOwned<Heap>` grows its containers and treats each declared
// `sce:max-size` as advisory, `ValueResetOwned<Inline>` holds every entry
// inline at its declared capacity and never allocates, and
// `ValueResetOwned` alone is the build's default profile. This form exists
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
/// The field `generation` of `ValueReset`, which a storage profile
/// answers for by this type.
#[allow(dead_code)]
pub struct ValueResetGenerationField;

impl ::sce_forge_runtime::codec::HoldsBytes<ValueResetGenerationField>
    for ::sce_forge_runtime::codec::Inline
{
    type Bytes = ::sce_forge_runtime::codec::SceBytes<16, ::sce_forge_runtime::portable::Inline>;
}

/// The field `after` of `ValueReset`, which a storage profile
/// answers for by this type.
#[allow(dead_code)]
pub struct ValueResetAfterField;

impl ::sce_forge_runtime::codec::HoldsBytes<ValueResetAfterField>
    for ::sce_forge_runtime::codec::Inline
{
    type Bytes =
        ::sce_forge_runtime::codec::SceBytes<16777216, ::sce_forge_runtime::portable::Inline>;
}

/// The field `through` of `ValueReset`, which a storage profile
/// answers for by this type.
#[allow(dead_code)]
pub struct ValueResetThroughField;

impl ::sce_forge_runtime::codec::HoldsBytes<ValueResetThroughField>
    for ::sce_forge_runtime::codec::Inline
{
    type Bytes =
        ::sce_forge_runtime::codec::SceBytes<16777216, ::sce_forge_runtime::portable::Inline>;
}

/// The field `rows` of `ValueReset`, which a storage profile
/// answers for by this type.
#[allow(dead_code)]
pub struct ValueResetRowsField;

impl ::sce_forge_runtime::codec::HoldsBytes<ValueResetRowsField>
    for ::sce_forge_runtime::codec::Inline
{
    type Bytes =
        ::sce_forge_runtime::codec::SceBytes<16777216, ::sce_forge_runtime::portable::Inline>;
}

/// What `ValueResetIn` and the codecs it holds ask of a storage profile.
#[allow(dead_code)]
pub trait ValueResetStorage:
    ::core::fmt::Debug
    + Clone
    + PartialEq
    + ::sce_forge_runtime::codec::HoldsBytes<ValueResetGenerationField>
    + ::sce_forge_runtime::codec::HoldsBytes<ValueResetAfterField>
    + ::sce_forge_runtime::codec::HoldsBytes<ValueResetThroughField>
    + ::sce_forge_runtime::codec::HoldsBytes<ValueResetRowsField>
{
}

impl<
        S: ::core::fmt::Debug
            + Clone
            + PartialEq
            + ::sce_forge_runtime::codec::HoldsBytes<ValueResetGenerationField>
            + ::sce_forge_runtime::codec::HoldsBytes<ValueResetAfterField>
            + ::sce_forge_runtime::codec::HoldsBytes<ValueResetThroughField>
            + ::sce_forge_runtime::codec::HoldsBytes<ValueResetRowsField>,
    > ValueResetStorage for S
{
}

/// What `ValueResetIn<Lent<'a, D>>` asks of the profile `D`: how it holds
/// the lists of `ValueReset` and of the codecs it holds, since the lent
/// form borrows every byte string and text from the frame (docs/adr/0077 §7).
#[allow(dead_code)]
pub trait ValueResetLentStorage: ::core::fmt::Debug + Clone + PartialEq {}

impl<D: ::core::fmt::Debug + Clone + PartialEq> ValueResetLentStorage for D {}

/// What a decode of a frame of the lifetime `'f` asks of a storage profile
/// beside ValueResetStorage: how it stores each field of that frame.
#[allow(dead_code)]
pub trait ValueResetFrom<'f>:
    ValueResetStorage
    + ::sce_forge_runtime::codec::StoresBytes<'f, ValueResetGenerationField>
    + ::sce_forge_runtime::codec::StoresBytes<'f, ValueResetAfterField>
    + ::sce_forge_runtime::codec::StoresBytes<'f, ValueResetThroughField>
    + ::sce_forge_runtime::codec::StoresBytes<'f, ValueResetRowsField>
{
}

impl<
        'f,
        S: ValueResetStorage
            + ::sce_forge_runtime::codec::StoresBytes<'f, ValueResetGenerationField>
            + ::sce_forge_runtime::codec::StoresBytes<'f, ValueResetAfterField>
            + ::sce_forge_runtime::codec::StoresBytes<'f, ValueResetThroughField>
            + ::sce_forge_runtime::codec::StoresBytes<'f, ValueResetRowsField>,
    > ValueResetFrom<'f> for S
{
}

/// What a table of `ValueResetIn`, or of a codec it holds, asks of a
/// storage profile beside ValueResetStorage: that the profile and the
/// container of each field state their layouts (docs/adr/0180, D2). The impls
/// that read and write a value by its table ask it, and no public signature
/// does; the profile holds every codec its build keeps printed without it.
#[allow(dead_code)]
pub trait ValueResetStated:
    ValueResetStorage
    + ::sce_forge_runtime::table::StatedProfile
    + ::sce_forge_runtime::table::StatesBytes<ValueResetGenerationField>
    + ::sce_forge_runtime::table::StatesBytes<ValueResetAfterField>
    + ::sce_forge_runtime::table::StatesBytes<ValueResetThroughField>
    + ::sce_forge_runtime::table::StatesBytes<ValueResetRowsField>
{
}

impl<
        S: ValueResetStorage
            + ::sce_forge_runtime::table::StatedProfile
            + ::sce_forge_runtime::table::StatesBytes<ValueResetGenerationField>
            + ::sce_forge_runtime::table::StatesBytes<ValueResetAfterField>
            + ::sce_forge_runtime::table::StatesBytes<ValueResetThroughField>
            + ::sce_forge_runtime::table::StatesBytes<ValueResetRowsField>,
    > ValueResetStated for S
{
}

// Same pub-API policy as the view above: the owned form and its projections are
// cross-crate surface, and which of them a given in-repo fixture calls says
// nothing about their value.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq)]
pub struct ValueResetOwned<S: ValueResetStorage = ::sce_forge_runtime::codec::DefaultStorage> {
    /// Map key 0, required.
    pub number: u64,
    /// Map key 1, required.
    pub generation: ::sce_forge_runtime::codec::Bounded<
        <S as ::sce_forge_runtime::codec::HoldsBytes<ValueResetGenerationField>>::Bytes,
        16,
        16,
    >,
    /// Map key 2, required.
    pub version: u64,
    /// Map key 3, required.
    pub first: u64,
    /// Map key 4.
    pub after: Option<
        ::sce_forge_runtime::codec::Bounded<
            <S as ::sce_forge_runtime::codec::HoldsBytes<ValueResetAfterField>>::Bytes,
            16777216,
        >,
    >,
    /// Map key 5.
    pub through: Option<
        ::sce_forge_runtime::codec::Bounded<
            <S as ::sce_forge_runtime::codec::HoldsBytes<ValueResetThroughField>>::Bytes,
            16777216,
        >,
    >,
    /// Map key 6, required.
    pub rows: ::sce_forge_runtime::codec::Bounded<
        <S as ::sce_forge_runtime::codec::HoldsBytes<ValueResetRowsField>>::Bytes,
        16777216,
    >,
    /// Map key 7, required.
    pub page: value_page::ValuePage,
}

#[allow(dead_code)]
impl<'a> ValueReset<'a> {
    /// Deep-copy this view into an owned, lifetime-free [`ValueResetOwned`]
    /// held in the given storage profile. Call at a decode boundary when the
    /// decoded value must outlive the input buffer.
    ///
    /// Fallible for profile uniformity. Every string and byte string of this
    /// view is within its bounds, which its type holds (docs/adr/0077 §3), and
    /// the inline and growable profiles hold each at its bound, so the copy
    /// does not fail on them; a profile whose capacity is below a bound raises
    /// `CodecError::CapacityExceeded`.
    pub fn try_into_owned_in<S: ValueResetFrom<'a>>(
        self,
    ) -> Result<ValueResetOwned<S>, CodecError> {
        Ok(ValueResetOwned {
            number: self.number,
            generation: self.generation.store::<S, ValueResetGenerationField>()?,
            version: self.version,
            first: self.first,
            after: self
                .after
                .map(|held| held.store::<S, ValueResetAfterField>())
                .transpose()?,
            through: self
                .through
                .map(|held| held.store::<S, ValueResetThroughField>())
                .transpose()?,
            rows: self.rows.store::<S, ValueResetRowsField>()?,
            page: self.page,
        })
    }

    /// The same projection at the build's default storage profile: growable
    /// where an allocator exists, inline on the heap-free tier.
    pub fn try_into_owned(self) -> Result<ValueResetOwned, CodecError> {
        self.try_into_owned_in()
    }
}

#[allow(dead_code)]
impl<S: ValueResetStorage> ValueResetOwned<S> {
    /// Re-borrow this owned value back into the view: the inverse of
    /// `try_into_owned_in`. Each entry is read through
    /// [`ValueResetSource`], so a string or a byte string is a re-borrow of
    /// the container that holds it and not a copy.
    pub fn as_borrowed(&self) -> ValueReset<'_> {
        ValueReset {
            number: <Self as ValueResetSource>::number(self),
            generation: <Self as ValueResetSource>::generation(self),
            version: <Self as ValueResetSource>::version(self),
            first: <Self as ValueResetSource>::first(self),
            after: <Self as ValueResetSource>::after(self),
            through: <Self as ValueResetSource>::through(self),
            rows: <Self as ValueResetSource>::rows(self),
            page: <Self as ValueResetSource>::page(self),
        }
    }

    /// Move this value to a different storage profile: growable to inline when
    /// handing it to a path that must not allocate, or inline to growable when it
    /// is leaving that path.
    ///
    /// A checked projection through the view, not a re-decode: the bytes are
    /// copied once and every destination capacity is enforced, so a value that
    /// cannot fit the target profile is rejected here rather than truncated.
    pub fn transcode_in<D: for<'x> ValueResetFrom<'x>>(
        &self,
    ) -> Result<ValueResetOwned<D>, CodecError> {
        self.as_borrowed().try_into_owned_in::<D>()
    }

    // Every string and byte string of an owned form is held within its bounds
    // (docs/adr/0077 §3), so the owned encode refuses what the view's does and
    // no more.

    /// Encode `self` into the caller-owned sink, straight from the owned fields:
    /// the bytes [`ValueReset::encode`] writes for the value
    /// [`Self::as_borrowed`] gives, without the projection. The only error is
    /// the sink's own (docs/adr/0065).
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        ValueReset::encode_form(self, w)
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
/// What a value of `ValueReset` says: its entries. The count the map head holds
/// is not among them; `ValueReset` counts the entries present
/// ([`ValueReset::encode_form`]).
pub trait ValueResetSource {
    /// The entry with key 0, required.
    fn number(&self) -> u64;
    /// The entry with key 1, required.
    fn generation(&self) -> ::sce_forge_runtime::codec::Bytes<'_, 16, 16>;
    /// The entry with key 2, required.
    fn version(&self) -> u64;
    /// The entry with key 3, required.
    fn first(&self) -> u64;
    /// The entry with key 4.
    fn after(&self) -> Option<::sce_forge_runtime::codec::Bytes<'_, 16777216>>;
    /// The entry with key 5.
    fn through(&self) -> Option<::sce_forge_runtime::codec::Bytes<'_, 16777216>>;
    /// The entry with key 6, required.
    fn rows(&self) -> ::sce_forge_runtime::codec::Bytes<'_, 16777216>;
    /// The entry with key 7, required.
    fn page(&self) -> value_page::ValuePage;
}

impl<T: ValueResetSource + ?Sized> ValueResetSource for &T {
    fn number(&self) -> u64 {
        (**self).number()
    }
    fn generation(&self) -> ::sce_forge_runtime::codec::Bytes<'_, 16, 16> {
        (**self).generation()
    }
    fn version(&self) -> u64 {
        (**self).version()
    }
    fn first(&self) -> u64 {
        (**self).first()
    }
    fn after(&self) -> Option<::sce_forge_runtime::codec::Bytes<'_, 16777216>> {
        (**self).after()
    }
    fn through(&self) -> Option<::sce_forge_runtime::codec::Bytes<'_, 16777216>> {
        (**self).through()
    }
    fn rows(&self) -> ::sce_forge_runtime::codec::Bytes<'_, 16777216> {
        (**self).rows()
    }
    fn page(&self) -> value_page::ValuePage {
        (**self).page()
    }
}

impl<'a> ValueResetSource for ValueReset<'a> {
    fn number(&self) -> u64 {
        self.number
    }
    fn generation(&self) -> ::sce_forge_runtime::codec::Bytes<'_, 16, 16> {
        self.generation
    }
    fn version(&self) -> u64 {
        self.version
    }
    fn first(&self) -> u64 {
        self.first
    }
    fn after(&self) -> Option<::sce_forge_runtime::codec::Bytes<'_, 16777216>> {
        self.after
    }
    fn through(&self) -> Option<::sce_forge_runtime::codec::Bytes<'_, 16777216>> {
        self.through
    }
    fn rows(&self) -> ::sce_forge_runtime::codec::Bytes<'_, 16777216> {
        self.rows
    }
    fn page(&self) -> value_page::ValuePage {
        self.page
    }
}

impl<S: ValueResetStorage> ValueResetSource for ValueResetOwned<S> {
    fn number(&self) -> u64 {
        self.number
    }
    fn generation(&self) -> ::sce_forge_runtime::codec::Bytes<'_, 16, 16> {
        ::sce_forge_runtime::codec::Bounded::as_bytes(&self.generation)
    }
    fn version(&self) -> u64 {
        self.version
    }
    fn first(&self) -> u64 {
        self.first
    }
    fn after(&self) -> Option<::sce_forge_runtime::codec::Bytes<'_, 16777216>> {
        self.after
            .as_ref()
            .map(::sce_forge_runtime::codec::Bounded::as_bytes)
    }
    fn through(&self) -> Option<::sce_forge_runtime::codec::Bytes<'_, 16777216>> {
        self.through
            .as_ref()
            .map(::sce_forge_runtime::codec::Bounded::as_bytes)
    }
    fn rows(&self) -> ::sce_forge_runtime::codec::Bytes<'_, 16777216> {
        ::sce_forge_runtime::codec::Bounded::as_bytes(&self.rows)
    }
    fn page(&self) -> value_page::ValuePage {
        self.page
    }
}

#[allow(dead_code)]
impl<'a> ValueReset<'a> {
    /// Encode what `src` says as one CBOR map into `w`: the entries present in
    /// ascending key order, every head in its shortest form. An entry past its
    /// declared bound is not one a value of it can break: the only error is
    /// the sink's (docs/adr/0065).
    pub fn encode_form<S: ValueResetSource + ?Sized, K: SceSink>(
        src: &S,
        w: &mut K,
    ) -> Result<(), K::Error> {
        Self::write_source(src, w)
    }

    /// [`Self::encode_form`] without the pre-pass a parent has already made.
    #[doc(hidden)]
    pub fn write_source<S: ValueResetSource + ?Sized, K: SceSink>(
        src: &S,
        w: &mut K,
    ) -> Result<(), K::Error> {
        let mut count: u64 = 6;
        if src.after().is_some() {
            count += 1;
        }
        if src.through().is_some() {
            count += 1;
        }
        cbor::write_map_head(w, count)?;
        let v = src.number();
        cbor::write_uint(w, 0)?;
        cbor::write_uint(w, v)?;
        let v = src.generation();
        cbor::write_uint(w, 1)?;
        cbor::write_bytes(w, v.into_inner().as_slice())?;
        let v = src.version();
        cbor::write_uint(w, 2)?;
        cbor::write_uint(w, v)?;
        let v = src.first();
        cbor::write_uint(w, 3)?;
        cbor::write_uint(w, v)?;
        if let Some(v) = src.after() {
            cbor::write_uint(w, 4)?;
            cbor::write_bytes(w, v.into_inner().as_slice())?;
        }
        if let Some(v) = src.through() {
            cbor::write_uint(w, 5)?;
            cbor::write_bytes(w, v.into_inner().as_slice())?;
        }
        let v = src.rows();
        cbor::write_uint(w, 6)?;
        cbor::write_bytes(w, v.into_inner().as_slice())?;
        let v = src.page();
        cbor::write_uint(w, 7)?;
        cbor::write_uint(w, u64::from(v.to_underlying()))?;
        Ok(())
    }

    /// The bytes [`Self::write_source`] writes for `src`, counted with
    /// nothing written.
    #[doc(hidden)]
    pub fn count_source<S: ValueResetSource + ?Sized>(src: &S) -> usize {
        let mut _c = ::sce_forge_runtime::codec::CountSink::new();
        let Ok(()) = Self::write_source(src, &mut _c);
        _c.len()
    }
}

impl<'a, S: ValueResetSource + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S>
    for ValueReset<'a>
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
impl<'a> ValueReset<'a> {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: ValueResetSource + ?Sized>(
        src: &S,
    ) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: ValueResetSource + ?Sized>(
        src: &S,
        window: &mut [u8],
    ) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        Self::write_source(src, &mut sink)?;
        Ok(sink.position())
    }
}
