// SCE-GENERATED — DO NOT EDIT
// source-hash: f0d93869070436b5bdc437f4c0e7a27c8034b0bb13fb624ec13b59718f983fb4
// source: value_end.scxml
// SCE-MAP: value_end.scxml:9 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec" sce:encoding="cbor")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.value_end

import com.sce.forge.runtime.Cbor
import com.sce.forge.runtime.CodecError
import com.sce.forge.runtime.Decoded
import com.sce.forge.runtime.MutableListSink
import com.sce.forge.runtime.SceCursor
import com.sce.forge.runtime.SceSink
import com.sce.generated.value_end_reason.*

/// The entries a value of [ValueEnd] presents, which its encode reads
/// (docs/adr/0081 §2): any object that presents them is a source of it, which
/// [ValueEnd.encodeSource] writes.
interface ValueEndSource {
    val number: ULong
    val reason: ValueEndReason
}

/**
 * One CBOR map (SCE_FORGE.md §4.6.1). Decode takes the keys in any order and
 * skips one this codec does not declare; encode writes the entries present in
 * ascending key order, every head in its shortest form. A required entry
 * starts at its type's default and an optional one absent (`null`), so
 * `ValueEnd()` is the infallible constructor every codec offers.
 */
data class ValueEnd(
    /** Map key 0, required. */
    override var number: ULong = 0uL,
    /** Map key 1, required. */
    override var reason: ValueEndReason = ValueEndReason.ENDED_BY_CLIENT,
) : ValueEndSource {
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
        fun encodeSource(src: ValueEndSource, w: SceSink): CodecError? {
            val _e_number = src.number
            val _e_reason = src.reason
            val count = 2UL
            Cbor.writeMapHead(w, count)?.let { return it }
            Cbor.writeUint(w, 0UL)?.let { return it }
            Cbor.writeUint(w, _e_number)?.let { return it }
            Cbor.writeUint(w, 1UL)?.let { return it }
            Cbor.writeUint(w, _e_reason.toUnderlying().toULong())?.let { return it }
            return null
        }

        /**
         * Decode one map from [cursor]. On success the cursor advances past
         * it; a refusal answers the [CodecError] that refused the map
         * (docs/adr/0099, amendment of 2026-11-16), with the cursor left where
         * it was.
         */
        fun decode(cursor: SceCursor): Decoded<ValueEnd> {
            val mark = cursor.mark()
            val value = decodeAt(cursor)
            if (value is Decoded.Refused) cursor.reset(mark)
            return value
        }

        private fun decodeAt(c: SceCursor): Decoded<ValueEnd> {
            val count = Cbor.readMapLen(c).valueOr { _refused -> return _refused }
            var number: ULong? = null
            var reason: ValueEndReason? = null
            var i = 0UL
            while (i < count) {
                i++
                when (Cbor.readUint(c).valueOr { _refused -> return _refused }) {
                    0UL -> {
                        // A key given twice is not one map entry.
                        if (number != null) return Decoded.Refused(CodecError.CborDuplicateKey)
                        number = Cbor.readUint(c).valueOr { _refused -> return _refused }
                    }
                    1UL -> {
                        // A key given twice is not one map entry.
                        if (reason != null) return Decoded.Refused(CodecError.CborDuplicateKey)
                        reason = ValueEndReason.fromUnderlying((Cbor.readUintUpto(c, UByte.MAX_VALUE.toULong()).valueOr { _refused -> return _refused }).toUByte()) ?: return Decoded.Refused(CodecError.UndeclaredEnumValue)
                    }
                    else -> Cbor.skip(c).valueOr { _refused -> return _refused }
                }
            }
            return Decoded.Ok(
                ValueEnd(
                    number = number ?: return Decoded.Refused(CodecError.CborRequiredKeyMissing),
                    reason = reason ?: return Decoded.Refused(CodecError.CborRequiredKeyMissing),
                ),
            )
        }
    }
}
