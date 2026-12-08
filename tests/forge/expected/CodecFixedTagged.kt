// SCE-MAP: codec_fixed_tagged:14 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.codec_fixed_tagged

import com.sce.forge.runtime.CodecError
import com.sce.forge.runtime.Decoded
import com.sce.forge.runtime.MutableListSink
import com.sce.forge.runtime.SceCursor
import com.sce.forge.runtime.SceSink
import com.sce.generated.codec_variant_session_open.*
import com.sce.generated.codec_variant_session_close.*
import kotlin.jvm.JvmInline

// RFC §synth-5-B variant primitive: discriminated-union body for the
// codec's tag-field suffix. Each arm wraps an imported codec's decoded
// value; the optional Default arm preserves the runtime tag value
// alongside its catch-all body. Arm body types are referenced by FQN
// (defensive — wildcard imports could otherwise surface an ambiguity if
// two imported codecs declare same-named inner classes).
sealed class CodecFixedTaggedVariant {
    data class CodecVariantSessionOpen(val body: com.sce.generated.codec_variant_session_open.CodecVariantSessionOpenSource) : CodecFixedTaggedVariant()
    data class CodecVariantSessionClose(val body: com.sce.generated.codec_variant_session_close.CodecVariantSessionCloseSource) : CodecFixedTaggedVariant()
    data class Default(val tag: CodecFixedTaggedUnknownTag, val body: com.sce.generated.codec_variant_session_close.CodecVariantSessionCloseSource) : CodecFixedTaggedVariant()
}

/// The tag the catch-all arm of [CodecFixedTagged]'s variant holds: one the bits
/// the tag is read from hold and no arm names, held to that where a value of
/// it is made (docs/adr/0065 §6 R3, docs/adr/0081 §2), so the catch-all a value
/// holds is written and read back as the catch-all.
@JvmInline
value class CodecFixedTaggedUnknownTag private constructor(val tag: UByte) {
    /// The tag as a `ULong`, the type an encode derives a tag in.
    val wide: ULong
        get() = tag.toULong()

    companion object {
        /// `tag` as a value of the catch-all, or `null` where an arm names it or the
        /// bits the tag is read from do not hold it.
        fun of(tag: UByte): CodecFixedTaggedUnknownTag? =
            when (tag.toUInt()) {
                in 0x1u..0x2u -> null
                else -> CodecFixedTaggedUnknownTag(tag)
            }

        /// The least tag no arm names: what a catch-all made by default holds.
        fun fewest(): CodecFixedTaggedUnknownTag = CodecFixedTaggedUnknownTag(0x0u.toUByte())
    }
}

/// The elements a value of [CodecFixedTagged] presents, which its encode reads
/// (docs/adr/0081 §2): any object that presents them is a source of it, which
/// [CodecFixedTagged.encodeSource] writes. The encode derives every other element
/// of the frame.
interface CodecFixedTaggedSource {
    val body: CodecFixedTaggedVariant
}

// Default-valued primary constructor: the generated procedure_l2 code
// holds codec instances as owned members and initializes them with
// `CodecFixedTagged()` before any encode()/decode() call. Each default
// is a value of that field's own type, which decode() then fills in on
// success — the carrier's zero for a number, and for an enum the first
// variant its document declares, since a closed set does not hold a
// value it never declared.
data class CodecFixedTagged(
    // RFC variant-default-uniformity (Kotlin): pick the declared
    // default arm (`<sce:arm default="true"/>`) instead of the first
    // alternative so a freshly-constructed envelope round-trips byte-
    // exactly through `encode() -> decode()`. Paired with the inner
    // codec's `<sce:flag value=>`-baked default fields above.
    override var body: CodecFixedTaggedVariant = CodecFixedTaggedVariant.CodecVariantSessionClose(com.sce.generated.codec_variant_session_close.CodecVariantSessionClose())
) : CodecFixedTaggedSource {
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
        /// Write any source of [CodecFixedTagged] into `w`: each element read once off
        /// `src` and written where the codec's encode plan lays it out
        /// (docs/adr/0081). It refuses no value: it answers `null`, or
        /// [CodecError.BufferOverflow] from a bounded sink with no room left.
        fun encodeSource(src: CodecFixedTaggedSource, w: SceSink): CodecError? {
            val _r_body = src.body
            val _d_epoch = 0x12Cu.toUShort()
            val _t_body: ULong = when (val _b = _r_body) {
                is CodecFixedTaggedVariant.CodecVariantSessionOpen -> 0x1uL
                is CodecFixedTaggedVariant.CodecVariantSessionClose -> 0x2uL
                is CodecFixedTaggedVariant.Default -> _b.tag.wide
            }
            val _d_kind = _t_body.toUByte()
            w.writeVleU16(_d_epoch)?.let { return it }
            w.writeU8(_d_kind.toByte())?.let { return it }
            when (val _b = _r_body) {
                is CodecFixedTaggedVariant.CodecVariantSessionOpen -> CodecVariantSessionOpen.encodeSource(_b.body, w)?.let { return it }
                is CodecFixedTaggedVariant.CodecVariantSessionClose -> CodecVariantSessionClose.encodeSource(_b.body, w)?.let { return it }
                is CodecFixedTaggedVariant.Default -> CodecVariantSessionClose.encodeSource(_b.body, w)?.let { return it }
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
        fun decode(cursor: SceCursor): Decoded<CodecFixedTagged> {
            // RFC §synth-5-B peek-byte / streaming-
            // prefix: streaming prefix decode (variable-length fields
            // supported via per-field present_if/tlv-chain/embed/repeat
            // helpers). Peek-byte mode additionally peeks the cursor's
            // next byte for variant tag without advancing — arm body
            // decoder reads it as own header.
            val epoch = cursor.readVleU16().valueOr { _refused -> return _refused }
            if (epoch.toULong() != 0x12CuL) return Decoded.Refused(CodecError.FixedValueMismatch)
            val kind = run {
                val raw = cursor.peekSlice(1) ?: return Decoded.Refused(CodecError.NeedMoreBytes)
                val _v = raw[0].toUByte()
                if (!cursor.advance(1)) return Decoded.Refused(CodecError.NeedMoreBytes)
                _v
            }
            // Dispatch on the tag field; each arm decodes its body codec
            // from the cursor. The default arm (when declared) carries
            // the runtime tag value so encode can round-trip it back
            // onto the wire.
            val body: CodecFixedTaggedVariant = when (kind.toInt()) {
                1 -> {
                    val _arm = com.sce.generated.codec_variant_session_open.CodecVariantSessionOpen.decode(cursor).valueOr { _refused -> return _refused }
                    CodecFixedTaggedVariant.CodecVariantSessionOpen(_arm)
                }
                2 -> {
                    val _arm = com.sce.generated.codec_variant_session_close.CodecVariantSessionClose.decode(cursor).valueOr { _refused -> return _refused }
                    CodecFixedTaggedVariant.CodecVariantSessionClose(_arm)
                }
                else -> {
                    val _arm = com.sce.generated.codec_variant_session_close.CodecVariantSessionClose.decode(cursor).valueOr { _refused -> return _refused }
                    CodecFixedTaggedVariant.Default(tag = CodecFixedTaggedUnknownTag.of(kind) ?: error("a tag no arm names is one CodecFixedTaggedUnknownTag holds"), body = _arm)
                }
            }
            return Decoded.Ok(
                CodecFixedTagged(
                    body = body
                )
            )
        }
    }
}
