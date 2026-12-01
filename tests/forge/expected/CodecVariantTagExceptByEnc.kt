// SCE-MAP: codec_variant_tag_except_by_enc:8 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.codec_variant_tag_except_by_enc

import com.sce.forge.runtime.CodecError
import com.sce.forge.runtime.Decoded
import com.sce.forge.runtime.MutableListSink
import com.sce.forge.runtime.SceCursor
import com.sce.forge.runtime.SceSink
import com.sce.generated.codec_variant_tag_except_unit.*
import com.sce.generated.codec_variant_tag_except_qos.*
import com.sce.generated.codec_variant_tag_except_timestamp.*
import kotlin.jvm.JvmInline

// RFC §synth-5-B variant primitive: discriminated-union body for the
// codec's tag-field suffix. Each arm wraps an imported codec's decoded
// value; the optional Default arm preserves the runtime tag value
// alongside its catch-all body. Arm body types are referenced by FQN
// (defensive — wildcard imports could otherwise surface an ambiguity if
// two imported codecs declare same-named inner classes).
sealed class CodecVariantTagExceptByEncVariant {
    data class CodecVariantTagExceptUnit(val body: com.sce.generated.codec_variant_tag_except_unit.CodecVariantTagExceptUnitSource) : CodecVariantTagExceptByEncVariant()
    data class CodecVariantTagExceptQos(val body: com.sce.generated.codec_variant_tag_except_qos.CodecVariantTagExceptQosSource) : CodecVariantTagExceptByEncVariant()
    data class CodecVariantTagExceptTimestamp(val body: com.sce.generated.codec_variant_tag_except_timestamp.CodecVariantTagExceptTimestampSource) : CodecVariantTagExceptByEncVariant()
    data class Default(val tag: CodecVariantTagExceptByEncUnknownTag, val body: com.sce.generated.codec_variant_tag_except_unit.CodecVariantTagExceptUnitSource) : CodecVariantTagExceptByEncVariant()
}

/// The tag the catch-all arm of [CodecVariantTagExceptByEnc]'s variant holds: one the bits
/// the tag is read from hold and no arm names, held to that where a value of
/// it is made (docs/adr/0065 §6 R3, docs/adr/0081 §2), so the catch-all a value
/// holds is written and read back as the catch-all.
@JvmInline
value class CodecVariantTagExceptByEncUnknownTag private constructor(val tag: UByte) {
    /// The tag as a `ULong`, the type an encode derives a tag in.
    val wide: ULong
        get() = tag.toULong()

    companion object {
        /// `tag` as a value of the catch-all, or `null` where an arm names it or the
        /// bits the tag is read from do not hold it.
        fun of(tag: UByte): CodecVariantTagExceptByEncUnknownTag? =
            when (tag.toUInt()) {
                in 0x0u..0x2u -> null
                else -> CodecVariantTagExceptByEncUnknownTag(tag)
            }

        /// The least tag no arm names: what a catch-all made by default holds.
        fun fewest(): CodecVariantTagExceptByEncUnknownTag = CodecVariantTagExceptByEncUnknownTag(0x3u.toUByte())
    }
}

/// The elements a value of [CodecVariantTagExceptByEnc] presents, which its encode reads
/// (docs/adr/0081 §2): any object that presents them is a source of it, which
/// [CodecVariantTagExceptByEnc.encodeSource] writes. The encode derives every other element
/// of the frame.
interface CodecVariantTagExceptByEncSource {
    val body: CodecVariantTagExceptByEncVariant
}

// Default-valued primary constructor: the generated procedure_l2 code
// holds codec instances as owned members and initializes them with
// `CodecVariantTagExceptByEnc()` before any encode()/decode() call. Each default
// is a value of that field's own type, which decode() then fills in on
// success — the carrier's zero for a number, and for an enum the first
// variant its document declares, since a closed set does not hold a
// value it never declared.
data class CodecVariantTagExceptByEnc(
    // RFC variant-default-uniformity (Kotlin): pick the declared
    // default arm (`<sce:arm default="true"/>`) instead of the first
    // alternative so a freshly-constructed envelope round-trips byte-
    // exactly through `encode() -> decode()`. Paired with the inner
    // codec's `<sce:flag value=>`-baked default fields above.
    override var body: CodecVariantTagExceptByEncVariant = CodecVariantTagExceptByEncVariant.CodecVariantTagExceptUnit(com.sce.generated.codec_variant_tag_except_unit.CodecVariantTagExceptUnit())
) : CodecVariantTagExceptByEncSource {
    /// The tag of the arm this value holds: the one the arm declares, or,
    /// for the catch-all arm, the unknown tag it holds. It is the `tag` the
    /// decode of a value of this arm takes, and the literals are the ones
    /// that decode matches on (RFC §synth-5-B variant primitive). The `when`
    /// is exhaustive over the sealed variant.
    val tag: UByte
        get() = when (val _b = this.body) {
            is CodecVariantTagExceptByEncVariant.CodecVariantTagExceptUnit -> 0.toUByte()
            is CodecVariantTagExceptByEncVariant.CodecVariantTagExceptQos -> 1.toUByte()
            is CodecVariantTagExceptByEncVariant.CodecVariantTagExceptTimestamp -> 2.toUByte()
            is CodecVariantTagExceptByEncVariant.Default -> _b.tag.tag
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
        /// Write any source of [CodecVariantTagExceptByEnc] into `w`: each element read once off
        /// `src` and written where the codec's encode plan lays it out
        /// (docs/adr/0081). It refuses no value: it answers `null`, or
        /// [CodecError.BufferOverflow] from a bounded sink with no room left.
        fun encodeSource(src: CodecVariantTagExceptByEncSource, w: SceSink): CodecError? {
            val _r_body = src.body
            when (val _b = _r_body) {
                is CodecVariantTagExceptByEncVariant.CodecVariantTagExceptUnit -> CodecVariantTagExceptUnit.encodeSource(_b.body, w)?.let { return it }
                is CodecVariantTagExceptByEncVariant.CodecVariantTagExceptQos -> CodecVariantTagExceptQos.encodeSource(_b.body, w)?.let { return it }
                is CodecVariantTagExceptByEncVariant.CodecVariantTagExceptTimestamp -> CodecVariantTagExceptTimestamp.encodeSource(_b.body, w)?.let { return it }
                is CodecVariantTagExceptByEncVariant.Default -> CodecVariantTagExceptUnit.encodeSource(_b.body, w)?.let { return it }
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
        @Suppress("UNUSED_PARAMETER")
        fun decode(cursor: SceCursor, tag: UByte): Decoded<CodecVariantTagExceptByEnc> {
            // Dispatch on the tag field; each arm decodes its body codec
            // from the cursor. The default arm (when declared) carries
            // the runtime tag value so encode can round-trip it back
            // onto the wire.
            val body: CodecVariantTagExceptByEncVariant = when (tag.toInt()) {
                0 -> {
                    val _arm = com.sce.generated.codec_variant_tag_except_unit.CodecVariantTagExceptUnit.decode(cursor).valueOr { _refused -> return _refused }
                    CodecVariantTagExceptByEncVariant.CodecVariantTagExceptUnit(_arm)
                }
                1 -> {
                    val _arm = com.sce.generated.codec_variant_tag_except_qos.CodecVariantTagExceptQos.decode(cursor).valueOr { _refused -> return _refused }
                    CodecVariantTagExceptByEncVariant.CodecVariantTagExceptQos(_arm)
                }
                2 -> {
                    val _arm = com.sce.generated.codec_variant_tag_except_timestamp.CodecVariantTagExceptTimestamp.decode(cursor).valueOr { _refused -> return _refused }
                    CodecVariantTagExceptByEncVariant.CodecVariantTagExceptTimestamp(_arm)
                }
                else -> {
                    val _arm = com.sce.generated.codec_variant_tag_except_unit.CodecVariantTagExceptUnit.decode(cursor).valueOr { _refused -> return _refused }
                    CodecVariantTagExceptByEncVariant.Default(tag = CodecVariantTagExceptByEncUnknownTag.of(tag) ?: error("a tag no arm names is one CodecVariantTagExceptByEncUnknownTag holds"), body = _arm)
                }
            }
            return Decoded.Ok(
                CodecVariantTagExceptByEnc(
                    body = body
                )
            )
        }
    }
}
