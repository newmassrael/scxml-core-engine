// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package com.sce.forge.runtime

/**
 * The integer arithmetic contract's runtime half — SCE_FORGE.md Section
 * 3.4.1.
 *
 * An algorithm that declares `<sce:return may-fail="true">` returns an
 * [AlgorithmResult], and the generator lowers each of its integer `+ - * / %`
 * and unary `-` to one of the [SceChecked] helpers. A helper computes the
 * operation at the declared width or reports why it has no value there: an
 * overflow (a signed `MIN / -1` or `MIN % -1` included, which is one), or a
 * division by zero, refused before it is attempted.
 *
 * A helper reports by throwing [AlgorithmFailure], and the generated function
 * turns it into [AlgorithmResult.Failed] at its own boundary, so the throw
 * never leaves the algorithm: its caller reads a value, never an exception.
 * Checking a flag after every operation would do the same without the throw;
 * it would also make every expression a statement.
 */

/** Why a `may-fail` algorithm has no value to return. */
public enum class AlgorithmError(
    /** The failure's name in the contract — the spelling every backend shares. */
    public val contractName: String,
) {
    /** An integer result outside its declared width. */
    Overflow("overflow"),

    /** An integer `/` or `%` by zero. */
    DivideByZero("divide-by-zero"),

    /**
     * An append past the declared bound of a list ([SceChecked.roomFor]), of a
     * byte string or of a text ([SceChecked.addAll], [SceChecked.addText],
     * [SceChecked.addCodePoint]), or a string or a list past the bound of the
     * variable it is put in or of the return it is handed back by
     * ([SceChecked.bounded], [SceChecked.within]). The failure has one name on
     * every backend (SCE_FORGE.md Section 4.12).
     */
    CapacityExceeded("capacity-exceeded"),

    /**
     * A `<sce:require>` precondition that does not hold: an input outside the
     * algorithm's domain.
     */
    Precondition("precondition"),

    /**
     * An index below 0 or not below its collection's length, or a code point
     * appended to a text that is no Unicode scalar value (docs/adr/0184, D3).
     */
    OutOfRange("out-of-range"),

    /**
     * A text made a regular expression (`regexp(t)`, docs/adr/0149, D3) that is no
     * I-Regexp: RFC 9485's grammar stops in it.
     */
    InvalidRegexp("invalid-regexp"),

    /**
     * A text made a regular expression that is an I-Regexp whose Thompson automaton has
     * more states than the build's `regexp_nfa_states` (docs/adr/0149, D3).
     */
    RegexpTooLarge("regexp-too-large"),
}

/** What a `may-fail` algorithm returns: its value, or why it has none. */
public sealed class AlgorithmResult<out T> {
    public data class Ok<out T>(val value: T) : AlgorithmResult<T>()

    public data class Failed(val error: AlgorithmError) : AlgorithmResult<Nothing>()
}

/**
 * The internal signal from a [SceChecked] helper to the algorithm that called
 * it. Caught at that algorithm's boundary; never part of its signature.
 */
public class AlgorithmFailure(public val error: AlgorithmError) : RuntimeException(error.contractName)

/** Checked integer operations, one overload per SCE integer width. */
public object SceChecked {
    private fun fail(error: AlgorithmError): Nothing = throw AlgorithmFailure(error)

    /**
     * The value of a call to another `may-fail` algorithm, or its failure
     * passed on to the calling algorithm's own boundary (SCE_FORGE.md
     * Section 3.4.1).
     */
    public fun <T> take(result: AlgorithmResult<T>): T =
        when (result) {
            is AlgorithmResult.Ok -> result.value
            is AlgorithmResult.Failed -> fail(result.error)
        }

    /**
     * The value a reading found, or an out-of-range failure when it found none:
     * the variant an enum's `fromUnderlying` found for a number, which is what
     * `<alias>.fromNumber(n)` answers (SCE_FORGE.md Section 4.12), and the value
     * a lookup whose miss is an error found for a key. A number outside the enum
     * and a key outside the table fail as an index outside a collection does.
     */
    public fun <T : Any> found(value: T?): AlgorithmResult<T> =
        if (value == null) {
            AlgorithmResult.Failed(AlgorithmError.OutOfRange)
        } else {
            AlgorithmResult.Ok(value)
        }

    /**
     * [value] when it holds no more than [capacity] UTF-8 bytes — the bound a
     * string variable of a `sce-static` machine or the text an algorithm
     * returns declares — and a capacity failure otherwise. Counted in bytes, as every backend counts them, and not
     * in the UTF-16 units this platform's strings are made of, so a machine holds
     * the same value wherever it runs.
     */
    public fun bounded(value: String, capacity: Int): String {
        var bytes = 0L
        var i = 0
        while (i < value.length) {
            val unit = value[i].code
            when {
                unit < 0x80 -> bytes += 1
                unit < 0x800 -> bytes += 2
                unit in 0xD800..0xDBFF && i + 1 < value.length && value[i + 1].code in 0xDC00..0xDFFF -> {
                    bytes += 4
                    i++
                }
                else -> bytes += 3
            }
            i++
        }
        if (bytes > capacity) fail(AlgorithmError.CapacityExceeded)
        return value
    }

    /**
     * [bounded] for a byte string: a copy of [value] when it holds no more than
     * [capacity] bytes, and a capacity failure otherwise (docs/adr/0005, decision 2).
     *
     * A copy, because the array a machine holds must be its own: a payload's array is
     * the one the host raised the event with, and a host that kept it and wrote into it
     * would otherwise change what the machine holds, past any bound judged here.
     */
    public fun bounded(value: ByteArray, capacity: Int): ByteArray {
        if (value.size > capacity) fail(AlgorithmError.CapacityExceeded)
        return value.copyOf()
    }

    /**
     * [items] when it holds no more than [capacity] elements — the bound a list
     * variable of a `sce-static` machine declares — and a capacity failure
     * otherwise. A list an algorithm returns is held to the bound the algorithm
     * declared, which need not be the variable's, and a machine holds the same
     * list wherever it runs, so the list it takes is held to its own.
     */
    public fun <T> within(items: List<T>, capacity: Int): List<T> {
        if (items.size > capacity) fail(AlgorithmError.CapacityExceeded)
        return items
    }

    /**
     * [value], for an append to an algorithm's list, or of one byte to the byte
     * string it builds, that holds [size] elements of at most [capacity], where
     * it has room for one more; a capacity failure otherwise (SCE_FORGE.md
     * Section 4.12). The list's bound is part of its type, so the append fails
     * here where a bounded backend's would, though the list could grow. The
     * element is computed before it is handed here, so an element that fails is
     * the failure the append reports.
     */
    public fun <T> roomFor(size: Int, capacity: Int, value: T): T {
        if (size >= capacity) fail(AlgorithmError.CapacityExceeded)
        return value
    }

    /** `v` when it lies in `[lo, hi]`; an overflow otherwise. */
    private fun fit(v: Long, lo: Long, hi: Long): Long =
        if (v < lo || v > hi) fail(AlgorithmError.Overflow) else v

    private fun nonZero(b: Long) {
        if (b == 0L) fail(AlgorithmError.DivideByZero)
    }

    // Every width up to 32 bits computes exactly in `Long` and is then held
    // to its own range. Division truncates toward zero and `%` takes the
    // dividend's sign, as `Long` does (SCE_FORGE.md Section 3.4.1).
    private fun add(a: Long, b: Long, lo: Long, hi: Long): Long = fit(a + b, lo, hi)
    private fun sub(a: Long, b: Long, lo: Long, hi: Long): Long = fit(a - b, lo, hi)
    private fun mul(a: Long, b: Long, lo: Long, hi: Long): Long = fit(a * b, lo, hi)
    private fun div(a: Long, b: Long, lo: Long, hi: Long): Long {
        nonZero(b)
        return fit(a / b, lo, hi)
    }

    // A remainder whose quotient overflows has no value either: `MIN % -1`
    // fails as `MIN / -1` does, on every backend.
    private fun rem(a: Long, b: Long, lo: Long, hi: Long): Long {
        div(a, b, lo, hi)
        return a % b
    }

    private fun neg(a: Long, lo: Long, hi: Long): Long = fit(-a, lo, hi)

    private const val I8_MIN = Byte.MIN_VALUE.toLong()
    private const val I8_MAX = Byte.MAX_VALUE.toLong()
    private const val I16_MIN = Short.MIN_VALUE.toLong()
    private const val I16_MAX = Short.MAX_VALUE.toLong()
    private const val I32_MIN = Int.MIN_VALUE.toLong()
    private const val I32_MAX = Int.MAX_VALUE.toLong()
    private const val U8_MAX = 0xFFL
    private const val U16_MAX = 0xFFFFL
    private const val U32_MAX = 0xFFFF_FFFFL

    public fun add(a: Byte, b: Byte): Byte = add(a.toLong(), b.toLong(), I8_MIN, I8_MAX).toByte()
    public fun sub(a: Byte, b: Byte): Byte = sub(a.toLong(), b.toLong(), I8_MIN, I8_MAX).toByte()
    public fun mul(a: Byte, b: Byte): Byte = mul(a.toLong(), b.toLong(), I8_MIN, I8_MAX).toByte()
    public fun div(a: Byte, b: Byte): Byte = div(a.toLong(), b.toLong(), I8_MIN, I8_MAX).toByte()
    public fun rem(a: Byte, b: Byte): Byte = rem(a.toLong(), b.toLong(), I8_MIN, I8_MAX).toByte()
    public fun neg(a: Byte): Byte = neg(a.toLong(), I8_MIN, I8_MAX).toByte()

    public fun add(a: Short, b: Short): Short = add(a.toLong(), b.toLong(), I16_MIN, I16_MAX).toShort()
    public fun sub(a: Short, b: Short): Short = sub(a.toLong(), b.toLong(), I16_MIN, I16_MAX).toShort()
    public fun mul(a: Short, b: Short): Short = mul(a.toLong(), b.toLong(), I16_MIN, I16_MAX).toShort()
    public fun div(a: Short, b: Short): Short = div(a.toLong(), b.toLong(), I16_MIN, I16_MAX).toShort()
    public fun rem(a: Short, b: Short): Short = rem(a.toLong(), b.toLong(), I16_MIN, I16_MAX).toShort()
    public fun neg(a: Short): Short = neg(a.toLong(), I16_MIN, I16_MAX).toShort()

    public fun add(a: Int, b: Int): Int = add(a.toLong(), b.toLong(), I32_MIN, I32_MAX).toInt()
    public fun sub(a: Int, b: Int): Int = sub(a.toLong(), b.toLong(), I32_MIN, I32_MAX).toInt()
    public fun mul(a: Int, b: Int): Int = mul(a.toLong(), b.toLong(), I32_MIN, I32_MAX).toInt()
    public fun div(a: Int, b: Int): Int = div(a.toLong(), b.toLong(), I32_MIN, I32_MAX).toInt()
    public fun rem(a: Int, b: Int): Int = rem(a.toLong(), b.toLong(), I32_MIN, I32_MAX).toInt()
    public fun neg(a: Int): Int = neg(a.toLong(), I32_MIN, I32_MAX).toInt()

    public fun add(a: UByte, b: UByte): UByte = add(a.toLong(), b.toLong(), 0L, U8_MAX).toUByte()
    public fun sub(a: UByte, b: UByte): UByte = sub(a.toLong(), b.toLong(), 0L, U8_MAX).toUByte()
    public fun mul(a: UByte, b: UByte): UByte = mul(a.toLong(), b.toLong(), 0L, U8_MAX).toUByte()
    public fun div(a: UByte, b: UByte): UByte = div(a.toLong(), b.toLong(), 0L, U8_MAX).toUByte()
    public fun rem(a: UByte, b: UByte): UByte = rem(a.toLong(), b.toLong(), 0L, U8_MAX).toUByte()
    public fun neg(a: UByte): UByte = neg(a.toLong(), 0L, U8_MAX).toUByte()

    public fun add(a: UShort, b: UShort): UShort = add(a.toLong(), b.toLong(), 0L, U16_MAX).toUShort()
    public fun sub(a: UShort, b: UShort): UShort = sub(a.toLong(), b.toLong(), 0L, U16_MAX).toUShort()
    public fun mul(a: UShort, b: UShort): UShort = mul(a.toLong(), b.toLong(), 0L, U16_MAX).toUShort()
    public fun div(a: UShort, b: UShort): UShort = div(a.toLong(), b.toLong(), 0L, U16_MAX).toUShort()
    public fun rem(a: UShort, b: UShort): UShort = rem(a.toLong(), b.toLong(), 0L, U16_MAX).toUShort()
    public fun neg(a: UShort): UShort = neg(a.toLong(), 0L, U16_MAX).toUShort()

    public fun add(a: UInt, b: UInt): UInt = add(a.toLong(), b.toLong(), 0L, U32_MAX).toUInt()
    public fun sub(a: UInt, b: UInt): UInt = sub(a.toLong(), b.toLong(), 0L, U32_MAX).toUInt()
    public fun mul(a: UInt, b: UInt): UInt = mul(a.toLong(), b.toLong(), 0L, U32_MAX).toUInt()
    public fun div(a: UInt, b: UInt): UInt = div(a.toLong(), b.toLong(), 0L, U32_MAX).toUInt()
    public fun rem(a: UInt, b: UInt): UInt = rem(a.toLong(), b.toLong(), 0L, U32_MAX).toUInt()
    public fun neg(a: UInt): UInt = neg(a.toLong(), 0L, U32_MAX).toUInt()

    // 64 bits have no wider type to compute in, so each operation asks [Range64]
    // on which side of its type's range its exact result lies.
    private fun inRange(side: RangeSide) {
        if (side != RangeSide.Inside) fail(AlgorithmError.Overflow)
    }

    public fun add(a: Long, b: Long): Long {
        inRange(Range64.add(a, b))
        return a + b
    }

    public fun sub(a: Long, b: Long): Long {
        inRange(Range64.sub(a, b))
        return a - b
    }

    public fun mul(a: Long, b: Long): Long {
        inRange(Range64.mul(a, b))
        return a * b
    }

    public fun div(a: Long, b: Long): Long {
        nonZero(b)
        if (a == Long.MIN_VALUE && b == -1L) fail(AlgorithmError.Overflow)
        return a / b
    }

    public fun rem(a: Long, b: Long): Long {
        div(a, b)
        return a % b
    }

    public fun neg(a: Long): Long {
        if (a == Long.MIN_VALUE) fail(AlgorithmError.Overflow)
        return -a
    }

    public fun add(a: ULong, b: ULong): ULong {
        inRange(Range64.add(a, b))
        return a + b
    }

    public fun sub(a: ULong, b: ULong): ULong {
        inRange(Range64.sub(a, b))
        return a - b
    }

    public fun mul(a: ULong, b: ULong): ULong {
        inRange(Range64.mul(a, b))
        return a * b
    }

    public fun div(a: ULong, b: ULong): ULong {
        if (b == 0uL) fail(AlgorithmError.DivideByZero)
        return a / b
    }

    public fun rem(a: ULong, b: ULong): ULong {
        if (b == 0uL) fail(AlgorithmError.DivideByZero)
        return a % b
    }

    public fun neg(a: ULong): ULong {
        if (a != 0uL) fail(AlgorithmError.Overflow)
        return a
    }

    // A value stored where a narrower integer type is declared is the same
    // value, or an overflow when the type cannot hold it — never a wrapped
    // one. The value arrives as `Long` (from a signed type) or `ULong` (from
    // an unsigned one), either of which holds it exactly, so one overload per
    // target and signedness serves every source width. A pair whose every
    // value fits (`Long` from signed, `ULong` from unsigned) has none: the
    // generator emits no check there.
    private fun fitUnsigned(v: ULong, hi: Long): Long =
        if (v > hi.toULong()) fail(AlgorithmError.Overflow) else v.toLong()

    public fun narrowToByte(v: Long): Byte = fit(v, I8_MIN, I8_MAX).toByte()
    public fun narrowToByte(v: ULong): Byte = fitUnsigned(v, I8_MAX).toByte()
    public fun narrowToShort(v: Long): Short = fit(v, I16_MIN, I16_MAX).toShort()
    public fun narrowToShort(v: ULong): Short = fitUnsigned(v, I16_MAX).toShort()
    public fun narrowToInt(v: Long): Int = fit(v, I32_MIN, I32_MAX).toInt()
    public fun narrowToInt(v: ULong): Int = fitUnsigned(v, I32_MAX).toInt()
    public fun narrowToLong(v: ULong): Long = fitUnsigned(v, Long.MAX_VALUE)
    public fun narrowToUByte(v: Long): UByte = fit(v, 0L, U8_MAX).toUByte()
    public fun narrowToUByte(v: ULong): UByte = fitUnsigned(v, U8_MAX).toUByte()
    public fun narrowToUShort(v: Long): UShort = fit(v, 0L, U16_MAX).toUShort()
    public fun narrowToUShort(v: ULong): UShort = fitUnsigned(v, U16_MAX).toUShort()
    public fun narrowToUInt(v: Long): UInt = fit(v, 0L, U32_MAX).toUInt()
    public fun narrowToUInt(v: ULong): UInt = fitUnsigned(v, U32_MAX).toUInt()
    public fun narrowToULong(v: Long): ULong =
        if (v < 0L) fail(AlgorithmError.Overflow) else v.toULong()

    // The element at `i`, or an out-of-range failure when `i` is below 0 or
    // not below the array's size — never an `IndexOutOfBoundsException`. The
    // index arrives as `Long`, which holds every SCE index exactly except an
    // unsigned 64-bit one past `Long.MAX_VALUE`, and that is out of range
    // anyway. The unsigned arrays are still experimental in the stdlib, so
    // their overloads opt in, as `SceListBuf`'s conversions do.
    private fun inside(i: Long, size: Int): Int =
        if (i < 0L || i >= size.toLong()) fail(AlgorithmError.OutOfRange) else i.toInt()

    // `i` as an index into a collection of `size` elements, or the same
    // out-of-range failure. For a `SceListBuf`, whose element type picks its
    // reader (`getUInt`, …) rather than an overload of `at`.
    public fun index(i: Long, size: Int): Int = inside(i, size)

    // The appends to [buf], the byte string or the text an algorithm builds of
    // at most `capacity` bytes: each made whole where the buffer has room for all
    // of it, and a capacity failure with nothing appended where it has not
    // (SCE_FORGE.md Section 4.12). The bound is part of the type of what is
    // built, so the append fails here where a bounded backend's would, though
    // the buffer could grow.
    public fun addAll(buf: SceByteBuf, capacity: Int, bytes: ByteArray) {
        if (bytes.size > capacity - buf.size) fail(AlgorithmError.CapacityExceeded)
        buf.addAll(bytes)
    }

    // The append of a text: its UTF-8 bytes.
    public fun addText(buf: SceByteBuf, capacity: Int, text: String): Unit =
        addAll(buf, capacity, text.encodeToByteArray())

    // The append of a code point to a text buffer (docs/adr/0184, D3): its UTF-8
    // encoding. One that is no Unicode scalar value fails out of range; a body
    // that does not declare `may-fail` appends only one the build proved a scalar
    // value, so there the capacity failure is the only one.
    public fun addCodePoint(buf: SceByteBuf, capacity: Int, c: UInt) {
        if (!SceByteBuf.isScalar(c)) fail(AlgorithmError.OutOfRange)
        if (SceByteBuf.utf8Size(c) > capacity - buf.size) fail(AlgorithmError.CapacityExceeded)
        buf.addScalar(c)
    }

    public fun at(xs: ByteArray, i: Long): Byte = xs[inside(i, xs.size)]
    @OptIn(ExperimentalUnsignedTypes::class)
    public fun at(xs: UByteArray, i: Long): UByte = xs[inside(i, xs.size)]
    public fun at(xs: ShortArray, i: Long): Short = xs[inside(i, xs.size)]
    @OptIn(ExperimentalUnsignedTypes::class)
    public fun at(xs: UShortArray, i: Long): UShort = xs[inside(i, xs.size)]
    public fun at(xs: IntArray, i: Long): Int = xs[inside(i, xs.size)]
    @OptIn(ExperimentalUnsignedTypes::class)
    public fun at(xs: UIntArray, i: Long): UInt = xs[inside(i, xs.size)]
    public fun at(xs: LongArray, i: Long): Long = xs[inside(i, xs.size)]
    @OptIn(ExperimentalUnsignedTypes::class)
    public fun at(xs: ULongArray, i: Long): ULong = xs[inside(i, xs.size)]
    public fun at(xs: FloatArray, i: Long): Float = xs[inside(i, xs.size)]
    public fun at(xs: DoubleArray, i: Long): Double = xs[inside(i, xs.size)]
    public fun at(xs: BooleanArray, i: Long): Boolean = xs[inside(i, xs.size)]

    // A `list<T>` variable of a `sce-static` machine is an immutable `List`, which
    // reads the same way: below 0 or not below the size is the same failure.
    public fun <T> at(xs: List<T>, i: Long): T = xs[inside(i, xs.size)]

    // The checked shifts of a `may-fail` body (SCE_FORGE.md Section 3.4.1, "The
    // width of a shift"): a count below 0 has no exact result and fails
    // out of range; every other count is the shift [SceWrapping] makes. The
    // count arrives as `Long`, which holds every count that may be below 0.
    private fun places(n: Long): ULong = if (n < 0L) fail(AlgorithmError.OutOfRange) else n.toULong()

    public fun shl(a: Byte, n: Long): Byte = SceWrapping.shl(a, places(n))
    public fun shr(a: Byte, n: Long): Byte = SceWrapping.shr(a, places(n))
    public fun ushr(a: Byte, n: Long): Byte = SceWrapping.ushr(a, places(n))
    public fun shl(a: Short, n: Long): Short = SceWrapping.shl(a, places(n))
    public fun shr(a: Short, n: Long): Short = SceWrapping.shr(a, places(n))
    public fun ushr(a: Short, n: Long): Short = SceWrapping.ushr(a, places(n))
    public fun shl(a: Int, n: Long): Int = SceWrapping.shl(a, places(n))
    public fun shr(a: Int, n: Long): Int = SceWrapping.shr(a, places(n))
    public fun ushr(a: Int, n: Long): Int = SceWrapping.ushr(a, places(n))
    public fun shl(a: Long, n: Long): Long = SceWrapping.shl(a, places(n))
    public fun shr(a: Long, n: Long): Long = SceWrapping.shr(a, places(n))
    public fun ushr(a: Long, n: Long): Long = SceWrapping.ushr(a, places(n))
    public fun shl(a: UByte, n: Long): UByte = SceWrapping.shl(a, places(n))
    public fun shr(a: UByte, n: Long): UByte = SceWrapping.shr(a, places(n))
    public fun ushr(a: UByte, n: Long): UByte = SceWrapping.ushr(a, places(n))
    public fun shl(a: UShort, n: Long): UShort = SceWrapping.shl(a, places(n))
    public fun shr(a: UShort, n: Long): UShort = SceWrapping.shr(a, places(n))
    public fun ushr(a: UShort, n: Long): UShort = SceWrapping.ushr(a, places(n))
    public fun shl(a: UInt, n: Long): UInt = SceWrapping.shl(a, places(n))
    public fun shr(a: UInt, n: Long): UInt = SceWrapping.shr(a, places(n))
    public fun ushr(a: UInt, n: Long): UInt = SceWrapping.ushr(a, places(n))
    public fun shl(a: ULong, n: Long): ULong = SceWrapping.shl(a, places(n))
    public fun shr(a: ULong, n: Long): ULong = SceWrapping.shr(a, places(n))
    public fun ushr(a: ULong, n: Long): ULong = SceWrapping.ushr(a, places(n))
}

/** Where the exact result of an integer operation lies against the range of its type. */
internal enum class RangeSide { Below, Inside, Above }

/**
 * The bound tests of the 64-bit operations, which have no wider type to compute
 * in: each says on which side of `Long`'s or `ULong`'s range the exact result
 * lies, from the operands or from the wrapped result (Warren, Hacker's Delight,
 * section 2-13). [SceChecked] fails outside the range and [SceSaturating] answers
 * the bound the result passed, so both read the one test.
 */
internal object Range64 {
    // A sum past either bound has operands of one sign, and lies on their side.
    fun add(a: Long, b: Long): RangeSide {
        val r = a + b
        return when {
            ((a xor r) and (b xor r)) >= 0L -> RangeSide.Inside
            a < 0L -> RangeSide.Below
            else -> RangeSide.Above
        }
    }

    // A difference past either bound has operands of opposite signs, and lies
    // on the minuend's side.
    fun sub(a: Long, b: Long): RangeSide {
        val r = a - b
        return when {
            ((a xor b) and (a xor r)) >= 0L -> RangeSide.Inside
            a < 0L -> RangeSide.Below
            else -> RangeSide.Above
        }
    }

    // A product past either bound lies above the range when its operands have
    // one sign, and below it otherwise. `MIN * -1` is tested by name: its
    // wrapped result is `MIN`, and `MIN / -1` is `MIN` again, so the division
    // that tests every other product does not see it.
    fun mul(a: Long, b: Long): RangeSide {
        if (a == 0L || b == 0L) return RangeSide.Inside
        val overflow = (a == -1L && b == Long.MIN_VALUE) ||
            (b == -1L && a == Long.MIN_VALUE) ||
            (a * b) / b != a
        return when {
            !overflow -> RangeSide.Inside
            (a < 0L) == (b < 0L) -> RangeSide.Above
            else -> RangeSide.Below
        }
    }

    fun add(a: ULong, b: ULong): RangeSide = if (a + b < a) RangeSide.Above else RangeSide.Inside

    fun sub(a: ULong, b: ULong): RangeSide = if (b > a) RangeSide.Below else RangeSide.Inside

    fun mul(a: ULong, b: ULong): RangeSide =
        if (a != 0uL && b != 0uL && (a * b) / b != a) RangeSide.Above else RangeSide.Inside
}
