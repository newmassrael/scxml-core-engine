// SCE-MAP: codec_quic_varint_positions:22 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.codec_quic_varint_positions

import com.sce.forge.runtime.CodecError
import com.sce.forge.runtime.Decoded
import com.sce.forge.runtime.MutableListSink
import com.sce.forge.runtime.SceCursor
import com.sce.forge.runtime.SceSink
import com.sce.generated.codec_repeat_elem.*
import com.sce.generated.codec_variant_session_open.*
import com.sce.generated.codec_variant_session_close.*
import kotlin.jvm.JvmInline

// RFC §synth-5-B variant primitive: discriminated-union body for the
// codec's tag-field suffix. Each arm wraps an imported codec's decoded
// value; the optional Default arm preserves the runtime tag value
// alongside its catch-all body. Arm body types are referenced by FQN
// (defensive — wildcard imports could otherwise surface an ambiguity if
// two imported codecs declare same-named inner classes).
sealed class CodecQuicVarintPositionsVariant {
    data class CodecVariantSessionOpen(val body: com.sce.generated.codec_variant_session_open.CodecVariantSessionOpenSource) : CodecQuicVarintPositionsVariant()
    data class CodecVariantSessionClose(val body: com.sce.generated.codec_variant_session_close.CodecVariantSessionCloseSource) : CodecQuicVarintPositionsVariant()
    data class Default(val tag: CodecQuicVarintPositionsUnknownTag, val body: com.sce.generated.codec_variant_session_close.CodecVariantSessionCloseSource) : CodecQuicVarintPositionsVariant()
}

/// The `payload` element of [CodecQuicVarintPositions], 0 to 100 bytes, held to that bound where a
/// value of it is made (docs/adr/0077 §3, docs/adr/0081 §2): its constructor is
/// private and [of] makes a value only of bytes within the bound. The value it
/// holds cannot change after, so a value holds its bound for as long as it lives.
@JvmInline
value class CodecQuicVarintPositionsPayloadBytes private constructor(val bytes: ByteArray) {
    companion object {
        /// The fewest bytes a value holds.
        const val LEAST: Int = 0

        /// The most bytes a value holds.
        const val MOST: Int = 100

        /// `bytes` as a value of the bound, or `null` where it lies outside it.
        fun of(bytes: ByteArray): CodecQuicVarintPositionsPayloadBytes? =
            if (bytes.size <= MOST) CodecQuicVarintPositionsPayloadBytes(bytes) else null

        /// The fewest bytes the bound holds, each zero: what a value made by
        /// default holds.
        fun fewest(): CodecQuicVarintPositionsPayloadBytes = CodecQuicVarintPositionsPayloadBytes(ByteArray(LEAST))
    }
}

/// The `items` element of [CodecQuicVarintPositions], 0 to 4 entries, held to that bound where a
/// value of it is made (docs/adr/0065 §6 R2, docs/adr/0081 §2): its constructor is
/// private and [of] makes a value only of entries within the bound, which it
/// copies, so no list it was made of can grow it past its bound after.
@JvmInline
value class CodecQuicVarintPositionsItemsList private constructor(val entries: List<CodecRepeatElemSource>) : com.sce.forge.runtime.Counted {
    /// How many entries the list holds, the count a frame writes of it.
    override val size: Int
        get() = entries.size

    companion object {
        /// The most entries a value holds.
        const val MOST: Int = 4

        /// `entries` as a value of the bound, or `null` where they lie outside it.
        fun of(entries: List<CodecRepeatElemSource>): CodecQuicVarintPositionsItemsList? =
            if (entries.size <= MOST) CodecQuicVarintPositionsItemsList(entries.toList()) else null

        /// No entry: what a value made by default holds.
        fun fewest(): CodecQuicVarintPositionsItemsList = CodecQuicVarintPositionsItemsList(emptyList())
    }
}

/// The tag the catch-all arm of [CodecQuicVarintPositions]'s variant holds: one the bits
/// the tag is read from hold and no arm names, held to that where a value of
/// it is made (docs/adr/0065 §6 R3, docs/adr/0081 §2), so the catch-all a value
/// holds is written and read back as the catch-all.
@JvmInline
value class CodecQuicVarintPositionsUnknownTag private constructor(val tag: UInt) {
    /// The tag as a `ULong`, the type an encode derives a tag in.
    val wide: ULong
        get() = tag.toULong()

    companion object {
        /// `tag` as a value of the catch-all, or `null` where an arm names it or the
        /// bits the tag is read from do not hold it.
        fun of(tag: UInt): CodecQuicVarintPositionsUnknownTag? =
            when (tag) {
                0x1u, 0x4000u -> null
                else -> CodecQuicVarintPositionsUnknownTag(tag)
            }

        /// The least tag no arm names: what a catch-all made by default holds.
        fun fewest(): CodecQuicVarintPositionsUnknownTag = CodecQuicVarintPositionsUnknownTag(0x0u)
    }
}

/// The elements a value of [CodecQuicVarintPositions] presents, which its encode reads
/// (docs/adr/0081 §2): any object that presents them is a source of it, which
/// [CodecQuicVarintPositions.encodeSource] writes. The encode derives every other element
/// of the frame.
interface CodecQuicVarintPositionsSource {
    val offset: ULong
    val payload: CodecQuicVarintPositionsPayloadBytes
    val items: CodecQuicVarintPositionsItemsList
    val inner: CodecRepeatElemSource
    val body: CodecQuicVarintPositionsVariant
}

// Default-valued primary constructor: the generated procedure_l2 code
// holds codec instances as owned members and initializes them with
// `CodecQuicVarintPositions()` before any encode()/decode() call. Each default
// is a value of that field's own type, which decode() then fills in on
// success — the carrier's zero for a number, and for an enum the first
// variant its document declares, since a closed set does not hold a
// value it never declared.
data class CodecQuicVarintPositions(
    override var offset: ULong = 0uL,
    override var payload: CodecQuicVarintPositionsPayloadBytes = CodecQuicVarintPositionsPayloadBytes.fewest(),
    override var items: CodecQuicVarintPositionsItemsList = CodecQuicVarintPositionsItemsList.fewest(),
    override var inner: CodecRepeatElem = CodecRepeatElem(),
    // RFC variant-default-uniformity (Kotlin): pick the declared
    // default arm (`<sce:arm default="true"/>`) instead of the first
    // alternative so a freshly-constructed envelope round-trips byte-
    // exactly through `encode() -> decode()`. Paired with the inner
    // codec's `<sce:flag value=>`-baked default fields above.
    override var body: CodecQuicVarintPositionsVariant = CodecQuicVarintPositionsVariant.CodecVariantSessionClose(com.sce.generated.codec_variant_session_close.CodecVariantSessionClose())
) : CodecQuicVarintPositionsSource {
    /// RFC §synth-5-B encode-side primary: write `self` into the
    /// caller-owned `w` sink. Returns `null` on success;
    /// `CodecError.BufferOverflow` from a bounded sink when the
    /// destination has insufficient remaining capacity; growable
    /// sinks (e.g. `MutableListSink`) are effectively infallible.
    fun encode(w: SceSink): CodecError? {
        // docs/adr/0081 step 4: the encode over any source, which derives
        // every element the value does not present. It is handed the flag
        // inputs the value does not say; one the value says is read off it,
        // and what a caller hands this `encode` for it is held to that
        // (docs/adr/0065 §6 R4a).
        return encodeSource(this, w)
    }

    /// Heap-backed convenience facade. Runs `encode` over a
    /// `MutableListSink` and returns the freshly-encoded ByteArray, or
    /// `null` when `encode` refuses the value before its first byte: a
    /// gated field and the `sce:present-if` that gates it contradict each
    /// other (`CodecError.PresentIfMismatch`), or a byte string, text or
    /// list lies outside its bound (`CodecError.LengthOutOfRange`,
    /// `CodecError.TooManyElements`). Callers that need the reason, and
    /// zero-alloc hot paths, call `encode` directly against a caller-owned
    /// sink (e.g. `ByteArraySink`).
    fun encodeToByteArray(): ByteArray? {
        val _list = mutableListOf<Byte>()
        if (encode(MutableListSink(_list)) != null) return null
        return _list.toByteArray()
    }

    companion object {
        /// Write any source of [CodecQuicVarintPositions] into `w`: each element read once off
        /// `src` and written where the codec's encode plan lays it out
        /// (docs/adr/0081). It derives `count`, `inner_len`, `payload_len` from what each measures, and never reads it off the
        /// source. It answers
        /// [CodecError.LengthOutOfRange], [CodecError.VleWidthOverflow] for a value no frame carries,
        /// before it writes a byte to `w`; otherwise `null`, or [CodecError.BufferOverflow]
        /// from a bounded sink with no room left.
        fun encodeSource(src: CodecQuicVarintPositionsSource, w: SceSink): CodecError? {
            val _e_offset = src.offset
            val _e_payload = src.payload
            val _e_items = src.items
            val _e_inner = src.inner
            val _r_body = src.body
            val _d_payload_len = _e_payload.bytes.size.toUShort()
            val _d_count = _e_items.entries.size.toUByte()
            val _t_body: ULong = when (val _b = _r_body) {
                is CodecQuicVarintPositionsVariant.CodecVariantSessionOpen -> 0x1uL
                is CodecQuicVarintPositionsVariant.CodecVariantSessionClose -> 0x4000uL
                is CodecQuicVarintPositionsVariant.Default -> _b.tag.wide
            }
            val _d_kind = _t_body.toUInt()
            val _l_inner = mutableListOf<Byte>()
            CodecRepeatElem.encodeSource(_e_inner, MutableListSink(_l_inner))?.let { return it }
            val _b_inner = _l_inner.toByteArray()
            if (_b_inner.size > 0xFFFFFFFF) {
                return CodecError.LengthOutOfRange
            }
            val _d_inner_len = _b_inner.size.toUInt()
            if (_e_offset > 0x3FFFFFFFFFFFFFFFuL) {
                return CodecError.VleWidthOverflow
            }
            w.writeQuicVarintU64(_e_offset)?.let { return it }
            w.writeQuicVarintU16(_d_payload_len)?.let { return it }
            w.writeBytes(_e_payload.bytes)?.let { return it }
            w.writeQuicVarintU8(_d_count)?.let { return it }
            for (_entry in _e_items.entries) {
                CodecRepeatElem.encodeSource(_entry, w)?.let { return it }
            }
            w.writeQuicVarintU32(_d_inner_len)?.let { return it }
            w.writeBytes(_b_inner)?.let { return it }
            w.writeQuicVarintU32(_d_kind)?.let { return it }
            when (val _b = _r_body) {
                is CodecQuicVarintPositionsVariant.CodecVariantSessionOpen -> CodecVariantSessionOpen.encodeSource(_b.body, w)?.let { return it }
                is CodecQuicVarintPositionsVariant.CodecVariantSessionClose -> CodecVariantSessionClose.encodeSource(_b.body, w)?.let { return it }
                is CodecQuicVarintPositionsVariant.Default -> CodecVariantSessionClose.encodeSource(_b.body, w)?.let { return it }
            }
            return null
        }

        /// Decode the next frame from `cursor`. On success the cursor
        /// advances past the consumed bytes and the value is `Decoded.Ok`;
        /// a refused frame is `Decoded.Refused` with the kind that refused
        /// it (docs/adr/0099, amendment of 2026-11-16): `NeedMoreBytes` when
        /// the cursor's tail is shorter than the frame (RFC
        /// §synth-5-B), which the caller resumes after appending
        /// bytes, and another kind for a frame no more bytes make whole.
        fun decode(cursor: SceCursor): Decoded<CodecQuicVarintPositions> {
            // RFC §synth-5-B peek-byte / streaming-
            // prefix: streaming prefix decode (variable-length fields
            // supported via per-field present_if/tlv-chain/embed/repeat
            // helpers). Peek-byte mode additionally peeks the cursor's
            // next byte for variant tag without advancing — arm body
            // decoder reads it as own header.
            val offset = cursor.readQuicVarintU64().valueOr { _refused -> return _refused }
            val payload_len = cursor.readQuicVarintU16().valueOr { _refused -> return _refused }
            val payload = run {
                val _len = payload_len
                if (_len > 100u) {
                    return Decoded.Refused(CodecError.LengthOutOfRange)
                }
                val _n = _len.toInt()
                val raw = cursor.peekSlice(_n) ?: return Decoded.Refused(CodecError.NeedMoreBytes)
                val _v = raw.copyOf()
                if (!cursor.advance(_n)) return Decoded.Refused(CodecError.NeedMoreBytes)
                _v
            }
            val count = cursor.readQuicVarintU8().valueOr { _refused -> return _refused }
            if (count > 4u) {
                return Decoded.Refused(CodecError.TooManyElements)
            }
            val items: MutableList<CodecRepeatElem> = mutableListOf<CodecRepeatElem>().apply {
                repeat(count.toInt()) {
                    add(CodecRepeatElem.decode(cursor).valueOr { _refused -> return _refused })
                }
            }
            val inner_len = cursor.readQuicVarintU32().valueOr { _refused -> return _refused }
            val inner = run {
                val _len = (inner_len).toInt()
                val _raw = cursor.peekSlice(_len) ?: return Decoded.Refused(CodecError.NeedMoreBytes)
                val _inner = SceCursor(_raw)
                val _v = CodecRepeatElem.decode(_inner).valueOr { _refused -> return _refused }
                if (!cursor.advance(_len)) return Decoded.Refused(CodecError.NeedMoreBytes)
                _v
            }
            val kind = cursor.readQuicVarintU32().valueOr { _refused -> return _refused }
            // Dispatch on the tag field; each arm decodes its body codec
            // from the cursor. The default arm (when declared) carries
            // the runtime tag value so encode can round-trip it back
            // onto the wire.
            val body: CodecQuicVarintPositionsVariant = when (kind.toLong()) {
                1L -> {
                    val _arm = com.sce.generated.codec_variant_session_open.CodecVariantSessionOpen.decode(cursor).valueOr { _refused -> return _refused }
                    CodecQuicVarintPositionsVariant.CodecVariantSessionOpen(_arm)
                }
                16384L -> {
                    val _arm = com.sce.generated.codec_variant_session_close.CodecVariantSessionClose.decode(cursor).valueOr { _refused -> return _refused }
                    CodecQuicVarintPositionsVariant.CodecVariantSessionClose(_arm)
                }
                else -> {
                    val _arm = com.sce.generated.codec_variant_session_close.CodecVariantSessionClose.decode(cursor).valueOr { _refused -> return _refused }
                    CodecQuicVarintPositionsVariant.Default(tag = CodecQuicVarintPositionsUnknownTag.of(kind) ?: error("a tag no arm names is one CodecQuicVarintPositionsUnknownTag holds"), body = _arm)
                }
            }
            return Decoded.Ok(
                CodecQuicVarintPositions(
                    offset = offset,
                    payload = CodecQuicVarintPositionsPayloadBytes.of(payload) ?: return Decoded.Refused(CodecError.LengthOutOfRange),
                    items = CodecQuicVarintPositionsItemsList.of(items) ?: return Decoded.Refused(CodecError.TooManyElements),
                    inner = inner,
                    body = body
                )
            )
        }
    }
}
