// SCE-GENERATED — DO NOT EDIT
// source-hash: f74adb6b43211c9f8ab6ec0c37474e263bc6939dc3cacff7951c8324287aca36
// source: link_frame.scxml
// SCE-MAP: link_frame.scxml:34 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec" sce:encoding="cbor")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.link_frame

import com.sce.forge.runtime.Cbor
import com.sce.forge.runtime.CodecError
import com.sce.forge.runtime.Decoded
import com.sce.forge.runtime.MutableListSink
import com.sce.forge.runtime.SceCursor
import com.sce.forge.runtime.SceSink
import com.sce.generated.link_version.*
import kotlin.jvm.JvmInline

/// The `envelope` element of [LinkFrame], 0 to 33554432 bytes, held to that bound where a
/// value of it is made (docs/adr/0077 §3, docs/adr/0081 §2): its constructor is
/// private and [of] makes a value only of bytes within the bound. The value it
/// holds cannot change after, so a value holds its bound for as long as it lives.
@JvmInline
value class LinkFrameEnvelopeBytes private constructor(val bytes: ByteArray) {
    companion object {
        /// The fewest bytes a value holds.
        const val LEAST: Int = 0

        /// The most bytes a value holds.
        const val MOST: Int = 33554432

        /// `bytes` as a value of the bound, or `null` where it lies outside it.
        fun of(bytes: ByteArray): LinkFrameEnvelopeBytes? =
            if (bytes.size <= MOST) LinkFrameEnvelopeBytes(bytes) else null

        /// The fewest bytes the bound holds, each zero: what a value made by
        /// default holds.
        fun fewest(): LinkFrameEnvelopeBytes = LinkFrameEnvelopeBytes(ByteArray(LEAST))
    }
}

/// The `member` element of [LinkFrame], 0 to 262144 UTF-8 bytes, held to that bound where a
/// value of it is made (docs/adr/0077 §3, docs/adr/0081 §2): its constructor is
/// private and [of] makes a value only of a text within the bound. The value it
/// holds cannot change after, so a value holds its bound for as long as it lives.
@JvmInline
value class LinkFrameMemberText private constructor(val text: String) {
    companion object {
        /// The fewest UTF-8 bytes a value holds.
        const val LEAST: Int = 0

        /// The most UTF-8 bytes a value holds.
        const val MOST: Int = 262144

        /// `text` as a value of the bound, or `null` where it lies outside it.
        fun of(text: String): LinkFrameMemberText? {
            val size = com.sce.forge.runtime.Utf8.size(text) ?: return null
            return if (size <= MOST) LinkFrameMemberText(text) else null
        }

        /// The fewest UTF-8 bytes the bound holds, each zero: what a value made by
        /// default holds.
        fun fewest(): LinkFrameMemberText = LinkFrameMemberText("\u0000".repeat(LEAST))
    }
}

/// The entries a value of [LinkFrame] presents, which its encode reads
/// (docs/adr/0081 §2): any object that presents them is a source of it, which
/// [LinkFrame.encodeSource] writes.
interface LinkFrameSource {
    val version: LinkVersion
    val envelope: LinkFrameEnvelopeBytes
    val member: LinkFrameMemberText?
}

/**
 * One CBOR map (SCE_FORGE.md §4.6.1). Decode takes the keys in any order and
 * skips one this codec does not declare; encode writes the entries present in
 * ascending key order, every head in its shortest form. A required entry
 * starts at its type's default and an optional one absent (`null`), so
 * `LinkFrame()` is the infallible constructor every codec offers.
 */
data class LinkFrame(
    /** Map key 0, required. */
    override var version: LinkVersion = LinkVersion.BARE,
    /** Map key 1, required. */
    override var envelope: LinkFrameEnvelopeBytes = LinkFrameEnvelopeBytes.fewest(),
    /** Map key 2. */
    override var member: LinkFrameMemberText? = null,
) : LinkFrameSource {
    /**
     * Encode this map into [w]; `null` on success. The encode over any source
     * ([encodeSource]) refuses, before the first byte, what no class of an
     * entry holds that the map cannot carry.
     */
    fun encode(w: SceSink): CodecError? = encodeSource(this, w)

    /** [encode] into a new array; `null` when encode refuses the value. */
    fun encodeToByteArray(): ByteArray? {
        val out = mutableListOf<Byte>()
        if (encode(MutableListSink(out)) != null) return null
        return out.toByteArray()
    }

    companion object {
        /// Write the map [src] presents into [w]: the entries present in ascending key
        /// order, every head in its shortest form (RFC 8949 §4.2.1). `null` on
        /// success; a value no class of an entry holds that the map cannot carry is
        /// refused with [CodecError.CborOutOfRange] before the first byte.
        fun encodeSource(src: LinkFrameSource, w: SceSink): CodecError? {
            val _e_version = src.version
            val _e_envelope = src.envelope
            val _e_member = src.member
            var count = 2UL
            if (_e_member != null) count++
            Cbor.writeMapHead(w, count)?.let { return it }
            Cbor.writeUint(w, 0UL)?.let { return it }
            Cbor.writeUint(w, _e_version.toUnderlying().toULong())?.let { return it }
            Cbor.writeUint(w, 1UL)?.let { return it }
            Cbor.writeBytes(w, _e_envelope.bytes)?.let { return it }
            if (_e_member != null) {
                Cbor.writeUint(w, 2UL)?.let { return it }
                Cbor.writeText(w, _e_member.text)?.let { return it }
            }
            return null
        }

        /**
         * Decode one map from [cursor]. On success the cursor advances past
         * it; a refusal answers the [CodecError] that refused the map
         * (docs/adr/0099, amendment of 2026-11-16), with the cursor left where
         * it was.
         */
        fun decode(cursor: SceCursor): Decoded<LinkFrame> {
            val mark = cursor.mark()
            val value = decodeAt(cursor)
            if (value is Decoded.Refused) cursor.reset(mark)
            return value
        }

        private fun decodeAt(c: SceCursor): Decoded<LinkFrame> {
            val count = Cbor.readMapLen(c).valueOr { _refused -> return _refused }
            var version: LinkVersion? = null
            var envelope: ByteArray? = null
            var member: String? = null
            var i = 0UL
            while (i < count) {
                i++
                when (Cbor.readUint(c).valueOr { _refused -> return _refused }) {
                    0UL -> {
                        // A key given twice is not one map entry.
                        if (version != null) return Decoded.Refused(CodecError.CborDuplicateKey)
                        version = LinkVersion.fromUnderlying((Cbor.readUintUpto(c, UByte.MAX_VALUE.toULong()).valueOr { _refused -> return _refused }).toUByte()) ?: return Decoded.Refused(CodecError.UndeclaredEnumValue)
                    }
                    1UL -> {
                        // A key given twice is not one map entry.
                        if (envelope != null) return Decoded.Refused(CodecError.CborDuplicateKey)
                        envelope = Cbor.readBytes(c, 33554432).valueOr { _refused -> return _refused }
                    }
                    2UL -> {
                        // A key given twice is not one map entry.
                        if (member != null) return Decoded.Refused(CodecError.CborDuplicateKey)
                        member = Cbor.readText(c, 262144).valueOr { _refused -> return _refused }
                    }
                    else -> Cbor.skip(c).valueOr { _refused -> return _refused }
                }
            }
            return Decoded.Ok(
                LinkFrame(
                    version = version ?: return Decoded.Refused(CodecError.CborRequiredKeyMissing),
                    envelope = LinkFrameEnvelopeBytes.of(envelope ?: return Decoded.Refused(CodecError.CborRequiredKeyMissing)) ?: return Decoded.Refused(CodecError.CborOutOfRange),
                    member = member?.let { LinkFrameMemberText.of(it) ?: return Decoded.Refused(CodecError.CborOutOfRange) },
                ),
            )
        }
    }
}
