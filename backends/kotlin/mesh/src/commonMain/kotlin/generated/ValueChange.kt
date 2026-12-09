// SCE-GENERATED — DO NOT EDIT
// source-hash: 990ac752f2c87823189c9fa9970e05b47d1f3bfef6eedbc96f0ab627580c6fb6
// source: value_change.scxml
// SCE-MAP: value_change.scxml:20 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec" sce:encoding="cbor")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.value_change

import com.sce.forge.runtime.Cbor
import com.sce.forge.runtime.CodecError
import com.sce.forge.runtime.Decoded
import com.sce.forge.runtime.MutableListSink
import com.sce.forge.runtime.SceCursor
import com.sce.forge.runtime.SceSink
import kotlin.jvm.JvmInline

/// The `moves` element of [ValueChange], 0 to 16777216 bytes, held to that bound where a
/// value of it is made (docs/adr/0077 §3, docs/adr/0081 §2): its constructor is
/// private and [of] makes a value only of bytes within the bound. The value it
/// holds cannot change after, so a value holds its bound for as long as it lives.
@JvmInline
value class ValueChangeMovesBytes private constructor(val bytes: ByteArray) {
    companion object {
        /// The fewest bytes a value holds.
        const val LEAST: Int = 0

        /// The most bytes a value holds.
        const val MOST: Int = 16777216

        /// `bytes` as a value of the bound, or `null` where it lies outside it.
        fun of(bytes: ByteArray): ValueChangeMovesBytes? =
            if (bytes.size <= MOST) ValueChangeMovesBytes(bytes) else null

        /// The fewest bytes the bound holds, each zero: what a value made by
        /// default holds.
        fun fewest(): ValueChangeMovesBytes = ValueChangeMovesBytes(ByteArray(LEAST))
    }
}

/// The entries a value of [ValueChange] presents, which its encode reads
/// (docs/adr/0081 §2): any object that presents them is a source of it, which
/// [ValueChange.encodeSource] writes.
interface ValueChangeSource {
    val version: ULong
    val moves: ValueChangeMovesBytes
}

/**
 * One CBOR map (SCE_FORGE.md §4.6.1). Decode takes the keys in any order and
 * skips one this codec does not declare; encode writes the entries present in
 * ascending key order, every head in its shortest form. A required entry
 * starts at its type's default and an optional one absent (`null`), so
 * `ValueChange()` is the infallible constructor every codec offers.
 */
data class ValueChange(
    /** Map key 0, required. */
    override var version: ULong = 0uL,
    /** Map key 1, required. */
    override var moves: ValueChangeMovesBytes = ValueChangeMovesBytes.fewest(),
) : ValueChangeSource {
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
        fun encodeSource(src: ValueChangeSource, w: SceSink): CodecError? {
            val _e_version = src.version
            val _e_moves = src.moves
            val count = 2UL
            Cbor.writeMapHead(w, count)?.let { return it }
            Cbor.writeUint(w, 0UL)?.let { return it }
            Cbor.writeUint(w, _e_version)?.let { return it }
            Cbor.writeUint(w, 1UL)?.let { return it }
            Cbor.writeBytes(w, _e_moves.bytes)?.let { return it }
            return null
        }

        /**
         * Decode one map from [cursor]. On success the cursor advances past
         * it; a refusal answers the [CodecError] that refused the map
         * (docs/adr/0099, amendment of 2026-11-16), with the cursor left where
         * it was.
         */
        fun decode(cursor: SceCursor): Decoded<ValueChange> {
            val mark = cursor.mark()
            val value = decodeAt(cursor)
            if (value is Decoded.Refused) cursor.reset(mark)
            return value
        }

        private fun decodeAt(c: SceCursor): Decoded<ValueChange> {
            val count = Cbor.readMapLen(c).valueOr { _refused -> return _refused }
            var version: ULong? = null
            var moves: ByteArray? = null
            var i = 0UL
            while (i < count) {
                i++
                when (Cbor.readUint(c).valueOr { _refused -> return _refused }) {
                    0UL -> {
                        // A key given twice is not one map entry.
                        if (version != null) return Decoded.Refused(CodecError.CborDuplicateKey)
                        version = Cbor.readUint(c).valueOr { _refused -> return _refused }
                    }
                    1UL -> {
                        // A key given twice is not one map entry.
                        if (moves != null) return Decoded.Refused(CodecError.CborDuplicateKey)
                        moves = Cbor.readBytes(c, 16777216).valueOr { _refused -> return _refused }
                    }
                    else -> Cbor.skip(c).valueOr { _refused -> return _refused }
                }
            }
            return Decoded.Ok(
                ValueChange(
                    version = version ?: return Decoded.Refused(CodecError.CborRequiredKeyMissing),
                    moves = ValueChangeMovesBytes.of(moves ?: return Decoded.Refused(CodecError.CborRequiredKeyMissing)) ?: return Decoded.Refused(CodecError.CborOutOfRange),
                ),
            )
        }
    }
}
