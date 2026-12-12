#![doc = "SCE-MAP: codec_zenoh_hello:41 :: _forge_body"]
// SCE-MAP: codec_zenoh_hello:41 :: _forge_body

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
use super::codec_zenoh_locator::CodecZenohLocatorView;

// pub API: codecs are intended for cross-crate consumption (SCE_FORGE.md
// §6 codec). The kind-agnostic conformance harness only references a
// subset of fixtures, so unused-but-pub fields/methods would otherwise
// trigger dead_code on every codec build.
use super::codec_zenoh_locator::CodecZenohLocatorOwned;
/// The field `zid` of `CodecZenohHello`, which a storage profile
/// answers for by this type.
#[allow(dead_code)]
pub struct CodecZenohHelloZidField;

impl ::sce_forge_runtime::codec::HoldsBytes<CodecZenohHelloZidField> for ::sce_forge_runtime::codec::Inline {
    type Bytes = ::sce_forge_runtime::codec::SceBytes<16, ::sce_forge_runtime::portable::Inline>;
}


/// The field `locators` of `CodecZenohHello`, which a storage profile
/// answers for by this type.
#[allow(dead_code)]
pub struct CodecZenohHelloLocatorsField;

// `Inline` does not answer for `locators`: the protocol states no bound of
// it, so it is held only by a profile whose container grows, or by a deployment
// that gives it a capacity (docs/adr/0077 §7).

/// What `CodecZenohHelloIn` and the codecs it holds ask of a storage profile.
#[allow(dead_code)]
pub trait CodecZenohHelloStorage: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsBytes<CodecZenohHelloZidField> + ::sce_forge_runtime::codec::HoldsList<CodecZenohHelloLocatorsField> + super::codec_zenoh_locator::CodecZenohLocatorStorage {}

impl<S: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsBytes<CodecZenohHelloZidField> + ::sce_forge_runtime::codec::HoldsList<CodecZenohHelloLocatorsField> + super::codec_zenoh_locator::CodecZenohLocatorStorage> CodecZenohHelloStorage for S {}

/// What `CodecZenohHelloIn<Lent<'a, D>>` asks of the profile `D`: how it holds
/// the lists of `CodecZenohHello` and of the codecs it holds, since the lent
/// form borrows every byte string and text from the frame (docs/adr/0077 §7).
#[allow(dead_code)]
pub trait CodecZenohHelloLentStorage: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecZenohHelloLocatorsField> + super::codec_zenoh_locator::CodecZenohLocatorLentStorage {}

impl<D: ::core::fmt::Debug + Clone + PartialEq + ::sce_forge_runtime::codec::HoldsList<CodecZenohHelloLocatorsField> + super::codec_zenoh_locator::CodecZenohLocatorLentStorage> CodecZenohHelloLentStorage for D {}

/// What a decode of a frame of the lifetime `'f` asks of a storage profile
/// beside CodecZenohHelloStorage: how it stores each field of that frame.
/// Where the build reads the value by its table, the profile also states
/// itself (CodecZenohHelloStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecZenohHelloFrom<'f>: CodecZenohHelloStorage + ::sce_forge_runtime::codec::StoresBytes<'f, CodecZenohHelloZidField> + super::codec_zenoh_locator::CodecZenohLocatorFrom<'f> {
    /// Read a `CodecZenohHelloIn` through `cursor` in the form the build
    /// gives it: by its table, or by its printed body.
    #[doc(hidden)]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, l: u8) -> CodecZenohHelloIn<Self>
    where
        Self: Sized;

    /// [`Self::read_by_form`] into `out`, which the read writes over.
    #[doc(hidden)]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecZenohHelloIn<Self>, l: u8)
    where
        Self: Sized;
}

impl<'f, S: CodecZenohHelloStorage + ::sce_forge_runtime::codec::StoresBytes<'f, CodecZenohHelloZidField> + super::codec_zenoh_locator::CodecZenohLocatorFrom<'f>> CodecZenohHelloFrom<'f> for S {
    #[inline]
    fn read_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, l: u8) -> CodecZenohHelloIn<S> {
        CodecZenohHelloIn::<S>::read(cursor, l)
    }

    #[inline]
    fn read_into_by_form(cursor: &mut ::sce_forge_runtime::codec::SceReader<'f>, out: &mut CodecZenohHelloIn<S>, l: u8) {
        CodecZenohHelloIn::<S>::read_into(cursor, out, l);
    }
}

/// What a table of `CodecZenohHelloIn`, or of a codec it holds, asks of a
/// storage profile beside CodecZenohHelloStorage: that the profile and the
/// container of each field state their layouts (docs/adr/0180, D2). The impls
/// that read and write a value by its table ask it, and no public signature
/// does; the profile holds every codec its build keeps printed without it.
#[allow(dead_code)]
pub trait CodecZenohHelloStated: CodecZenohHelloStorage + ::sce_forge_runtime::table::StatedProfile + ::sce_forge_runtime::table::StatesBytes<CodecZenohHelloZidField> + ::sce_forge_runtime::table::StatesList<CodecZenohHelloLocatorsField> + super::codec_zenoh_locator::CodecZenohLocatorStated {}

impl<S: CodecZenohHelloStorage + ::sce_forge_runtime::table::StatedProfile + ::sce_forge_runtime::table::StatesBytes<CodecZenohHelloZidField> + ::sce_forge_runtime::table::StatesList<CodecZenohHelloLocatorsField> + super::codec_zenoh_locator::CodecZenohLocatorStated> CodecZenohHelloStated for S {}

/// What an encode of `CodecZenohHelloIn` asks of a storage profile beside
/// CodecZenohHelloStorage: that each codec it holds is written at the profile
/// too, and where the build writes the value by its table, that the profile
/// states itself (CodecZenohHelloStated, docs/adr/0180, D2).
#[allow(dead_code)]
pub trait CodecZenohHelloWrite: CodecZenohHelloStorage + super::codec_zenoh_locator::CodecZenohLocatorWrite {
    /// Write `value` into `w` in the form the build gives it: by its table,
    /// or by its printed body, with the flags a parent sets where the codec
    /// has any (docs/adr/0180, D5).
    #[doc(hidden)]
    fn write_by_form<K: SceSink>(value: &CodecZenohHelloIn<Self>, w: &mut K) -> Result<(), K::Error>
    where
        Self: Sized;
}

impl<S: CodecZenohHelloStorage + super::codec_zenoh_locator::CodecZenohLocatorWrite> CodecZenohHelloWrite for S {
    #[inline]
    fn write_by_form<K: SceSink>(value: &CodecZenohHelloIn<S>, w: &mut K) -> Result<(), K::Error> {
        CodecZenohHelloWire::write_printed(value, w)
    }
}
// `CodecZenohHelloIn<S>` is the one value this codec has, at the storage
// profile `S` (docs/adr/0077 §7). `CodecZenohHello<'a>` is it on `Lent`, which
// borrows bytes and text from the frame, and `CodecZenohHelloOwned<S>` names it
// at a profile that holds them.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
pub struct CodecZenohHelloIn<S: CodecZenohHelloStorage> {
    pub version: u8,
    pub cbyte: u8,
    pub zid: ::sce_forge_runtime::codec::Bounded<<S as ::sce_forge_runtime::codec::HoldsBytes<CodecZenohHelloZidField>>::Bytes, 16, 1>,
    pub num_locators: ::sce_forge_runtime::codec::Maybe<u64>,
    pub locators: ::sce_forge_runtime::codec::Maybe<::sce_forge_runtime::codec::Bounded<<S as ::sce_forge_runtime::codec::HoldsList<CodecZenohHelloLocatorsField>>::List<CodecZenohLocatorOwned<S>>, { usize::MAX }>>,
}

// No eager form at the default profile: `Lent<'a>` holds each list as `Inline`
// does, and `Inline` holds no list whose protocol states no bound
// (docs/adr/0077 §7). Name the eager form at a profile that holds its lists,
// `CodecZenohHelloIn<Lent<'a, D>>`.

/// The value at a profile that holds its bytes and text, named
/// with the profile: the build's default on the heap-free tier is `Inline`, which
/// holds no field whose protocol states no bound (docs/adr/0077 §7).
#[allow(dead_code)]
pub type CodecZenohHelloOwned<S> = CodecZenohHelloIn<S>;

impl<S: CodecZenohHelloStorage> Default for CodecZenohHelloIn<S> {
    fn default() -> Self {
        Self {
            version: Default::default(),
            cbyte: Default::default(),
            zid: Default::default(),
            num_locators: Default::default(),
            locators: Default::default(),
        }
    }
}

// `CodecZenohHello` is not a table of its value's layout (docs/adr/0180, D1):
// its caller hands it flag inputs, which no table reads, so every build reads and writes it by its printed body.

#[allow(dead_code)]
impl<S: CodecZenohHelloStorage> CodecZenohHelloIn<S> {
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
    pub fn decode<'f>(cursor: &mut SceCursor<'f>, l: u8) -> Result<Self, CodecError> where S: CodecZenohHelloFrom<'f> {
        let mut _out = Self::default();
        Self::decode_into(cursor, &mut _out, l)?;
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
    pub fn decode_into<'f>(cursor: &mut SceCursor<'f>, _out: &mut Self, l: u8) -> Result<(), CodecError> where S: CodecZenohHelloFrom<'f> {
        cursor.read_frame(|cursor| Self::read_into(cursor, _out, l))
    }

    /// Read the frame through `cursor`, the frame's reader, into `_out`: every
    /// read total, each refusal recorded in the reader and the first of them
    /// the frame's verdict, which the reader says once the frame is read
    /// (docs/adr/0128). A codec that embeds or dispatches to this one reads it
    /// through its own reader, so one frame has one verdict, and through this
    /// one function, out of line where the set reads it from two sites or more
    /// so that no site holds a copy (docs/adr/0136, docs/adr/0137).
    pub fn read_into<'f>(cursor: &mut SceReader<'f>, _out: &mut Self, l: u8) where S: CodecZenohHelloFrom<'f> {
        // Declared-but-unconsumed flag inputs: defensive suppress per declared
        // `<sce:flag-input>` so codecs that haven't (yet) consumed an
        // input via `present-if` compile cleanly. The validator enforces
        // declaration; consumption is a per-codec design choice.
        let _ = l;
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
        let version = {
            let raw = cursor.take_array::<1>();
            raw[0]
        };
        let cbyte = {
            let raw = cursor.take_array::<1>();
            raw[0]
        };
        let zid = {
            let _len = (cbyte >> 4) & 0xF;
            let _n = cursor.settle((_len as usize).checked_add(1).ok_or(CodecError::LengthOutOfRange));
            cursor.take_slice(_n)
        };
        let zid = cursor.settle(::sce_forge_runtime::codec::Bounded::new(::sce_forge_runtime::codec::FrameBytes::new(zid)).ok_or(CodecError::LengthOutOfRange));
        let zid = cursor.hold(zid.store::<S, CodecZenohHelloZidField>());
        let num_locators = if (l & 0x01u8) != 0 {
            let _v = cursor.read_vle_u64();
            Some(_v)
        } else {
            None
        };
        if let Some(_n) = num_locators {
            cursor.hold_with(|cursor| _out.locators.get_or_insert_with(::sce_forge_runtime::codec::Unfilled::unfilled).refill(|_vec| {
                let mut _full = false;
                for _ in 0.._n {
                    if cursor.failed() { break; }
                    let _entry = CodecZenohLocatorOwned::<S>::read(cursor);
                    ::sce_forge_runtime::codec::push_keeping::<_, ::sce_forge_runtime::codec::NoKinds>(_vec, _entry, &mut _full);
                }
                if _full {
                    return Err(CodecError::CapacityExceeded);
                }
                Ok(())
            }));
        } else {
            _out.locators = Default::default();
        }
        _out.version = version;
        _out.cbyte = cbyte;
        _out.zid = zid;
        _out.num_locators = num_locators.into();

    }

    /// [`Self::read_into`] of a value of its own: a list's entry, which the
    /// list then holds.
    pub fn read<'f>(cursor: &mut SceReader<'f>, l: u8) -> Self where S: CodecZenohHelloFrom<'f> {
        let mut _out = Self::default();
        Self::read_into(cursor, &mut _out, l);
        _out
    }

    // RFC §synth-5-B flags primitive: per-bit-range accessors over
    // the carrier field. Single-bit (width=1) reads as bool; multi-bit
    // (width>=2) reads as the smallest unsigned integer that fits the
    // range. Setters mask + shift on the way in so out-of-range
    // callers can't corrupt sibling bits. Wire layout is unchanged —
    // the carrier still occupies its declared bytes.
    pub fn whatami(&self) -> u8 {
        self.cbyte & 0x03
    }

    pub fn set_whatami(&mut self, v: u8) {
        self.cbyte = (self.cbyte & !0x03) | (v & 0x03);
    }

    pub fn zid_len_m1(&self) -> u8 {
        (self.cbyte >> 4) & 0x0F
    }

    pub fn set_zid_len_m1(&mut self, v: u8) {
        self.cbyte = (self.cbyte & !0xF0) | ((v & 0x0F) << 4);
    }


    /// Encode `self` into the caller-owned sink. Every value has a frame
    /// (docs/adr/0065), so the only error is the sink's own:
    /// `CodecError::BufferOverflow` from a bounded sink when the destination
    /// has insufficient remaining capacity, and none from a sink that cannot
    /// refuse (`VecSink`, `CountSink`).
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> where S: CodecZenohHelloWrite {
        CodecZenohHelloWire::encode_form(self, w)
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
        pub fn encode_to_vec(&self) -> Vec<u8> where S: CodecZenohHelloWrite {
            let mut _sce_v: Vec<u8> = Vec::new();
            let Ok(()) = self.encode(&mut VecSink::new(&mut _sce_v));
            _sce_v
        }
    }
}

// ── Form (docs/adr/0180, D5) ─────────────────────────────────────────
/// The forms of `CodecZenohHello` its printed body writes, each read through these
/// accessors and written by the form the build gives the codec. A length,
/// a count or the flag a gated field is announced by is not among them;
/// the encode computes those from what is.
/// Sealed: the codec's own unit alone implements it, for its value, its view
/// and its parts, so no writer is generic over a consumer's type; a
/// consumer's value reaches the encode through [`CodecZenohHelloSource`], by filling the
/// parts ([`CodecZenohHelloParts::of`]).
#[doc(hidden)]
pub trait CodecZenohHelloForm: ::sce_forge_runtime::__private::Form {
    /// The `version` field.
    fn version(&self) -> u8;
    /// The `cbyte` field.
    fn cbyte(&self) -> u8;
    /// The `zid` field.
    fn zid(&self) -> ::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::ByteRun, 16, 1>;
    /// The `locators` field.
    fn locators(&self) -> Option<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_zenoh_locator::CodecZenohLocatorForm> + Clone, { usize::MAX }>>;

    /// Write the value into `w` by the form the build gives the codec: its
    /// printed body, or its table. A parent writes a value it holds
    /// through this, whatever form the value is in.
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error>;
}

impl<T: CodecZenohHelloForm + ?Sized> CodecZenohHelloForm for &T {
    fn version(&self) -> u8 {
        (**self).version()
    }
    fn cbyte(&self) -> u8 {
        (**self).cbyte()
    }
    fn zid(&self) -> ::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::ByteRun, 16, 1> {
        (**self).zid()
    }
    fn locators(&self) -> Option<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_zenoh_locator::CodecZenohLocatorForm> + Clone, { usize::MAX }>> {
        (**self).locators()
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        (**self).write_form(w)
    }
}

// ── Source (ADR 0058) ────────────────────────────────────────────────
/// What a value of `CodecZenohHello` says: its presented fields, each in the type
/// its parts hold it in.
/// A consumer's type implements it, and its value reaches the encode through
/// the parts it fills ([`CodecZenohHelloParts::of`]), the one way in. A length, a count or
/// the flag a gated field is announced by is not among them; the encode
/// computes those from what is.
pub trait CodecZenohHelloSource {
    /// The `version` field.
    fn version(&self) -> u8;
    /// The `cbyte` field.
    fn cbyte(&self) -> u8;
    /// The `zid` field.
    fn zid(&self) -> ::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameRun<'_>, 16, 1>;
    /// The `locators` field.
    fn locators(&self) -> Option<::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameSlice<'_, super::codec_zenoh_locator::CodecZenohLocatorParts<'_>>, { usize::MAX }>>;
}

/// A value of `CodecZenohHello` held in the types a caller already has, which the
/// encode alone reads (docs/adr/0180, D5): each list a slice of its
/// entries' parts within its bound, each body its own parts in place and
/// each byte string a run of slices. A consumer's value is read into it
/// by [`Self::of`], the one way it reaches the encode.
#[allow(dead_code)]
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CodecZenohHelloParts<'a> {
    /// The `version` field.
    pub version: u8,
    /// The `cbyte` field.
    pub cbyte: u8,
    /// The `zid` field.
    pub zid: ::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameRun<'a>, 16, 1>,
    /// The `locators` field.
    pub locators: ::sce_forge_runtime::codec::Maybe<::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameSlice<'a, super::codec_zenoh_locator::CodecZenohLocatorParts<'a>>, { usize::MAX }>>,
}

impl<'a> ::sce_forge_runtime::__private::Form for CodecZenohHelloParts<'a> {}

impl<'a> CodecZenohHelloForm for CodecZenohHelloParts<'a> {
    fn version(&self) -> u8 {
        self.version
    }
    fn cbyte(&self) -> u8 {
        self.cbyte
    }
    fn zid(&self) -> ::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::ByteRun, 16, 1> {
        self.zid
    }
    fn locators(&self) -> Option<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_zenoh_locator::CodecZenohLocatorForm> + Clone, { usize::MAX }>> {
        self.locators.as_option().map(|_l| _l.iter())
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecZenohHelloWire::write_printed(self, w)
    }
}

#[allow(dead_code)]
impl<'a> CodecZenohHelloParts<'a> {
    /// The parts of what `src` says, each accessor of [`CodecZenohHelloSource`] read
    /// once: the one way a consumer's value reaches the encode
    /// (docs/adr/0180, D5).
    pub fn of<S: CodecZenohHelloSource + ?Sized>(src: &'a S) -> Self {
        Self {
            version: src.version(),
            cbyte: src.cbyte(),
            zid: src.zid(),
            locators: src.locators().into(),
        }
    }

    /// Encode the parts into the caller-owned sink: the bytes the codec's
    /// `encode` writes for the value they hold, by the form the build gives
    /// the codec.
    pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecZenohHelloWire::encode_form(self, w)
    }
}

impl<S: CodecZenohHelloWrite> ::sce_forge_runtime::__private::Form for CodecZenohHelloOwned<S> {}

impl<S: CodecZenohHelloWrite> CodecZenohHelloForm for CodecZenohHelloOwned<S> {
    fn version(&self) -> u8 {
        self.version
    }
    fn cbyte(&self) -> u8 {
        self.cbyte
    }
    fn zid(&self) -> ::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::ByteRun, 16, 1> {
        self.zid.as_bytes()
    }
    fn locators(&self) -> Option<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_zenoh_locator::CodecZenohLocatorForm> + Clone, { usize::MAX }>> {
        self.locators.as_option().map(|_l| _l.list_iter())
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecZenohHelloWire::write_printed(self, w)
    }
}

impl<'a> ::sce_forge_runtime::__private::Form for CodecZenohHelloView<'a> {}

impl<'a> CodecZenohHelloForm for CodecZenohHelloView<'a> {
    fn version(&self) -> u8 {
        self.version
    }
    fn cbyte(&self) -> u8 {
        self.cbyte
    }
    fn zid(&self) -> ::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::ByteRun, 16, 1> {
        self.zid
    }
    fn locators(&self) -> Option<::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl super::codec_zenoh_locator::CodecZenohLocatorForm> + Clone, { usize::MAX }>> {
        self.locators.as_option().map(|_l| _l.iter())
    }
    #[inline]
    fn write_form<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
        CodecZenohHelloWire::write_printed(self, w)
    }
}

/// The codec `CodecZenohHello` itself: what writes a form of its value (its value,
/// its view or its parts, [`CodecZenohHelloParts`]), holding no value and naming no
/// storage profile. A parent and every form write through it, so a
/// profile that cannot hold some field is never asked for here
/// (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecZenohHelloWire;

#[allow(dead_code)]
impl CodecZenohHelloWire {
    /// Encode the value `src` holds into the caller-owned sink: the bytes
    /// `CodecZenohHello::encode` writes for it. A length, a count or a gate flag is
    /// computed from what
    /// `src` holds. Every value `src` can hold has a frame, so the
    /// only error is the sink's (docs/adr/0065).
    pub fn encode_form<S: CodecZenohHelloForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_printed(src, w)
    }

    /// The flag-input `L` that `src` says: set exactly when `locators` is present.
    /// A parent hands the decode this bit and derives it from here for the
    /// encode.
    pub fn input_l<S: CodecZenohHelloForm + ?Sized>(src: &S) -> bool {
        CodecZenohHelloForm::locators(src).is_some()
    }

    /// [`Self::encode_form`] without the guard a parent has already made.
    #[doc(hidden)]
    pub fn write_printed<S: CodecZenohHelloForm + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        let l: u8 = u8::from(CodecZenohHelloForm::locators(src).is_some());
        let _k_locators: usize = src.locators().map_or(0, |_l| _l.len());
        let _n_d_cbyte_zid_len_m1_0: usize = src.zid().len() - 1;
        let _f_d_num_locators: Option<usize> = if src.locators().is_some() { Some(_k_locators) } else { None };
        let _d_num_locators: u64 = ::sce_forge_runtime::codec::widen_usize(_f_d_num_locators.unwrap_or(0));
        let _v_cbyte_zid_len_m1: u8 = _n_d_cbyte_zid_len_m1_0 as u8;
        let _c_cbyte: u8 = (src.cbyte() & !0xF0) | (_v_cbyte_zid_len_m1 << 4);
        w.write_u8(src.version())?;
        w.write_u8(_c_cbyte)?;
        src.zid().write_to(w)?;
        if (l & 0x1) != 0 {
            w.write_vle_u64(_d_num_locators)?;
        }
        if let Some(_v) = src.locators() {
            for _e in _v {
                super::codec_zenoh_locator::CodecZenohLocatorForm::write_form(&_e, w)?;
            }
        }
        Ok(())
    }

    /// The bytes [`Self::encode_form`] writes for `src`, found without
    /// writing them: the sum of the widths of its fields, each codec it
    /// holds by its own `size_of` (docs/adr/0200).
    #[allow(unused_variables, unused_assignments)]
    pub fn size_of<S: CodecZenohHelloForm + ?Sized>(src: &S) -> usize {
        let mut _n: usize = 0;
        let l: u8 = u8::from(CodecZenohHelloForm::locators(src).is_some());
        let _k_locators: usize = src.locators().map_or(0, |_l| _l.len());
        let _n_d_cbyte_zid_len_m1_0: usize = src.zid().len() - 1;
        let _f_d_num_locators: Option<usize> = if src.locators().is_some() { Some(_k_locators) } else { None };
        let _d_num_locators: u64 = ::sce_forge_runtime::codec::widen_usize(_f_d_num_locators.unwrap_or(0));
        let _v_cbyte_zid_len_m1: u8 = _n_d_cbyte_zid_len_m1_0 as u8;
        let _c_cbyte: u8 = (src.cbyte() & !0xF0) | (_v_cbyte_zid_len_m1 << 4);
        _n += 2;
        _n += src.zid().len();
        if (l & 0x1) != 0 {
            _n += ::sce_forge_runtime::codec::vle_width(_d_num_locators, 64);
        }
        if let Some(_v) = src.locators() {
            for _e in _v {
                _n += super::codec_zenoh_locator::CodecZenohLocatorWire::size_of(&_e);
            }
        }
        _n
    }
}

impl<S: CodecZenohHelloForm + ?Sized> ::sce_forge_runtime::codec::SourceWrite<S> for CodecZenohHelloWire {
    type Error<E> = E;

    fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> where CodecError: From<K::Error> {
        <S as CodecZenohHelloForm>::write_form(src, w)
    }

    #[inline]
    fn size(src: &S) -> Result<usize, Self::Error<::core::convert::Infallible>> {
        Ok(Self::size_of(src))
    }
}

#[allow(dead_code)]
impl CodecZenohHelloWire {
    /// The size of the frame [`Self::encode_form`] writes for `src`, found
    /// with nothing written: the encode refuses no value, so neither does
    /// this. The result writes the frame into a window of exactly that size
    /// and cannot fail.
    pub fn measure<S: CodecZenohHelloForm + ?Sized>(src: &S) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {
        let Ok(measured) = ::sce_forge_runtime::codec::measure(src);
        measured
    }

    /// Write `src` into `window` in one pass and return the bytes it is, for a
    /// window as large as the caller can spare. On an error the window holds a
    /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].
    pub fn write_window<S: CodecZenohHelloForm + ?Sized>(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {
        let mut sink = ::sce_forge_runtime::codec::SliceSink::new(window);
        <S as CodecZenohHelloForm>::write_form(src, &mut sink)?;
        Ok(sink.position())
    }
}


// ── View (ADR 0049) ──────────────────────────────────────────────────
/// What a read of `CodecZenohHelloView` asks of the hook it shows each chain entry to
/// (docs/adr/0171): a `ChainHook` of the entry of every chain the read reaches, this
/// codec's and those of every codec it reads. Every type that is all of them is one,
/// `()` among them. The view's table shows each entry it reads to the `ChainHook` of
/// the entry's type, which the trait answers (docs/adr/0180, D4).
#[allow(dead_code)]
pub trait CodecZenohHelloHook<'f>: super::codec_zenoh_locator::CodecZenohLocatorHook<'f> {
    /// Whether the `ChainHook` of the type of `entry`, an entry the view's table
    /// reads, judges the entries of a chain by what it admits; `None` for an entry
    /// of a type no chain the read reaches holds.
    #[doc(hidden)]
    fn table_admits(&self, entry: &'static ::sce_forge_runtime::table::TableKey) -> Option<bool> {
        if let Some(admits) = <Self as super::codec_zenoh_locator::CodecZenohLocatorHook<'f>>::table_admits(self, entry) {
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
        if let Some(shown) = <Self as super::codec_zenoh_locator::CodecZenohLocatorHook<'f>>::show_table_entry(self, site, bytes, entry) {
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
        if let Some(set) = <Self as super::codec_zenoh_locator::CodecZenohLocatorHook<'f>>::table_admission(self, entry, site) {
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
        <Self as super::codec_zenoh_locator::CodecZenohLocatorHook<'f>>::table_refused(self, entry, site, refused)
    }
}

impl<'f, H: ?Sized> CodecZenohHelloHook<'f> for H where H: super::codec_zenoh_locator::CodecZenohLocatorHook<'f> {}

/// A `CodecZenohHelloHook` as the hook the table of `CodecZenohHelloView` shows each chain entry to
/// (docs/adr/0180, D4): each entry is shown to the `ChainHook` of its type, as the
/// printed read shows it, and judged by what its chain admits where that hook reads
/// as a participant.
#[allow(dead_code)]
pub struct CodecZenohHelloTableHook<'h, H: ?Sized>(pub &'h mut H);

impl<'f, H: ?Sized + CodecZenohHelloHook<'f>> ::sce_forge_runtime::table::TableHook<'f> for CodecZenohHelloTableHook<'_, H> {
    fn admits(&self, entry: &'static ::sce_forge_runtime::table::TableKey) -> bool {
        <H as CodecZenohHelloHook<'f>>::table_admits(self.0, entry).unwrap_or(true)
    }

    fn entry(
        &mut self,
        site: ::sce_forge_runtime::codec::ChainSite,
        bytes: &'f [u8],
        entry: ::sce_forge_runtime::table::ShownEntry<'_, 'f>,
    ) -> Result<(), ::sce_forge_runtime::codec::EntryRefused> {
        <H as CodecZenohHelloHook<'f>>::show_table_entry(self.0, site, bytes, entry).unwrap_or(Ok(()))
    }

    fn admission(
        &self,
        entry: &'static ::sce_forge_runtime::table::TableKey,
        site: ::sce_forge_runtime::codec::ChainSite,
    ) -> &'static ::sce_forge_runtime::codec::AdmissionSet {
        <H as CodecZenohHelloHook<'f>>::table_admission(self.0, entry, site)
            .unwrap_or(&::sce_forge_runtime::codec::AdmissionSet::DOCUMENT)
    }

    fn refused(
        &mut self,
        entry: &'static ::sce_forge_runtime::table::TableKey,
        site: ::sce_forge_runtime::codec::ChainSite,
        refused: ::sce_forge_runtime::codec::RefusedEntry,
    ) {
        <H as CodecZenohHelloHook<'f>>::table_refused(self.0, entry, site, refused);
    }
}

/// How a list of `CodecZenohHello` reads its entries when it carries nothing from one
/// entry to the next: one walk for every such list of every codec.
#[allow(dead_code)]
pub struct CodecZenohHelloWalk;

impl ::sce_forge_runtime::codec::ListWalk<1> for CodecZenohHelloWalk {
    type Entry<'b> = CodecZenohHelloView<'b>;

    #[inline(always)]
    fn read<'b>(_r: &mut SceReader<'b>, _a: &[u8; 1]) -> Self::Entry<'b> {
        CodecZenohHelloView::read_with(_r, _a[0], &mut ())
    }

    fn advance(_e: &Self::Entry<'_>, _s: &mut [u8; 1]) {  }
}

impl<'f, H: CodecZenohHelloHook<'f>> ::sce_forge_runtime::codec::ListWalkWith<'f, H, 1> for CodecZenohHelloWalk {
    #[inline(always)]
    fn read_with(_r: &mut SceReader<'f>, _a: &[u8; 1], _h: &mut H) -> Self::Entry<'f> {
        CodecZenohHelloView::read_with(_r, _a[0], _h)
    }
}

/// The number each carrier of `CodecZenohHello` holds, by its place among its
/// fields: what the scan of a chain of it reads its rule's ranges off
/// (docs/adr/0173).
impl<'a> ::sce_forge_runtime::codec::EntryCarriers for CodecZenohHelloView<'a> {
    #[inline]
    fn carrier(&self, field: u8) -> u64 {
        match field {
            1 => u64::from(self.cbyte),
            _ => 0,
        }
    }
}
// `CodecZenohHelloView` is what a decode of `CodecZenohHello` learned, not a
// copy of what the wire repeated: a scalar, a string or a bytes field is held
// as `CodecZenohHello` holds it, an embedded body or a variant arm as its
// own view, and a bounded list as the frame it was read from, how many entries
// it holds and what a walk needs to read them again (`ListView`). Its size
// depends on the number of fields and not on any `sce:max-count`, so moving
// one copies a few words however long its lists may be. `decode` refuses the
// frames `CodecZenohHello::decode` refuses, with the same error: the entries
// are decoded once to check them, and a walk afterwards cannot fail.
/// How `locators` reads its entries: the walk of every list of `CodecZenohLocatorView` that
/// carries nothing from one entry to the next.
#[allow(dead_code)]
pub type CodecZenohHelloLocatorsWalk = super::codec_zenoh_locator::CodecZenohLocatorWalk;

#[allow(dead_code)]
#[repr(C)]
#[derive(Default, Debug, Clone, PartialEq)]
pub struct CodecZenohHelloView<'a> {
    pub version: u8,
    pub cbyte: u8,
    pub zid: ::sce_forge_runtime::codec::Bytes<'a, 16, 1>,
    pub num_locators: ::sce_forge_runtime::codec::Maybe<u64>,
    pub locators: ::sce_forge_runtime::codec::Maybe<Bounded<ListView<'a, super::codec_zenoh_locator::CodecZenohLocatorWalk, 0>, { usize::MAX }>>,
}

#[allow(dead_code)]
impl<'a> CodecZenohHelloView<'a> {
    /// A view with every field at its own type's [`Default`]: the destination
    /// [`Self::decode_into`] fills.
    pub fn new() -> Self {
        Self::default()
    }

    /// Decode the next frame from `cursor`: the bytes, the bounds and the
    /// errors of [`CodecZenohHelloIn::decode`], held as a view. On success the
    /// cursor advances past the consumed bytes; on a refusal it does not move.
    /// The view is the value its read builds, answered as it is: no default of
    /// it is made first and copied over (docs/adr/0137).
    pub fn decode(cursor: &mut SceCursor<'a>, l: u8) -> Result<Self, CodecError> {
        cursor.read_frame(|cursor| Self::read(cursor, l))
    }

    /// [`Self::decode`] into a destination the caller owns, read where it
    /// stands ([`Self::read_into`]): no view is built elsewhere and copied in
    /// (docs/adr/0227). On `Err`, `_out` holds what the reads made of the
    /// frame and is not to be read.
    pub fn decode_into(cursor: &mut SceCursor<'a>, _out: &mut Self, l: u8) -> Result<(), CodecError> {
        cursor.read_frame(|cursor| Self::read_into(cursor, _out, l))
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
    pub fn read(cursor: &mut SceReader<'a>, l: u8) -> Self {
        let _hook = &mut ();
        // Declared-but-unconsumed flag inputs: defensive suppress per declared
        // `<sce:flag-input>` so codecs that haven't (yet) consumed an
        // input via `present-if` compile cleanly. The validator enforces
        // declaration; consumption is a per-codec design choice.
        let _ = l;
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
        let version = {
            let raw = cursor.take_array::<1>();
            raw[0]
        };
        let cbyte = {
            let raw = cursor.take_array::<1>();
            raw[0]
        };
        let zid = {
            let _len = (cbyte >> 4) & 0xF;
            let _n = cursor.settle((_len as usize).checked_add(1).ok_or(CodecError::LengthOutOfRange));
            cursor.take_slice(_n)
        };
        let zid = cursor.settle(::sce_forge_runtime::codec::Bounded::new(::sce_forge_runtime::codec::FrameBytes::new(zid)).ok_or(CodecError::LengthOutOfRange));
        let num_locators = if (l & 0x01u8) != 0 {
            let _v = cursor.read_vle_u64();
            Some(_v)
        } else {
            None
        };
        #[allow(clippy::needless_late_init)]
        let locators: Option<Bounded<ListView<'a, super::codec_zenoh_locator::CodecZenohLocatorWalk, 0>, { usize::MAX }>>;
        if let Some(_n) = num_locators {
            if _n > 4294967295 {
                cursor.fail(CodecError::TooManyElements);
            }
            let _rest = cursor.rest();
            let mut _count: u32 = 0;
            for _ in 0.._n {
                if cursor.failed() {
                    break;
                }
                if _count == 4294967295 {
                    cursor.fail(CodecError::TooManyElements);
                }
                CodecZenohLocatorView::read_with(cursor, _hook);
                _count += u32::from(!cursor.failed());
            }
            locators = cursor.settle(Bounded::new(ListView::new(_rest, _count, [])).ok_or(CodecError::TooManyElements).map(Some));
        } else {
            locators = None;
        }
        Self {
            version,
            cbyte,
            zid,
            num_locators: num_locators.into(),
            locators: locators.into(),
        }

    }

    /// [`Self::read`], under the name every view reads with a chain hook
    /// (docs/adr/0130): no read of this view reaches a chain, so `_hook` is
    /// shown nothing and the read is one body whatever the hook
    /// (docs/adr/0195).
    #[inline(always)]
    pub fn read_with<H: CodecZenohHelloHook<'a>>(cursor: &mut SceReader<'a>, l: u8, _hook: &mut H) -> Self {
        Self::read(cursor, l)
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
    pub fn read_into(cursor: &mut SceReader<'a>, _out: &mut Self, l: u8) {
        let _hook = &mut ();
        // Declared-but-unconsumed flag inputs: defensive suppress per declared
        // `<sce:flag-input>` so codecs that haven't (yet) consumed an
        // input via `present-if` compile cleanly. The validator enforces
        // declaration; consumption is a per-codec design choice.
        let _ = l;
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
        let version = {
            let raw = cursor.take_array::<1>();
            raw[0]
        };
        let cbyte = {
            let raw = cursor.take_array::<1>();
            raw[0]
        };
        let zid = {
            let _len = (cbyte >> 4) & 0xF;
            let _n = cursor.settle((_len as usize).checked_add(1).ok_or(CodecError::LengthOutOfRange));
            cursor.take_slice(_n)
        };
        let zid = cursor.settle(::sce_forge_runtime::codec::Bounded::new(::sce_forge_runtime::codec::FrameBytes::new(zid)).ok_or(CodecError::LengthOutOfRange));
        let num_locators = if (l & 0x01u8) != 0 {
            let _v = cursor.read_vle_u64();
            Some(_v)
        } else {
            None
        };
        #[allow(clippy::needless_late_init)]
        let locators: Option<Bounded<ListView<'a, super::codec_zenoh_locator::CodecZenohLocatorWalk, 0>, { usize::MAX }>>;
        if let Some(_n) = num_locators {
            if _n > 4294967295 {
                cursor.fail(CodecError::TooManyElements);
            }
            let _rest = cursor.rest();
            let mut _count: u32 = 0;
            for _ in 0.._n {
                if cursor.failed() {
                    break;
                }
                if _count == 4294967295 {
                    cursor.fail(CodecError::TooManyElements);
                }
                CodecZenohLocatorView::read_with(cursor, _hook);
                _count += u32::from(!cursor.failed());
            }
            locators = cursor.settle(Bounded::new(ListView::new(_rest, _count, [])).ok_or(CodecError::TooManyElements).map(Some));
        } else {
            locators = None;
        }
        _out.version = version;
        _out.cbyte = cbyte;
        _out.zid = zid;
        _out.num_locators = num_locators.into();
        _out.locators = locators.into();

    }

    /// [`Self::read_into`], under the name every view reads into its place
    /// with a chain hook: no read of this view reaches a chain, so `_hook` is
    /// shown nothing and the read is one body whatever the hook
    /// (docs/adr/0195, docs/adr/0227).
    #[inline(always)]
    pub fn read_into_with<H: CodecZenohHelloHook<'a>>(cursor: &mut SceReader<'a>, _out: &mut Self, l: u8, _hook: &mut H) {
        Self::read_into(cursor, _out, l);
    }

    /// [`Self::decode_into`] with each chain entry shown to `hook`
    /// ([`Self::read_into_with`]), read where `_out` stands
    /// (docs/adr/0227); the frame's verdict is the first refusal, the hook's
    /// among them.
    pub fn decode_with<H: CodecZenohHelloHook<'a>>(cursor: &mut SceCursor<'a>, _out: &mut Self, l: u8, hook: &mut H) -> Result<(), CodecError> {
        cursor.read_frame(|cursor| Self::read_into_with(cursor, _out, l, hook))
    }

    /// Fill `_out`, the builder form [`CodecZenohHelloIn`] a sender fills and
    /// encodes, with what this view says: every field, each embedded body, the
    /// variant arm, and each list entry as the walk yields it, built in the
    /// destination where it will live. Fails only where the destination cannot
    /// hold it, which a destination of the same declared bounds does.
    // The name every view's method has (ADR 0049), which borrows because a
    // view is read, not consumed. Clippy leaves an exported method's name
    // alone; a crate that includes this module privately is asked to rename
    // it, and the one name is what lets a codec reach every view it holds.
    #[allow(clippy::wrong_self_convention)]
    pub fn into_builder<D>(&self, _out: &mut CodecZenohHelloIn<::sce_forge_runtime::codec::Lent<'a, D>>) -> Result<(), CodecError> where D: CodecZenohHelloLentStorage {
        _out.version = self.version;
        _out.cbyte = self.cbyte;
        _out.zid = self.zid;
        _out.num_locators = self.num_locators.clone();
        match self.locators.as_option() {
            Some(_l) => _out.locators.get_or_insert_with(::sce_forge_runtime::codec::Unfilled::unfilled).refill(|_vec| {
                    for _e in _l.iter() {
                        ::sce_forge_runtime::codec::SceList::try_push(_vec, Default::default())?;
                        if let Some(_slot) = ::sce_forge_runtime::codec::SceList::last_mut(_vec) {
                            _e.into_builder(_slot)?;
                        }
                    }
                    Ok(())
                })?,
            None => _out.locators = Default::default(),
        }
        Ok(())
    }


    /// Encode what this view says into the caller-owned sink: the bytes
    /// [`CodecZenohHelloIn::encode`] writes for the value [`Self::into_builder`]
    /// fills, written straight from the view, walking each list, without the
    /// builder. It writes the canonical wire, not the frame the view was decoded
    /// from, so a frame `decode` accepted in a form that is not canonical is
    /// not passed on as it came.
    pub fn encode<S: SceSink>(&self, w: &mut S) -> Result<(), S::Error> {
        CodecZenohHelloWire::encode_form(self, w)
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

    pub fn whatami(&self) -> u8 {
        self.cbyte & 0x03
    }

    pub fn zid_len_m1(&self) -> u8 {
        (self.cbyte >> 4) & 0x0F
    }

}

// ── Owned projection (storage-parameterised native form) ─────────────
// `CodecZenohHello<'a>` above is a zero-copy view borrowing the decode
// buffer. Consumers that persist a decoded value beyond the buffer's
// lifetime — including the self-contained bounded-collection that stores
// elements by value — call `.try_into_owned()` for this lifetime-free
// `CodecZenohHelloOwned`. The rkyv-style Archived(borrowed) ↔ native
// (owned) split, both generated from the one SCXML source (SSOT).
//
// The owned form is parameterised by a storage profile rather than fixed at
// build-configuration time: `CodecZenohHelloOwned<Heap>` holds growable
// containers with the declared capacities advisory, `CodecZenohHelloOwned<Inline>`
// holds every field inline at its declared capacity and never allocates, and
// both exist in the same binary. `CodecZenohHelloOwned` alone is the build's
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
// `let v: CodecZenohHelloOwned = CodecZenohHelloOwned { .. };`
// — because the fields reach the profile through its associated container
// types, which cannot be run backwards to recover the profile from a value.
// Naming it once is also what lets each field's container infer, so no call
// site repeats a capacity. A capacity is not in this file at all except as
// what `Inline` holds: a deployment answers for the same tags from its own.

// The lent value at any profile `D` that holds its lists: what a decode of a
// frame gives where bytes and text borrow it, `CodecZenohHello<'a>` being it
// at `Inline` (docs/adr/0077 §7).
#[allow(dead_code)]
impl<'a, D> CodecZenohHelloIn<::sce_forge_runtime::codec::Lent<'a, D>> where D: CodecZenohHelloLentStorage {
    /// Deep-copy this borrowed zero-copy view into an owned, lifetime-free
    /// [`CodecZenohHelloOwned`] held in the given storage profile. Call at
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
    pub fn try_into_owned_in<S: CodecZenohHelloFrom<'a>>(self) -> Result<CodecZenohHelloOwned<S>, CodecError> {
        Ok(CodecZenohHelloOwned {
            version: self.version,
            cbyte: self.cbyte,
            zid: self.zid.store::<S, CodecZenohHelloZidField>()?,
            num_locators: self.num_locators,
            locators: ::sce_forge_runtime::codec::try_collect_optional(self.locators, |_e| _e.try_into_owned_in::<S>())?,
        })
    }

    // No projection at the build's default profile: on the heap-free tier
    // that is `Inline`, which holds no field whose protocol states no bound
    // (docs/adr/0077 §7). Name the profile, `try_into_owned_in::<S>()`.
}

#[allow(dead_code)]
impl<S: CodecZenohHelloStorage> CodecZenohHelloOwned<S> {
    /// Re-borrow this owned value back into the zero-copy borrowed view —
    /// the inverse of `try_into_owned_in`. `encode` lives only on the
    /// borrowed view (the owned form is read-only), so an owned consumer
    /// reaches it via `try_as_borrowed` then `encode` / `encode_to_vec`.
    /// Each field is projected by reference — a cheap re-borrow, not a copy.
    /// Fallible: a bounded `<sce:repeat>` / `<sce:tlv-chain>` list holding
    /// more than its declared `N` raises `CodecError::TooManyElements` — the
    /// same bound decode enforces. Only a growable profile can hold such a
    /// list; on the inline profile the source is already within bounds.
    pub fn try_as_borrowed(&self) -> Result<CodecZenohHelloIn<::sce_forge_runtime::codec::Lent<'_, S>>, CodecError> {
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
    pub fn try_as_borrowed_into<'o>(&'o self, _out: &mut CodecZenohHelloIn<::sce_forge_runtime::codec::Lent<'o, S>>) -> Result<(), CodecError> {
        _out.version = self.version;
        _out.cbyte = self.cbyte;
        _out.zid = self.zid.as_bytes();
        _out.num_locators = self.num_locators.clone();
        match self.locators.as_option() {
            Some(_l) => _out.locators.get_or_insert_with(::sce_forge_runtime::codec::Unfilled::unfilled).refill(|_d| ::sce_forge_runtime::codec::try_project_bounded_into(_d, _l.inner(), |_e| Ok(_e.as_borrowed())))?,
            None => _out.locators = Default::default(),
        }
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
    pub fn transcode_in<D: for<'x> CodecZenohHelloFrom<'x>>(&self) -> Result<CodecZenohHelloOwned<D>, CodecError> {
        self.try_as_borrowed()?.try_into_owned_in::<D>()
    }
}
