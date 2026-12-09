// SCE-GENERATED — DO NOT EDIT
// source-hash: 1d7facf733aaf564d6d0db8214cbc748e5634938f39ddd56520700c9faaada5a
// source: value_reset.scxml
// SCE-MAP: value_reset.scxml:17 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec" sce:encoding="cbor")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.value_reset

import com.sce.forge.runtime.Cbor
import com.sce.forge.runtime.CodecError
import com.sce.forge.runtime.Decoded
import com.sce.forge.runtime.MutableListSink
import com.sce.forge.runtime.SceCursor
import com.sce.forge.runtime.SceSink
import com.sce.generated.value_page.*
import kotlin.jvm.JvmInline

/// The `generation` element of [ValueReset], 16 to 16 bytes, held to that bound where a
/// value of it is made (docs/adr/0077 §3, docs/adr/0081 §2): its constructor is
/// private and [of] makes a value only of bytes within the bound. The value it
/// holds cannot change after, so a value holds its bound for as long as it lives.
@JvmInline
value class ValueResetGenerationBytes private constructor(val bytes: ByteArray) {
    companion object {
        /// The fewest bytes a value holds.
        const val LEAST: Int = 16

        /// The most bytes a value holds.
        const val MOST: Int = 16

        /// `bytes` as a value of the bound, or `null` where it lies outside it.
        fun of(bytes: ByteArray): ValueResetGenerationBytes? =
            if (bytes.size in LEAST..MOST) ValueResetGenerationBytes(bytes) else null

        /// The fewest bytes the bound holds, each zero: what a value made by
        /// default holds.
        fun fewest(): ValueResetGenerationBytes = ValueResetGenerationBytes(ByteArray(LEAST))
    }
}

/// The `after` element of [ValueReset], 0 to 16777216 bytes, held to that bound where a
/// value of it is made (docs/adr/0077 §3, docs/adr/0081 §2): its constructor is
/// private and [of] makes a value only of bytes within the bound. The value it
/// holds cannot change after, so a value holds its bound for as long as it lives.
@JvmInline
value class ValueResetAfterBytes private constructor(val bytes: ByteArray) {
    companion object {
        /// The fewest bytes a value holds.
        const val LEAST: Int = 0

        /// The most bytes a value holds.
        const val MOST: Int = 16777216

        /// `bytes` as a value of the bound, or `null` where it lies outside it.
        fun of(bytes: ByteArray): ValueResetAfterBytes? =
            if (bytes.size <= MOST) ValueResetAfterBytes(bytes) else null

        /// The fewest bytes the bound holds, each zero: what a value made by
        /// default holds.
        fun fewest(): ValueResetAfterBytes = ValueResetAfterBytes(ByteArray(LEAST))
    }
}

/// The `through` element of [ValueReset], 0 to 16777216 bytes, held to that bound where a
/// value of it is made (docs/adr/0077 §3, docs/adr/0081 §2): its constructor is
/// private and [of] makes a value only of bytes within the bound. The value it
/// holds cannot change after, so a value holds its bound for as long as it lives.
@JvmInline
value class ValueResetThroughBytes private constructor(val bytes: ByteArray) {
    companion object {
        /// The fewest bytes a value holds.
        const val LEAST: Int = 0

        /// The most bytes a value holds.
        const val MOST: Int = 16777216

        /// `bytes` as a value of the bound, or `null` where it lies outside it.
        fun of(bytes: ByteArray): ValueResetThroughBytes? =
            if (bytes.size <= MOST) ValueResetThroughBytes(bytes) else null

        /// The fewest bytes the bound holds, each zero: what a value made by
        /// default holds.
        fun fewest(): ValueResetThroughBytes = ValueResetThroughBytes(ByteArray(LEAST))
    }
}

/// The `rows` element of [ValueReset], 0 to 16777216 bytes, held to that bound where a
/// value of it is made (docs/adr/0077 §3, docs/adr/0081 §2): its constructor is
/// private and [of] makes a value only of bytes within the bound. The value it
/// holds cannot change after, so a value holds its bound for as long as it lives.
@JvmInline
value class ValueResetRowsBytes private constructor(val bytes: ByteArray) {
    companion object {
        /// The fewest bytes a value holds.
        const val LEAST: Int = 0

        /// The most bytes a value holds.
        const val MOST: Int = 16777216

        /// `bytes` as a value of the bound, or `null` where it lies outside it.
        fun of(bytes: ByteArray): ValueResetRowsBytes? =
            if (bytes.size <= MOST) ValueResetRowsBytes(bytes) else null

        /// The fewest bytes the bound holds, each zero: what a value made by
        /// default holds.
        fun fewest(): ValueResetRowsBytes = ValueResetRowsBytes(ByteArray(LEAST))
    }
}

/// The entries a value of [ValueReset] presents, which its encode reads
/// (docs/adr/0081 §2): any object that presents them is a source of it, which
/// [ValueReset.encodeSource] writes.
interface ValueResetSource {
    val number: ULong
    val generation: ValueResetGenerationBytes
    val version: ULong
    val first: ULong
    val after: ValueResetAfterBytes?
    val through: ValueResetThroughBytes?
    val rows: ValueResetRowsBytes
    val page: ValuePage
}

/**
 * One CBOR map (SCE_FORGE.md §4.6.1). Decode takes the keys in any order and
 * skips one this codec does not declare; encode writes the entries present in
 * ascending key order, every head in its shortest form. A required entry
 * starts at its type's default and an optional one absent (`null`), so
 * `ValueReset()` is the infallible constructor every codec offers.
 */
data class ValueReset(
    /** Map key 0, required. */
    override var number: ULong = 0uL,
    /** Map key 1, required. */
    override var generation: ValueResetGenerationBytes = ValueResetGenerationBytes.fewest(),
    /** Map key 2, required. */
    override var version: ULong = 0uL,
    /** Map key 3, required. */
    override var first: ULong = 0uL,
    /** Map key 4. */
    override var after: ValueResetAfterBytes? = null,
    /** Map key 5. */
    override var through: ValueResetThroughBytes? = null,
    /** Map key 6, required. */
    override var rows: ValueResetRowsBytes = ValueResetRowsBytes.fewest(),
    /** Map key 7, required. */
    override var page: ValuePage = ValuePage.MORE,
) : ValueResetSource {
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
        fun encodeSource(src: ValueResetSource, w: SceSink): CodecError? {
            val _e_number = src.number
            val _e_generation = src.generation
            val _e_version = src.version
            val _e_first = src.first
            val _e_after = src.after
            val _e_through = src.through
            val _e_rows = src.rows
            val _e_page = src.page
            var count = 6UL
            if (_e_after != null) count++
            if (_e_through != null) count++
            Cbor.writeMapHead(w, count)?.let { return it }
            Cbor.writeUint(w, 0UL)?.let { return it }
            Cbor.writeUint(w, _e_number)?.let { return it }
            Cbor.writeUint(w, 1UL)?.let { return it }
            Cbor.writeBytes(w, _e_generation.bytes)?.let { return it }
            Cbor.writeUint(w, 2UL)?.let { return it }
            Cbor.writeUint(w, _e_version)?.let { return it }
            Cbor.writeUint(w, 3UL)?.let { return it }
            Cbor.writeUint(w, _e_first)?.let { return it }
            if (_e_after != null) {
                Cbor.writeUint(w, 4UL)?.let { return it }
                Cbor.writeBytes(w, _e_after.bytes)?.let { return it }
            }
            if (_e_through != null) {
                Cbor.writeUint(w, 5UL)?.let { return it }
                Cbor.writeBytes(w, _e_through.bytes)?.let { return it }
            }
            Cbor.writeUint(w, 6UL)?.let { return it }
            Cbor.writeBytes(w, _e_rows.bytes)?.let { return it }
            Cbor.writeUint(w, 7UL)?.let { return it }
            Cbor.writeUint(w, _e_page.toUnderlying().toULong())?.let { return it }
            return null
        }

        /**
         * Decode one map from [cursor]. On success the cursor advances past
         * it; a refusal answers the [CodecError] that refused the map
         * (docs/adr/0099, amendment of 2026-11-16), with the cursor left where
         * it was.
         */
        fun decode(cursor: SceCursor): Decoded<ValueReset> {
            val mark = cursor.mark()
            val value = decodeAt(cursor)
            if (value is Decoded.Refused) cursor.reset(mark)
            return value
        }

        private fun decodeAt(c: SceCursor): Decoded<ValueReset> {
            val count = Cbor.readMapLen(c).valueOr { _refused -> return _refused }
            var number: ULong? = null
            var generation: ByteArray? = null
            var version: ULong? = null
            var first: ULong? = null
            var after: ByteArray? = null
            var through: ByteArray? = null
            var rows: ByteArray? = null
            var page: ValuePage? = null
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
                        if (generation != null) return Decoded.Refused(CodecError.CborDuplicateKey)
                        generation = Cbor.readBytesExact(c, 16).valueOr { _refused -> return _refused }
                    }
                    2UL -> {
                        // A key given twice is not one map entry.
                        if (version != null) return Decoded.Refused(CodecError.CborDuplicateKey)
                        version = Cbor.readUint(c).valueOr { _refused -> return _refused }
                    }
                    3UL -> {
                        // A key given twice is not one map entry.
                        if (first != null) return Decoded.Refused(CodecError.CborDuplicateKey)
                        first = Cbor.readUint(c).valueOr { _refused -> return _refused }
                    }
                    4UL -> {
                        // A key given twice is not one map entry.
                        if (after != null) return Decoded.Refused(CodecError.CborDuplicateKey)
                        after = Cbor.readBytes(c, 16777216).valueOr { _refused -> return _refused }
                    }
                    5UL -> {
                        // A key given twice is not one map entry.
                        if (through != null) return Decoded.Refused(CodecError.CborDuplicateKey)
                        through = Cbor.readBytes(c, 16777216).valueOr { _refused -> return _refused }
                    }
                    6UL -> {
                        // A key given twice is not one map entry.
                        if (rows != null) return Decoded.Refused(CodecError.CborDuplicateKey)
                        rows = Cbor.readBytes(c, 16777216).valueOr { _refused -> return _refused }
                    }
                    7UL -> {
                        // A key given twice is not one map entry.
                        if (page != null) return Decoded.Refused(CodecError.CborDuplicateKey)
                        page = ValuePage.fromUnderlying((Cbor.readUintUpto(c, UByte.MAX_VALUE.toULong()).valueOr { _refused -> return _refused }).toUByte()) ?: return Decoded.Refused(CodecError.UndeclaredEnumValue)
                    }
                    else -> Cbor.skip(c).valueOr { _refused -> return _refused }
                }
            }
            return Decoded.Ok(
                ValueReset(
                    number = number ?: return Decoded.Refused(CodecError.CborRequiredKeyMissing),
                    generation = ValueResetGenerationBytes.of(generation ?: return Decoded.Refused(CodecError.CborRequiredKeyMissing)) ?: return Decoded.Refused(CodecError.CborWrongLength),
                    version = version ?: return Decoded.Refused(CodecError.CborRequiredKeyMissing),
                    first = first ?: return Decoded.Refused(CodecError.CborRequiredKeyMissing),
                    after = after?.let { ValueResetAfterBytes.of(it) ?: return Decoded.Refused(CodecError.CborOutOfRange) },
                    through = through?.let { ValueResetThroughBytes.of(it) ?: return Decoded.Refused(CodecError.CborOutOfRange) },
                    rows = ValueResetRowsBytes.of(rows ?: return Decoded.Refused(CodecError.CborRequiredKeyMissing)) ?: return Decoded.Refused(CodecError.CborOutOfRange),
                    page = page ?: return Decoded.Refused(CodecError.CborRequiredKeyMissing),
                ),
            )
        }
    }
}
