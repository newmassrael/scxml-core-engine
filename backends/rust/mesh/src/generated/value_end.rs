// SCE-GENERATED — DO NOT EDIT
// source-hash: f0d93869070436b5bdc437f4c0e7a27c8034b0bb13fb624ec13b59718f983fb4
// source: value_end.scxml
#![doc = "SCE-MAP: value_end.scxml:9 :: _forge_body"]
// SCE-MAP: value_end.scxml:9 :: _forge_body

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

use super::value_end_reason;

/// One CBOR map (SCE_FORGE.md §4.6.1). Decode takes the keys in any order
/// and skips one this codec does not declare; encode writes the entries
/// present in ascending key order, every head in its shortest form.
// pub API: codecs are intended for cross-crate consumption (SCE_FORGE.md
// §6 codec), so an unused field is not dead code.
#[allow(dead_code)]
#[derive(Default, Debug, Clone, PartialEq)]
pub struct ValueEnd {
    /// Map key 0, required.
    pub number: u64,
    /// Map key 1, required.
    pub reason: value_end_reason::ValueEndReason,
}

/// What the codec's wire is written through, as every codec has: a map's value
/// stores nothing and takes no profile, so it is this type (docs/adr/0077 §7).
#[allow(dead_code)]
pub type ValueEndWire = ValueEnd;

#[allow(dead_code)]
impl ValueEnd {
    /// An instance with every entry at its type's [`Default`] and every
    /// optional entry absent — the infallible constructor every codec
    /// offers, as a positional one does.
    pub fn new() -> Self {
        Self::default()
    }

    /// Decode one map from `cursor`. On success the cursor advances past it;
    /// on any refusal the cursor is left untouched.
    pub fn decode(cursor: &mut SceCursor<'_>) -> Result<Self, CodecError> {
        let mut c = *cursor;
        let count = cbor::read_map_len(&mut c)?;
        let mut number: Option<u64> = None;
        let mut reason: Option<value_end_reason::ValueEndReason> = None;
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
                    if reason.is_some() {
                        return Err(CodecError::CborDuplicateKey);
                    }
                    reason = Some(
                        value_end_reason::ValueEndReason::from_underlying(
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
            reason: reason.ok_or(CodecError::CborRequiredKeyMissing)?,
        };
        // Only a map that decoded whole moves the cursor.
        *cursor = c;
        Ok(value)
    }

    /// [`Self::decode`] into a destination the caller owns, the one surface
    /// every codec offers so a codec that embeds this one decodes it where it
    /// will live. A map holds no bounded list to build in place, so this
    /// decodes and stores.
    pub fn decode_into(cursor: &mut SceCursor<'_>, _out: &mut Self) -> Result<(), CodecError> {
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

// ── Source (ADR 0058) ────────────────────────────────────────────────
/// What a value of `ValueEnd` says: its entries. The count the map head holds
/// is not among them; `ValueEnd` counts the entries present
/// ([`ValueEnd::encode_form`]).
pub trait ValueEndSource {
    /// The entry with key 0, required.
    fn number(&self) -> u64;
    /// The entry with key 1, required.
    fn reason(&self) -> value_end_reason::ValueEndReason;
}

impl<T: ValueEndSource + ?Sized> ValueEndSource for &T {
    fn number(&self) -> u64 {
        (**self).number()
    }
    fn reason(&self) -> value_end_reason::ValueEndReason {
        (**self).reason()
    }
}

impl ValueEndSource for ValueEnd {
    fn number(&self) -> u64 {
        self.number
    }
    fn reason(&self) -> value_end_reason::ValueEndReason {
        self.reason
    }
}

#[allow(dead_code)]
impl ValueEnd {
    /// Encode what `src` says as one CBOR map into `w`: the entries present in
    /// ascending key order, every head in its shortest form. An entry past its
    /// declared bound is not one a value of it can break: the only error is
    /// the sink's (docs/adr/0065).
    pub fn encode_form<S: ValueEndSource + ?Sized, K: SceSink>(
        src: &S,
        w: &mut K,
    ) -> Result<(), K::Error> {
        Self::write_source(src, w)
    }

    /// [`Self::encode_form`] without the pre-pass a parent has already made.
    #[doc(hidden)]
    pub fn write_source<S: ValueEndSource + ?Sized, K: SceSink>(
        src: &S,
        w: &mut K,
    ) -> Result<(), K::Error> {
        let count: u64 = 2;
        cbor::write_map_head(w, count)?;
        let v = src.number();
        cbor::write_uint(w, 0)?;
        cbor::write_uint(w, v)?;
        let v = src.reason();
        cbor::write_uint(w, 1)?;
        cbor::write_uint(w, u64::from(v.to_underlying()))?;
        Ok(())
    }

    /// The bytes [`Self::write_source`] writes for `src`, counted with
    /// nothing written.
    #[doc(hidden)]
    pub fn count_source<S: ValueEndSource + ?Sized>(src: &S) -> usize {
        let mut _c = ::sce_forge_runtime::codec::CountSink::new();
        let Ok(()) = Self::write_source(src, &mut _c);
        _c.len()
    }
}

impl<S: ValueEndSource + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S> for ValueEnd {
    type Error<E> = E;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error>
    where
        CodecError: From<K::Error>,
    {
        Self::write_source(src, w)
    }
}

#[allow(dead_code)]
impl ValueEnd {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: ValueEndSource + ?Sized>(
        src: &S,
    ) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: ValueEndSource + ?Sized>(
        src: &S,
        window: &mut [u8],
    ) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        Self::write_source(src, &mut sink)?;
        Ok(sink.position())
    }
}
