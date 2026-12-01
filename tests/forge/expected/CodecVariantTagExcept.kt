// SCE-MAP: codec_variant_tag_except:14 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.codec_variant_tag_except

import com.sce.forge.runtime.CodecError
import com.sce.forge.runtime.Decoded
import com.sce.forge.runtime.MutableListSink
import com.sce.forge.runtime.SceCursor
import com.sce.forge.runtime.SceSink
import com.sce.generated.codec_variant_tag_except_qos.*
import com.sce.generated.codec_variant_tag_except_timestamp.*
import com.sce.generated.codec_variant_tag_except_node_id.*
import com.sce.generated.codec_variant_tag_except_by_enc.*
import com.sce.generated.codec_variant_tag_except_unit.*
import kotlin.jvm.JvmInline

// RFC §synth-5-B variant primitive: discriminated-union body for the
// codec's tag-field suffix. Each arm wraps an imported codec's decoded
// value; the optional Default arm preserves the runtime tag value
// alongside its catch-all body. Arm body types are referenced by FQN
// (defensive — wildcard imports could otherwise surface an ambiguity if
// two imported codecs declare same-named inner classes).
sealed class CodecVariantTagExceptVariant {
    data class CodecVariantTagExceptQos(val body: com.sce.generated.codec_variant_tag_except_qos.CodecVariantTagExceptQosSource) : CodecVariantTagExceptVariant()
    data class CodecVariantTagExceptTimestamp(val body: com.sce.generated.codec_variant_tag_except_timestamp.CodecVariantTagExceptTimestampSource) : CodecVariantTagExceptVariant()
    data class CodecVariantTagExceptNodeId(val body: com.sce.generated.codec_variant_tag_except_node_id.CodecVariantTagExceptNodeIdSource) : CodecVariantTagExceptVariant()
    data class CodecVariantTagExceptByEnc(val body: com.sce.generated.codec_variant_tag_except_unit.CodecVariantTagExceptUnitSource) : CodecVariantTagExceptVariant()
    /// The catch-all arm of [CodecVariantTagExcept]'s variant: a tag no arm names and the
    /// body it holds, whose arm is chosen by the bits of `header.enc` inside
    /// the tag (docs/adr/0100 §1.2). A pair is made by [of], which refuses a body
    /// whose arm is not the one those bits name, so no value holds a tag and a
    /// body that disagree.
    class Default private constructor(val tag: CodecVariantTagExceptUnknownTag, val body: com.sce.generated.codec_variant_tag_except_by_enc.CodecVariantTagExceptByEncSource) : CodecVariantTagExceptVariant() {
        override fun equals(other: Any?): Boolean =
            other is Default && other.tag == tag && other.body == body

        override fun hashCode(): Int = 31 * tag.hashCode() + body.hashCode()

        override fun toString(): String = "Default(tag=$tag, body=$body)"

        companion object {
            /// `tag` and `body` as the catch-all's value, or `null` where the arm
            /// `body` holds is not the one the bits of `tag` name.
            fun of(tag: CodecVariantTagExceptUnknownTag, body: com.sce.generated.codec_variant_tag_except_by_enc.CodecVariantTagExceptByEncSource): Default? {
                val named = (tag.wide shr 5) and 0x3uL
                val held = when (val _v = body.body) {
                    is com.sce.generated.codec_variant_tag_except_by_enc.CodecVariantTagExceptByEncVariant.CodecVariantTagExceptUnit -> 0x0uL
                    is com.sce.generated.codec_variant_tag_except_by_enc.CodecVariantTagExceptByEncVariant.CodecVariantTagExceptQos -> 0x1uL
                    is com.sce.generated.codec_variant_tag_except_by_enc.CodecVariantTagExceptByEncVariant.CodecVariantTagExceptTimestamp -> 0x2uL
                    is com.sce.generated.codec_variant_tag_except_by_enc.CodecVariantTagExceptByEncVariant.Default -> _v.tag.wide and 0x3uL
                }
                return if (held == named) Default(tag, body) else null
            }
        }
    }
}

/// The tag the catch-all arm of [CodecVariantTagExcept]'s variant holds: one the bits
/// the tag is read from hold and no arm names, held to that where a value of
/// it is made (docs/adr/0065 §6 R3, docs/adr/0081 §2), so the catch-all a value
/// holds is written and read back as the catch-all.
/// The tag leaves the bits 0x80 of its field out (`tag-except`,
/// docs/adr/0100 §1.1), so no tag of it sets one of them.
@JvmInline
value class CodecVariantTagExceptUnknownTag private constructor(val tag: UByte) {
    /// The tag as a `ULong`, the type an encode derives a tag in.
    val wide: ULong
        get() = tag.toULong()

    companion object {
        /// `tag` as a value of the catch-all, or `null` where an arm names it or the
        /// bits the tag is read from do not hold it.
        fun of(tag: UByte): CodecVariantTagExceptUnknownTag? =
            when (tag.toUInt()) {
                0x4u, 0x21u, 0x33u, 0x42u -> null
                else -> if ((tag.toUInt() and 0x80u) != 0x0u) null else CodecVariantTagExceptUnknownTag(tag)
            }

        /// The least tag no arm names: what a catch-all made by default holds.
        fun fewest(): CodecVariantTagExceptUnknownTag = CodecVariantTagExceptUnknownTag(0x0u.toUByte())
    }
}

/// One-bit flags of [CodecVariantTagExcept] a parent may set in place of the ones a value
/// presents, such as the flag a chain whose entries are [CodecVariantTagExcept] ends them
/// on, which the chain derives from where each entry stands.
class CodecVariantTagExceptOverrides(
    /// The `Z` flag of `header`, where a parent sets it.
    val header_Z: Boolean? = null,
)

/// The elements a value of [CodecVariantTagExcept] presents, which its encode reads
/// (docs/adr/0081 §2): any object that presents them is a source of it, which
/// [CodecVariantTagExcept.encodeSource] writes. The encode derives every other element
/// of the frame.
interface CodecVariantTagExceptSource {
    val header: UByte
    val body: CodecVariantTagExceptVariant
}

// Default-valued primary constructor: the generated procedure_l2 code
// holds codec instances as owned members and initializes them with
// `CodecVariantTagExcept()` before any encode()/decode() call. Each default
// is a value of that field's own type, which decode() then fills in on
// success — the carrier's zero for a number, and for an enum the first
// variant its document declares, since a closed set does not hold a
// value it never declared.
data class CodecVariantTagExcept(
    override var header: UByte = 0.toUByte(),
    // RFC variant-default-uniformity (Kotlin): pick the declared
    // default arm (`<sce:arm default="true"/>`) instead of the first
    // alternative so a freshly-constructed envelope round-trips byte-
    // exactly through `encode() -> decode()`. Paired with the inner
    // codec's `<sce:flag value=>`-baked default fields above.
    override var body: CodecVariantTagExceptVariant = CodecVariantTagExceptVariant.CodecVariantTagExceptQos(com.sce.generated.codec_variant_tag_except_qos.CodecVariantTagExceptQos())
) : CodecVariantTagExceptSource {
    // RFC §synth-5-B flags primitive: per-bit-range accessors over
    // the carrier field. Single-bit (width=1) reads as Boolean; multi-
    // bit (width>=2) reads as the smallest unsigned Kotlin type that
    // fits (UByte / UShort / UInt / ULong). UByte/UShort widen through
    // `.toInt()` and UInt/ULong through `.toLong()` for the bitwise
    // ops; the result narrows back via the carrier's `toU*` ctor.
    fun extId(): UByte {
        val _carrier = this.header.toInt()
        return ((_carrier shr 0) and 0x0F).toUByte()
    }

    fun setExtId(v: UByte) {
        val _carrier = this.header.toInt()
        val _shifted_mask = 0x0F shl 0
        val _val = (v.toInt() and 0x0F) shl 0
        this.header = ((_carrier and _shifted_mask.inv()) or _val).toUByte()
    }

    fun M(): Boolean = (this.header.toInt() and 0x10) != 0

    fun setM(v: Boolean) {
        this.header = if (v) {
            (this.header.toInt() or 0x10).toUByte()
        } else {
            (this.header.toInt() and 0x10.inv()).toUByte()
        }
    }

    fun enc(): UByte {
        val _carrier = this.header.toInt()
        return ((_carrier shr 5) and 0x03).toUByte()
    }

    fun setEnc(v: UByte) {
        val _carrier = this.header.toInt()
        val _shifted_mask = 0x03 shl 5
        val _val = (v.toInt() and 0x03) shl 5
        this.header = ((_carrier and _shifted_mask.inv()) or _val).toUByte()
    }

    fun Z(): Boolean = (this.header.toInt() and 0x80) != 0

    fun setZ(v: Boolean) {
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
    /// `MutableListSink` and returns the freshly-encoded ByteArray.
    /// Callers targeting zero-alloc hot paths should call `encode`
    /// directly against a caller-owned sink (e.g. `ByteArraySink`).
    fun encodeToByteArray(): ByteArray {
        val _list = mutableListOf<Byte>()
        encode(MutableListSink(_list))
        return _list.toByteArray()
    }

    companion object {
        /// Write any source of [CodecVariantTagExcept] into `w`: each element read once off
        /// `src` and written where the codec's encode plan lays it out
        /// (docs/adr/0081). A chain that holds it
        /// sets the flag its entries end on by `overrides`, in place of the value's. It refuses no value: it answers `null`, or
        /// [CodecError.BufferOverflow] from a bounded sink with no room left.
        fun encodeSource(src: CodecVariantTagExceptSource, w: SceSink, overrides: CodecVariantTagExceptOverrides? = null): CodecError? {
            val _e_header = src.header
            val _r_body = src.body
            val _t_body: ULong = when (val _b = _r_body) {
                is CodecVariantTagExceptVariant.CodecVariantTagExceptQos -> 0x21uL
                is CodecVariantTagExceptVariant.CodecVariantTagExceptTimestamp -> 0x42uL
                is CodecVariantTagExceptVariant.CodecVariantTagExceptNodeId -> 0x33uL
                is CodecVariantTagExceptVariant.CodecVariantTagExceptByEnc -> 0x4uL
                is CodecVariantTagExceptVariant.Default -> _b.tag.wide
            }
            var _u_header = _e_header.toUInt()
            _u_header = (_u_header and 0x7Fu.inv()) or _t_body.toUInt()
            overrides?.header_Z?.let { _u_header = (_u_header and 0x80u.inv()) or (if (it) 0x80u else 0x0u) }
            val _c_header = _u_header.toUByte()
            w.writeU8(_c_header.toByte())?.let { return it }
            when (val _b = _r_body) {
                is CodecVariantTagExceptVariant.CodecVariantTagExceptQos -> CodecVariantTagExceptQos.encodeSource(_b.body, w)?.let { return it }
                is CodecVariantTagExceptVariant.CodecVariantTagExceptTimestamp -> CodecVariantTagExceptTimestamp.encodeSource(_b.body, w)?.let { return it }
                is CodecVariantTagExceptVariant.CodecVariantTagExceptNodeId -> CodecVariantTagExceptNodeId.encodeSource(_b.body, w)?.let { return it }
                is CodecVariantTagExceptVariant.CodecVariantTagExceptByEnc -> CodecVariantTagExceptUnit.encodeSource(_b.body, w)?.let { return it }
                is CodecVariantTagExceptVariant.Default -> CodecVariantTagExceptByEnc.encodeSource(_b.body, w)?.let { return it }
            }
            return null
        }

        /// Decode the next frame from `cursor`. On success the cursor
        /// advances past the consumed bytes and the value is `Decoded.Ok`;
        /// a refused frame is `Decoded.Refused` with the kind that refused
        /// it (docs/adr/0099, amendment of 2026-11-16): `NeedMoreBytes` when
        /// the cursor's tail is shorter than the frame (RFC
        /// §synth-5-B L494-519), which the caller resumes after appending
        /// bytes, and another kind for a frame no more bytes make whole.
        fun decode(cursor: SceCursor): Decoded<CodecVariantTagExcept> {
            // Decode fixed prefix (RFC §synth-5-B variant: fields before tag suffix).
            val raw = cursor.peekSlice(1) ?: return Decoded.Refused(CodecError.NeedMoreBytes)
            val header = raw[0].toUByte()
            if (!cursor.advance(1)) return Decoded.Refused(CodecError.NeedMoreBytes)
            // Dispatch on the tag field; each arm decodes its body codec
            // from the cursor. The default arm (when declared) carries
            // the runtime tag value so encode can round-trip it back
            // onto the wire.
            val body: CodecVariantTagExceptVariant = when ((header.toInt() and 0x7F)) {
                33 -> {
                    val _arm = com.sce.generated.codec_variant_tag_except_qos.CodecVariantTagExceptQos.decode(cursor).valueOr { _refused -> return _refused }
                    CodecVariantTagExceptVariant.CodecVariantTagExceptQos(_arm)
                }
                66 -> {
                    val _arm = com.sce.generated.codec_variant_tag_except_timestamp.CodecVariantTagExceptTimestamp.decode(cursor).valueOr { _refused -> return _refused }
                    CodecVariantTagExceptVariant.CodecVariantTagExceptTimestamp(_arm)
                }
                51 -> {
                    val _arm = com.sce.generated.codec_variant_tag_except_node_id.CodecVariantTagExceptNodeId.decode(cursor).valueOr { _refused -> return _refused }
                    CodecVariantTagExceptVariant.CodecVariantTagExceptNodeId(_arm)
                }
                4 -> {
                    val _arm = com.sce.generated.codec_variant_tag_except_unit.CodecVariantTagExceptUnit.decode(cursor).valueOr { _refused -> return _refused }
                    CodecVariantTagExceptVariant.CodecVariantTagExceptByEnc(_arm)
                }
                else -> {
                    val _arm = com.sce.generated.codec_variant_tag_except_by_enc.CodecVariantTagExceptByEnc.decode(cursor, (((header.toInt() shr 5) and 0x3).toUByte())).valueOr { _refused -> return _refused }
                    CodecVariantTagExceptVariant.Default.of(tag = CodecVariantTagExceptUnknownTag.of((header.toInt() and 0x7F).toUByte()) ?: error("a tag no arm names is one CodecVariantTagExceptUnknownTag holds"), body = _arm) ?: error("a body handed the bits of its tag holds the arm they name")
                }
            }
            return Decoded.Ok(
                CodecVariantTagExcept(
                    header = header,
                    body = body
                )
            )
        }
    }
}
