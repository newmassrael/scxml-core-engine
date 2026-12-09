// SCE-GENERATED — DO NOT EDIT
// source-hash: bcfbd4fa171d63aeaa93423b03aecab016fe1d90c450e246c88bda2e6e0d9e46
// source: value_subscribe.scxml
// SCE-MAP: value_subscribe.scxml:19 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec" sce:encoding="cbor")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.value_subscribe

import com.sce.forge.runtime.Cbor
import com.sce.forge.runtime.CodecError
import com.sce.forge.runtime.Decoded
import com.sce.forge.runtime.MutableListSink
import com.sce.forge.runtime.SceCursor
import com.sce.forge.runtime.SceSink
import kotlin.jvm.JvmInline

/// The `value` element of [ValueSubscribe], 0 to 262144 UTF-8 bytes, held to that bound where a
/// value of it is made (docs/adr/0077 §3, docs/adr/0081 §2): its constructor is
/// private and [of] makes a value only of a text within the bound. The value it
/// holds cannot change after, so a value holds its bound for as long as it lives.
@JvmInline
value class ValueSubscribeValueText private constructor(val text: String) {
    companion object {
        /// The fewest UTF-8 bytes a value holds.
        const val LEAST: Int = 0

        /// The most UTF-8 bytes a value holds.
        const val MOST: Int = 262144

        /// `text` as a value of the bound, or `null` where it lies outside it.
        fun of(text: String): ValueSubscribeValueText? {
            val size = com.sce.forge.runtime.Utf8.size(text) ?: return null
            return if (size <= MOST) ValueSubscribeValueText(text) else null
        }

        /// The fewest UTF-8 bytes the bound holds, each zero: what a value made by
        /// default holds.
        fun fewest(): ValueSubscribeValueText = ValueSubscribeValueText("\u0000".repeat(LEAST))
    }
}

/// The `session_key` element of [ValueSubscribe], 0 to 256 bytes, held to that bound where a
/// value of it is made (docs/adr/0077 §3, docs/adr/0081 §2): its constructor is
/// private and [of] makes a value only of bytes within the bound. The value it
/// holds cannot change after, so a value holds its bound for as long as it lives.
@JvmInline
value class ValueSubscribeSessionKeyBytes private constructor(val bytes: ByteArray) {
    companion object {
        /// The fewest bytes a value holds.
        const val LEAST: Int = 0

        /// The most bytes a value holds.
        const val MOST: Int = 256

        /// `bytes` as a value of the bound, or `null` where it lies outside it.
        fun of(bytes: ByteArray): ValueSubscribeSessionKeyBytes? =
            if (bytes.size <= MOST) ValueSubscribeSessionKeyBytes(bytes) else null

        /// The fewest bytes the bound holds, each zero: what a value made by
        /// default holds.
        fun fewest(): ValueSubscribeSessionKeyBytes = ValueSubscribeSessionKeyBytes(ByteArray(LEAST))
    }
}

/// The `generation` element of [ValueSubscribe], 16 to 16 bytes, held to that bound where a
/// value of it is made (docs/adr/0077 §3, docs/adr/0081 §2): its constructor is
/// private and [of] makes a value only of bytes within the bound. The value it
/// holds cannot change after, so a value holds its bound for as long as it lives.
@JvmInline
value class ValueSubscribeGenerationBytes private constructor(val bytes: ByteArray) {
    companion object {
        /// The fewest bytes a value holds.
        const val LEAST: Int = 16

        /// The most bytes a value holds.
        const val MOST: Int = 16

        /// `bytes` as a value of the bound, or `null` where it lies outside it.
        fun of(bytes: ByteArray): ValueSubscribeGenerationBytes? =
            if (bytes.size in LEAST..MOST) ValueSubscribeGenerationBytes(bytes) else null

        /// The fewest bytes the bound holds, each zero: what a value made by
        /// default holds.
        fun fewest(): ValueSubscribeGenerationBytes = ValueSubscribeGenerationBytes(ByteArray(LEAST))
    }
}

/// The `after` element of [ValueSubscribe], 0 to 16777216 bytes, held to that bound where a
/// value of it is made (docs/adr/0077 §3, docs/adr/0081 §2): its constructor is
/// private and [of] makes a value only of bytes within the bound. The value it
/// holds cannot change after, so a value holds its bound for as long as it lives.
@JvmInline
value class ValueSubscribeAfterBytes private constructor(val bytes: ByteArray) {
    companion object {
        /// The fewest bytes a value holds.
        const val LEAST: Int = 0

        /// The most bytes a value holds.
        const val MOST: Int = 16777216

        /// `bytes` as a value of the bound, or `null` where it lies outside it.
        fun of(bytes: ByteArray): ValueSubscribeAfterBytes? =
            if (bytes.size <= MOST) ValueSubscribeAfterBytes(bytes) else null

        /// The fewest bytes the bound holds, each zero: what a value made by
        /// default holds.
        fun fewest(): ValueSubscribeAfterBytes = ValueSubscribeAfterBytes(ByteArray(LEAST))
    }
}

/// The entries a value of [ValueSubscribe] presents, which its encode reads
/// (docs/adr/0081 §2): any object that presents them is a source of it, which
/// [ValueSubscribe.encodeSource] writes.
interface ValueSubscribeSource {
    val number: ULong
    val value: ValueSubscribeValueText?
    val session_key: ValueSubscribeSessionKeyBytes?
    val generation: ValueSubscribeGenerationBytes?
    val version: ULong?
    val after: ValueSubscribeAfterBytes?
}

/**
 * One CBOR map (SCE_FORGE.md §4.6.1). Decode takes the keys in any order and
 * skips one this codec does not declare; encode writes the entries present in
 * ascending key order, every head in its shortest form. A required entry
 * starts at its type's default and an optional one absent (`null`), so
 * `ValueSubscribe()` is the infallible constructor every codec offers.
 */
data class ValueSubscribe(
    /** Map key 0, required. */
    override var number: ULong = 0uL,
    /** Map key 1. */
    override var value: ValueSubscribeValueText? = null,
    /** Map key 2. */
    override var session_key: ValueSubscribeSessionKeyBytes? = null,
    /** Map key 3. */
    override var generation: ValueSubscribeGenerationBytes? = null,
    /** Map key 4. */
    override var version: ULong? = null,
    /** Map key 5. */
    override var after: ValueSubscribeAfterBytes? = null,
) : ValueSubscribeSource {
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
        fun encodeSource(src: ValueSubscribeSource, w: SceSink): CodecError? {
            val _e_number = src.number
            val _e_value = src.value
            val _e_session_key = src.session_key
            val _e_generation = src.generation
            val _e_version = src.version
            val _e_after = src.after
            var count = 1UL
            if (_e_value != null) count++
            if (_e_session_key != null) count++
            if (_e_generation != null) count++
            if (_e_version != null) count++
            if (_e_after != null) count++
            Cbor.writeMapHead(w, count)?.let { return it }
            Cbor.writeUint(w, 0UL)?.let { return it }
            Cbor.writeUint(w, _e_number)?.let { return it }
            if (_e_value != null) {
                Cbor.writeUint(w, 1UL)?.let { return it }
                Cbor.writeText(w, _e_value.text)?.let { return it }
            }
            if (_e_session_key != null) {
                Cbor.writeUint(w, 2UL)?.let { return it }
                Cbor.writeBytes(w, _e_session_key.bytes)?.let { return it }
            }
            if (_e_generation != null) {
                Cbor.writeUint(w, 3UL)?.let { return it }
                Cbor.writeBytes(w, _e_generation.bytes)?.let { return it }
            }
            if (_e_version != null) {
                Cbor.writeUint(w, 4UL)?.let { return it }
                Cbor.writeUint(w, _e_version)?.let { return it }
            }
            if (_e_after != null) {
                Cbor.writeUint(w, 5UL)?.let { return it }
                Cbor.writeBytes(w, _e_after.bytes)?.let { return it }
            }
            return null
        }

        /**
         * Decode one map from [cursor]. On success the cursor advances past
         * it; a refusal answers the [CodecError] that refused the map
         * (docs/adr/0099, amendment of 2026-11-16), with the cursor left where
         * it was.
         */
        fun decode(cursor: SceCursor): Decoded<ValueSubscribe> {
            val mark = cursor.mark()
            val value = decodeAt(cursor)
            if (value is Decoded.Refused) cursor.reset(mark)
            return value
        }

        private fun decodeAt(c: SceCursor): Decoded<ValueSubscribe> {
            val count = Cbor.readMapLen(c).valueOr { _refused -> return _refused }
            var number: ULong? = null
            var value: String? = null
            var session_key: ByteArray? = null
            var generation: ByteArray? = null
            var version: ULong? = null
            var after: ByteArray? = null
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
                        if (value != null) return Decoded.Refused(CodecError.CborDuplicateKey)
                        value = Cbor.readText(c, 262144).valueOr { _refused -> return _refused }
                    }
                    2UL -> {
                        // A key given twice is not one map entry.
                        if (session_key != null) return Decoded.Refused(CodecError.CborDuplicateKey)
                        session_key = Cbor.readBytes(c, 256).valueOr { _refused -> return _refused }
                    }
                    3UL -> {
                        // A key given twice is not one map entry.
                        if (generation != null) return Decoded.Refused(CodecError.CborDuplicateKey)
                        generation = Cbor.readBytesExact(c, 16).valueOr { _refused -> return _refused }
                    }
                    4UL -> {
                        // A key given twice is not one map entry.
                        if (version != null) return Decoded.Refused(CodecError.CborDuplicateKey)
                        version = Cbor.readUint(c).valueOr { _refused -> return _refused }
                    }
                    5UL -> {
                        // A key given twice is not one map entry.
                        if (after != null) return Decoded.Refused(CodecError.CborDuplicateKey)
                        after = Cbor.readBytes(c, 16777216).valueOr { _refused -> return _refused }
                    }
                    else -> Cbor.skip(c).valueOr { _refused -> return _refused }
                }
            }
            return Decoded.Ok(
                ValueSubscribe(
                    number = number ?: return Decoded.Refused(CodecError.CborRequiredKeyMissing),
                    value = value?.let { ValueSubscribeValueText.of(it) ?: return Decoded.Refused(CodecError.CborOutOfRange) },
                    session_key = session_key?.let { ValueSubscribeSessionKeyBytes.of(it) ?: return Decoded.Refused(CodecError.CborOutOfRange) },
                    generation = generation?.let { ValueSubscribeGenerationBytes.of(it) ?: return Decoded.Refused(CodecError.CborWrongLength) },
                    version = version,
                    after = after?.let { ValueSubscribeAfterBytes.of(it) ?: return Decoded.Refused(CodecError.CborOutOfRange) },
                ),
            )
        }
    }
}
