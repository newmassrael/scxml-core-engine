// SCE-MAP: codec_variant_dispatch_at_arm:13 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.codec_variant_dispatch_at_arm

import com.sce.forge.runtime.CodecError
import com.sce.forge.runtime.Decoded
import com.sce.forge.runtime.MutableListSink
import com.sce.forge.runtime.SceCursor
import com.sce.forge.runtime.SceSink
import com.sce.generated.codec_variant_tag_except_qos.*
import com.sce.generated.codec_variant_tag_except_by_enc.*
import kotlin.jvm.JvmInline

// RFC §synth-5-B variant primitive: discriminated-union body for the
// codec's tag-field suffix. Each arm wraps an imported codec's decoded
// value; the optional Default arm preserves the runtime tag value
// alongside its catch-all body. Arm body types are referenced by FQN
// (defensive — wildcard imports could otherwise surface an ambiguity if
// two imported codecs declare same-named inner classes).
sealed class CodecVariantDispatchAtArmVariant {
    data class CodecVariantTagExceptQos(val body: com.sce.generated.codec_variant_tag_except_qos.CodecVariantTagExceptQosSource) : CodecVariantDispatchAtArmVariant()
    data class CodecVariantTagExceptByEnc(val body: com.sce.generated.codec_variant_tag_except_by_enc.CodecVariantTagExceptByEncSource) : CodecVariantDispatchAtArmVariant()
    data class Default(val tag: CodecVariantDispatchAtArmUnknownTag, val body: com.sce.generated.codec_variant_tag_except_by_enc.CodecVariantTagExceptByEncSource) : CodecVariantDispatchAtArmVariant()
}

/// The tag the catch-all arm of [CodecVariantDispatchAtArm]'s variant holds: one the bits
/// the tag is read from hold and no arm names, held to that where a value of
/// it is made (docs/adr/0065 §6 R3, docs/adr/0081 §2), so the catch-all a value
/// holds is written and read back as the catch-all.
@JvmInline
value class CodecVariantDispatchAtArmUnknownTag private constructor(val tag: UByte) {
    /// The tag as a `ULong`, the type an encode derives a tag in.
    val wide: ULong
        get() = tag.toULong()

    companion object {
        /// `tag` as a value of the catch-all, or `null` where an arm names it or the
        /// bits the tag is read from do not hold it.
        fun of(tag: UByte): CodecVariantDispatchAtArmUnknownTag? =
            when (tag.toUInt()) {
                in 0x1u..0x2u -> null
                else -> if (tag.toUInt() <= 0x7u) CodecVariantDispatchAtArmUnknownTag(tag) else null
            }

        /// The least tag no arm names: what a catch-all made by default holds.
        fun fewest(): CodecVariantDispatchAtArmUnknownTag = CodecVariantDispatchAtArmUnknownTag(0x0u.toUByte())
    }
}

/// One-bit flags of [CodecVariantDispatchAtArm] a parent may set in place of the ones a value
/// presents, such as the flag a chain whose entries are [CodecVariantDispatchAtArm] ends them
/// on, which the chain derives from where each entry stands.
class CodecVariantDispatchAtArmOverrides(
    /// The `more` flag of `header`, where a parent sets it.
    val header_more: Boolean? = null,
)

/// The elements a value of [CodecVariantDispatchAtArm] presents, which its encode reads
/// (docs/adr/0081 §2): any object that presents them is a source of it, which
/// [CodecVariantDispatchAtArm.encodeSource] writes. The encode derives every other element
/// of the frame.
interface CodecVariantDispatchAtArmSource {
    val header: UByte
    val body: CodecVariantDispatchAtArmVariant
}

// Default-valued primary constructor: the generated procedure_l2 code
// holds codec instances as owned members and initializes them with
// `CodecVariantDispatchAtArm()` before any encode()/decode() call. Each default
// is a value of that field's own type, which decode() then fills in on
// success — the carrier's zero for a number, and for an enum the first
// variant its document declares, since a closed set does not hold a
// value it never declared.
data class CodecVariantDispatchAtArm(
    override var header: UByte = 0.toUByte(),
    // RFC variant-default-uniformity (Kotlin): pick the declared
    // default arm (`<sce:arm default="true"/>`) instead of the first
    // alternative so a freshly-constructed envelope round-trips byte-
    // exactly through `encode() -> decode()`. Paired with the inner
    // codec's `<sce:flag value=>`-baked default fields above.
    override var body: CodecVariantDispatchAtArmVariant = CodecVariantDispatchAtArmVariant.CodecVariantTagExceptQos(com.sce.generated.codec_variant_tag_except_qos.CodecVariantTagExceptQos())
) : CodecVariantDispatchAtArmSource {
    // RFC §synth-5-B flags primitive: per-bit-range accessors over
    // the carrier field. Single-bit (width=1) reads as Boolean; multi-
    // bit (width>=2) reads as the smallest unsigned Kotlin type that
    // fits (UByte / UShort / UInt / ULong). UByte/UShort widen through
    // `.toInt()` and UInt/ULong through `.toLong()` for the bitwise
    // ops; the result narrows back via the carrier's `toU*` ctor.
    fun kind(): UByte {
        val _carrier = this.header.toInt()
        return ((_carrier shr 0) and 0x07).toUByte()
    }

    fun setKind(v: UByte) {
        val _carrier = this.header.toInt()
        val _shifted_mask = 0x07 shl 0
        val _val = (v.toInt() and 0x07) shl 0
        this.header = ((_carrier and _shifted_mask.inv()) or _val).toUByte()
    }

    fun enc(): UByte {
        val _carrier = this.header.toInt()
        return ((_carrier shr 4) and 0x03).toUByte()
    }

    fun setEnc(v: UByte) {
        val _carrier = this.header.toInt()
        val _shifted_mask = 0x03 shl 4
        val _val = (v.toInt() and 0x03) shl 4
        this.header = ((_carrier and _shifted_mask.inv()) or _val).toUByte()
    }

    fun more(): Boolean = (this.header.toInt() and 0x80) != 0

    fun setMore(v: Boolean) {
        this.header = if (v) {
            (this.header.toInt() or 0x80).toUByte()
        } else {
            (this.header.toInt() and 0x80.inv()).toUByte()
        }
    }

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
        /// Write any source of [CodecVariantDispatchAtArm] into `w`: each element read once off
        /// `src` and written where the codec's encode plan lays it out
        /// (docs/adr/0081). A chain that holds it
        /// sets the flag its entries end on by `overrides`, in place of the value's. It answers
        /// [CodecError.LengthOutOfRange] for a value no frame carries,
        /// before it writes a byte to `w`; otherwise `null`, or [CodecError.BufferOverflow]
        /// from a bounded sink with no room left.
        fun encodeSource(src: CodecVariantDispatchAtArmSource, w: SceSink, overrides: CodecVariantDispatchAtArmOverrides? = null): CodecError? {
            val _e_header = src.header
            val _r_body = src.body
            val _t_body: ULong = when (val _b = _r_body) {
                is CodecVariantDispatchAtArmVariant.CodecVariantTagExceptQos -> 0x1uL
                is CodecVariantDispatchAtArmVariant.CodecVariantTagExceptByEnc -> 0x2uL
                is CodecVariantDispatchAtArmVariant.Default -> _b.tag.wide
            }
            var _p_header_enc: ULong = 0x0uL
            when (val _b = _r_body) {
                is CodecVariantDispatchAtArmVariant.CodecVariantTagExceptByEnc -> _p_header_enc = _p_header_enc or when (val _v = _b.body.body) {
                    is CodecVariantTagExceptByEncVariant.CodecVariantTagExceptUnit -> 0x0uL
                    is CodecVariantTagExceptByEncVariant.CodecVariantTagExceptQos -> 0x1uL
                    is CodecVariantTagExceptByEncVariant.CodecVariantTagExceptTimestamp -> 0x2uL
                    is CodecVariantTagExceptByEncVariant.Default -> _v.tag.wide
                }
                is CodecVariantDispatchAtArmVariant.Default -> _p_header_enc = _p_header_enc or when (val _v = _b.body.body) {
                    is CodecVariantTagExceptByEncVariant.CodecVariantTagExceptUnit -> 0x0uL
                    is CodecVariantTagExceptByEncVariant.CodecVariantTagExceptQos -> 0x1uL
                    is CodecVariantTagExceptByEncVariant.CodecVariantTagExceptTimestamp -> 0x2uL
                    is CodecVariantTagExceptByEncVariant.Default -> _v.tag.wide
                }
                else -> {}
            }
            var _u_header = _e_header.toUInt()
            _u_header = (_u_header and 0x7u.inv()) or ((_t_body and 0x7uL).toUInt() shl 0)
            if (_r_body is CodecVariantDispatchAtArmVariant.CodecVariantTagExceptByEnc || _r_body is CodecVariantDispatchAtArmVariant.Default) {
                if (_p_header_enc > 0x3uL) {
                    return CodecError.LengthOutOfRange
                }
                _u_header = (_u_header and 0x30u.inv()) or ((_p_header_enc and 0x3uL).toUInt() shl 4)
            }
            overrides?.header_more?.let { _u_header = (_u_header and 0x80u.inv()) or (if (it) 0x80u else 0x0u) }
            val _c_header = _u_header.toUByte()
            w.writeU8(_c_header.toByte())?.let { return it }
            when (val _b = _r_body) {
                is CodecVariantDispatchAtArmVariant.CodecVariantTagExceptQos -> CodecVariantTagExceptQos.encodeSource(_b.body, w)?.let { return it }
                is CodecVariantDispatchAtArmVariant.CodecVariantTagExceptByEnc -> CodecVariantTagExceptByEnc.encodeSource(_b.body, w)?.let { return it }
                is CodecVariantDispatchAtArmVariant.Default -> CodecVariantTagExceptByEnc.encodeSource(_b.body, w)?.let { return it }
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
        fun decode(cursor: SceCursor): Decoded<CodecVariantDispatchAtArm> {
            // Decode fixed prefix (RFC §synth-5-B variant: fields before tag suffix).
            val raw = cursor.peekSlice(1) ?: return Decoded.Refused(CodecError.NeedMoreBytes)
            val header = raw[0].toUByte()
            if (!cursor.advance(1)) return Decoded.Refused(CodecError.NeedMoreBytes)
            // Dispatch on the tag field; each arm decodes its body codec
            // from the cursor. The default arm (when declared) carries
            // the runtime tag value so encode can round-trip it back
            // onto the wire.
            val body: CodecVariantDispatchAtArmVariant = when (((header.toInt() shr 0) and 0x07)) {
                1 -> {
                    val _arm = com.sce.generated.codec_variant_tag_except_qos.CodecVariantTagExceptQos.decode(cursor).valueOr { _refused -> return _refused }
                    CodecVariantDispatchAtArmVariant.CodecVariantTagExceptQos(_arm)
                }
                2 -> {
                    val _arm = com.sce.generated.codec_variant_tag_except_by_enc.CodecVariantTagExceptByEnc.decode(cursor, (((header.toInt() shr 4) and 0x3).toUByte())).valueOr { _refused -> return _refused }
                    CodecVariantDispatchAtArmVariant.CodecVariantTagExceptByEnc(_arm)
                }
                else -> {
                    val _arm = com.sce.generated.codec_variant_tag_except_by_enc.CodecVariantTagExceptByEnc.decode(cursor, (((header.toInt() shr 4) and 0x3).toUByte())).valueOr { _refused -> return _refused }
                    CodecVariantDispatchAtArmVariant.Default(tag = CodecVariantDispatchAtArmUnknownTag.of(((header.toInt() shr 0) and 0x07).toUByte()) ?: error("a tag no arm names is one CodecVariantDispatchAtArmUnknownTag holds"), body = _arm)
                }
            }
            return Decoded.Ok(
                CodecVariantDispatchAtArm(
                    header = header,
                    body = body
                )
            )
        }
    }
}
