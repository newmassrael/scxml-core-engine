// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

package com.sce.forge.runtime

/**
 * Byte-buffer-build support for `sce:kind="algorithm"`. See SCE_FORGE.md
 * Section 4.12.
 */

/**
 * Growable output buffer for a `bytes`-returning algorithm, backed by a
 * primitive [ByteArray].
 *
 * This is the Kotlin half of the byte-buffer-build primitive set: a bounded
 * growable buffer seeded empty, filled forward-only through [add] / [addAll],
 * and converted once at the return through [toByteArray]. It exists because
 * the obvious stdlib spelling does not fit the contract. `MutableList<Byte>`
 * stores each byte as a boxed reference in an `Object[]`, so a buffer of N
 * bytes costs N pointers plus a per-read unboxing, and the final conversion
 * walks the list. Nothing in the SCXML asked for a collection — the author
 * declared a capacity and a byte count.
 *
 * `initialCapacity` is the author's `capacity` attribute, so a buffer whose
 * contents stay within the declared bound allocates exactly once. Exceeding it
 * is not an error on this backend: the buffer grows, which is the behaviour
 * SCE_FORGE.md Section 4.12's backend table documents for Kotlin (the bounded
 * backends, Rust and C11, are the ones that surface overflow).
 */
public class SceByteBuf(initialCapacity: Int = 0) {
    private var buf: ByteArray = ByteArray(if (initialCapacity > 0) initialCapacity else 0)
    private var len: Int = 0

    /** Bytes appended so far. */
    public val size: Int get() = len

    /** Append one byte. */
    public fun add(b: Byte) {
        reserve(len + 1)
        buf[len] = b
        len += 1
    }

    /** Append every byte of [bytes], in order. */
    public fun addAll(bytes: ByteArray) {
        if (bytes.isEmpty()) return
        reserve(len + bytes.size)
        bytes.copyInto(buf, len)
        len += bytes.size
    }

    /**
     * The byte at [i], unsigned as every SCE byte is — for a body that reads
     * back what it has appended. An index outside the bytes appended so far
     * is an error even inside the allocated array; a `may-fail` body checks
     * it first (`SceChecked.index`), so there it never throws.
     */
    public fun getUByte(i: Int): UByte {
        if (i < 0 || i >= len) throw IndexOutOfBoundsException("index $i, size $len")
        return buf[i].toUByte()
    }

    /** The appended bytes, as an independent array. */
    public fun toByteArray(): ByteArray = buf.copyOf(len)

    /**
     * Append the UTF-8 encoding of the code point [c], one to four bytes: what an
     * append of a code point to a text buffer writes (docs/adr/0184, D3), the
     * buffer this one, which grows past its bound as every buffer of this backend
     * does. A code point that is no scalar value ([isScalar]) is appended as
     * U+FFFD, the replacement character: a body that does not declare
     * `may-fail` appends only a code point the build proved a scalar value, so
     * the fallback is never reached, as on every backend, and one that does
     * checks it first ([SceChecked.addCodePoint]).
     */
    public fun addCodePoint(c: UInt) {
        val p = if (isScalar(c)) c else 0xFFFDu
        when {
            p < 0x80u -> add(p.toByte())
            p < 0x800u -> {
                add((0xC0u or (p shr 6)).toByte())
                add((0x80u or (p and 0x3Fu)).toByte())
            }
            p < 0x10000u -> {
                add((0xE0u or (p shr 12)).toByte())
                add((0x80u or ((p shr 6) and 0x3Fu)).toByte())
                add((0x80u or (p and 0x3Fu)).toByte())
            }
            else -> {
                add((0xF0u or (p shr 18)).toByte())
                add((0x80u or ((p shr 12) and 0x3Fu)).toByte())
                add((0x80u or ((p shr 6) and 0x3Fu)).toByte())
                add((0x80u or (p and 0x3Fu)).toByte())
            }
        }
    }

    /**
     * The bytes appended so far read as UTF-8: the text a text buffer built
     * (docs/adr/0184, D3). Each append to one is a whole text or one encoded
     * scalar value, so the bytes are well formed and the reading replaces
     * nothing.
     */
    public fun toText(): String = buf.decodeToString(0, len)

    /**
     * Grow the backing array to hold at least [needed] bytes. Doubling keeps
     * append amortized O(1); the `needed` seed covers a buffer declared with
     * capacity 0, where doubling alone would never leave zero.
     */
    private fun reserve(needed: Int) {
        if (needed <= buf.size) return
        var next = if (buf.size == 0) needed else buf.size
        while (next < needed) next *= 2
        buf = buf.copyOf(next)
    }

    public companion object {
        /**
         * Whether [c] is a Unicode scalar value: no surrogate (U+D800..U+DFFF)
         * and not past U+10FFFF (The Unicode Standard, chapter 3, D76).
         */
        public fun isScalar(c: UInt): Boolean = c < 0xD800u || (c > 0xDFFFu && c <= 0x10FFFFu)
    }
}

/**
 * Growable output buffer for a `list<T>`-returning algorithm, one class for
 * every fixed-width element type.
 *
 * Every admitted element fits one 64-bit slot without loss. A signed or
 * unsigned integer is stored as its bits (`ULong.toLong()` reinterprets, a
 * narrower value widens). A `float32` or `float64` is stored as the raw bits
 * of a `Double`, and `Float` to `Double` is exact. A `bool` is stored as
 * 0 or 1. The return converts once to the primitive array the signature
 * declares, which is the same one copy [SceByteBuf.toByteArray] makes.
 *
 * ⚠ Why one class rather than one per width. Kotlin has no generics over
 * primitives, so a per-width design is seven near-identical classes
 * (`LongArray`, `IntArray`, ... `BooleanArray`) kept in step by hand, which
 * is how the stdlib does it. One slot width costs memory: eight bytes per
 * element where an `int8` list would need one. It buys a single
 * implementation of growth and conversion. The buffers this kind builds are
 * bounded by an author-declared capacity, so the memory trade is bounded
 * too. `MutableList<Long>` is rejected for the reason [SceByteBuf] gives.
 *
 * `initialCapacity` is the author's `capacity` attribute. Exceeding it grows
 * the buffer, as SCE_FORGE.md Section 4.12's backend table documents for
 * Kotlin.
 */
public class SceListBuf(initialCapacity: Int = 0) {
    private var slots: LongArray = LongArray(if (initialCapacity > 0) initialCapacity else 0)
    private var len: Int = 0

    /** Elements appended so far. */
    public val size: Int get() = len

    /**
     * Empty the buffer, keeping the slots it has grown: a list local that takes
     * whole the list another algorithm returns holds that list alone after
     * (SCE_FORGE.md Section 4.12, "Where a list crosses").
     */
    public fun clear() {
        len = 0
    }

    public fun add(v: Long): Unit = push(v)
    public fun add(v: Int): Unit = push(v.toLong())
    public fun add(v: Short): Unit = push(v.toLong())
    public fun add(v: Byte): Unit = push(v.toLong())
    public fun add(v: ULong): Unit = push(v.toLong())
    public fun add(v: UInt): Unit = push(v.toLong())
    public fun add(v: UShort): Unit = push(v.toLong())
    public fun add(v: UByte): Unit = push(v.toLong())
    public fun add(v: Double): Unit = push(v.toRawBits())
    public fun add(v: Float): Unit = push(v.toDouble().toRawBits())
    public fun add(v: Boolean): Unit = push(if (v) 1L else 0L)

    // The element at `i`, read back as the type it was appended as — one
    // reader per element type, since every element shares a 64-bit slot. A
    // body that reads its own buffer (a breadth-first walk's queue) calls
    // these; an index outside the elements appended so far is an error even
    // where it falls inside the allocated slots, which hold nothing yet. A
    // `may-fail` body checks the index first (`SceChecked.index`), so there
    // it never throws.
    public fun getLong(i: Int): Long = slots[element(i)]
    public fun getInt(i: Int): Int = slots[element(i)].toInt()
    public fun getShort(i: Int): Short = slots[element(i)].toShort()
    public fun getByte(i: Int): Byte = slots[element(i)].toByte()
    public fun getULong(i: Int): ULong = slots[element(i)].toULong()
    public fun getUInt(i: Int): UInt = slots[element(i)].toUInt()
    public fun getUShort(i: Int): UShort = slots[element(i)].toUShort()
    public fun getUByte(i: Int): UByte = slots[element(i)].toUByte()
    public fun getDouble(i: Int): Double = Double.fromBits(slots[element(i)])
    public fun getFloat(i: Int): Float = Double.fromBits(slots[element(i)]).toFloat()
    public fun getBoolean(i: Int): Boolean = slots[element(i)] != 0L

    private fun element(i: Int): Int {
        if (i < 0 || i >= len) throw IndexOutOfBoundsException("index $i, size $len")
        return i
    }

    public fun toLongArray(): LongArray = slots.copyOf(len)
    public fun toIntArray(): IntArray = IntArray(len) { slots[it].toInt() }
    public fun toShortArray(): ShortArray = ShortArray(len) { slots[it].toShort() }
    public fun toByteArray(): ByteArray = ByteArray(len) { slots[it].toByte() }
    public fun toDoubleArray(): DoubleArray = DoubleArray(len) { Double.fromBits(slots[it]) }
    public fun toFloatArray(): FloatArray = FloatArray(len) { Double.fromBits(slots[it]).toFloat() }
    public fun toBooleanArray(): BooleanArray = BooleanArray(len) { slots[it] != 0L }

    // Unsigned returns are views over the signed array of the same width: the
    // bits are already the unsigned value, so no second copy is made.
    @OptIn(ExperimentalUnsignedTypes::class)
    public fun toULongArray(): ULongArray = toLongArray().asULongArray()

    @OptIn(ExperimentalUnsignedTypes::class)
    public fun toUIntArray(): UIntArray = toIntArray().asUIntArray()

    @OptIn(ExperimentalUnsignedTypes::class)
    public fun toUShortArray(): UShortArray = toShortArray().asUShortArray()

    @OptIn(ExperimentalUnsignedTypes::class)
    public fun toUByteArray(): UByteArray = toByteArray().asUByteArray()

    private fun push(bits: Long) {
        if (len == slots.size) {
            val next = if (slots.isEmpty()) 1 else slots.size * 2
            slots = slots.copyOf(next)
        }
        slots[len] = bits
        len += 1
    }
}
