// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

package com.sce.forge.runtime

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * Sanity tests for sce_forge_runtime. These verify that the algorithms produce
 * the same numerical results as the C++/Rust/Python implementations on the
 * same inputs (de-facto cross-language conformance until a dedicated harness
 * exists), and that the HAL interfaces enforce their contracts at compile
 * time.
 */
class SmokeTests {

    @Test
    fun linearMidpoint() {
        val axis = doubleArrayOf(0.0, 1.0, 2.0, 3.0)
        val vals = doubleArrayOf(10.0, 20.0, 30.0, 40.0)
        assertEquals(25.0, linear(axis, vals, 1.5), 1e-12)
    }

    @Test
    fun bilinearCentre() {
        val ax = doubleArrayOf(0.0, 1.0)
        val ay = doubleArrayOf(0.0, 1.0)
        val tab = arrayOf(
            doubleArrayOf(0.0, 1.0),
            doubleArrayOf(2.0, 3.0),
        )
        assertEquals(1.5, bilinear(ax, ay, tab, 0.5, 0.5), 1e-12)
    }

    @Test
    fun movingAverageFirstSample() {
        val ma = MovingAverage(window = 4)
        assertEquals(1.0, ma.update(1.0), 1e-12)
    }

    @Test
    fun lowPassFirstSamplePassesThrough() {
        val lp = LowPass(alpha = 0.1)
        assertEquals(7.0, lp.update(7.0), 1e-12)
    }

    @Test
    fun debounceUntilFilled() {
        val db = Debounce<Boolean>(window = 3)
        assertEquals(true, db.update(true))
        assertEquals(false, db.update(false))
    }

    private class DummyTimer : Timer {
        override fun startPeriodic(intervalMs: Long, callback: () -> Unit) {}
        override fun startOneShot(delayMs: Long, callback: () -> Unit) {}
        override fun cancel() {}
    }

    @Test
    fun timerInterfaceIsImplementable() {
        val t: Timer = DummyTimer()
        t.cancel()
    }

    private enum class AlertTag { LOW, HIGH }
    private class AlertDomain : EventDomain<AlertTag>

    @Test
    fun thresholdStateTransitions() {
        val st = ThresholdState()
        assertTrue(st.enterIf(true))
        assertFalse(st.enterIf(true))
        assertTrue(st.leaveIf(true))
    }

    @Test
    fun eventQueuePushAndIterate() {
        val q = EventQueue<AlertTag>()
        assertTrue(q.isEmpty())
        q.push(AlertTag.HIGH)
        q.push(AlertTag.LOW)
        assertEquals(2, q.size)
        assertEquals(AlertTag.HIGH, q[0])
        assertEquals(AlertTag.LOW, q[1])
    }

    /**
     * An append to an algorithm's list takes the element while the list holds
     * fewer than its bound, and at the bound fails capacity-exceeded, whatever
     * the list it is added to could hold.
     */
    @Test
    fun anAppendIsHeldToItsListsBound() {
        val list = SceListBuf(1)
        list.add(SceChecked.roomFor(list.size, 2, 7L))
        list.add(SceChecked.roomFor(list.size, 2, 8L))
        assertEquals(2, list.size)
        val past = assertFailsWith<AlgorithmFailure> { list.add(SceChecked.roomFor(list.size, 2, 9L)) }
        assertEquals(AlgorithmError.CapacityExceeded, past.error)
        assertEquals(2, list.size)
    }

    @Test
    fun byteBufAppendsForwardOnly() {
        val b = SceByteBuf(4)
        b.add(0x11)
        b.addAll(byteArrayOf(0x22, 0x33))
        assertEquals(3, b.size)
        assertTrue(byteArrayOf(0x11, 0x22, 0x33).contentEquals(b.toByteArray()))
    }

    @Test
    fun byteBufGrowsPastItsInitialCapacity() {
        // The buffer itself states no bound: its capacity is the size it starts
        // at, and an append past it widens the buffer. The bound of what an
        // algorithm builds is held by the append (`SceChecked.addAll`).
        val b = SceByteBuf(2)
        for (i in 0 until 9) b.add(i.toByte())
        assertEquals(9, b.size)
        assertTrue(ByteArray(9) { it.toByte() }.contentEquals(b.toByteArray()))
    }

    @Test
    fun byteBufSeededEmptyStillGrows() {
        // A capacity-0 buffer is the case doubling alone cannot leave.
        val b = SceByteBuf(0)
        assertEquals(0, b.toByteArray().size)
        b.addAll(byteArrayOf(0x01, 0x02))
        b.add(0x03)
        assertTrue(byteArrayOf(0x01, 0x02, 0x03).contentEquals(b.toByteArray()))
    }

    @Test
    fun checkedCodePointIsAppendedAsItsUtf8Bytes() {
        // docs/adr/0184, D3: one to four bytes, read back as the text they encode,
        // the last of them on the bound of ten.
        val b = SceByteBuf(0)
        SceChecked.addCodePoint(b, 10, 0x41u)
        SceChecked.addCodePoint(b, 10, 0xE9u)
        SceChecked.addCodePoint(b, 10, 0x20ACu)
        SceChecked.addCodePoint(b, 10, 0x10FFFFu)
        val expected = byteArrayOf(
            0x41, 0xC3.toByte(), 0xA9.toByte(), 0xE2.toByte(), 0x82.toByte(), 0xAC.toByte(),
            0xF4.toByte(), 0x8F.toByte(), 0xBF.toByte(), 0xBF.toByte(),
        )
        assertTrue(expected.contentEquals(b.toByteArray()))
        val text = b.toText()
        // A, e-acute and the euro sign one UTF-16 unit each, U+10FFFF a pair.
        assertEquals(5, text.length)
        assertTrue(expected.contentEquals(text.encodeToByteArray()))
    }

    @Test
    fun checkedCodePointFailsOutOfRangeAndAppendsNothing() {
        val b = SceByteBuf(0)
        for (c in listOf(0xD800u, 0xDFFFu, 0x110000u, UInt.MAX_VALUE)) {
            val failure = assertFailsWith<AlgorithmFailure> { SceChecked.addCodePoint(b, 6, c) }
            assertEquals(AlgorithmError.OutOfRange, failure.error)
        }
        assertEquals(0, b.size)
        SceChecked.addCodePoint(b, 6, 0xD7FFu)
        SceChecked.addCodePoint(b, 6, 0xE000u)
        assertEquals(6, b.size)
    }

    @Test
    fun checkedAppendsAreMadeWholeOrNotAtAll() {
        // docs/adr/0184, D1: what is built lies within the bound of what is
        // returned. The euro sign is three bytes: it ends on the bound, and lies
        // across one a byte short.
        val text = SceByteBuf(5)
        SceChecked.addText(text, 5, "K-")
        SceChecked.addText(text, 5, "\u20ac")
        SceChecked.addText(text, 5, "")
        assertEquals("K-\u20ac", text.toText())
        val past: List<(SceByteBuf) -> Unit> = listOf(
            { b -> SceChecked.addText(b, 7, "\u20ac") },
            { b -> SceChecked.addCodePoint(b, 7, 0x20ACu) },
            { b -> SceChecked.addAll(b, 7, byteArrayOf(1, 2, 3)) },
            { b -> b.add(SceChecked.roomFor(b.size, 5, 1.toByte())) },
        )
        for (append in past) {
            val failure = assertFailsWith<AlgorithmFailure> { append(text) }
            assertEquals(AlgorithmError.CapacityExceeded, failure.error)
            assertEquals(5, text.size)
        }
        SceChecked.addAll(text, 7, byteArrayOf(1, 2))
        assertEquals(7, text.size)
    }

    @Test
    fun byteBufCopyIsIndependent() {
        val b = SceByteBuf(2)
        b.add(0x01)
        val snapshot = b.toByteArray()
        b.add(0x02)
        assertEquals(1, snapshot.size)
        assertEquals(2, b.size)
    }

    @Test
    fun listBufKeepsSixtyFourBitValuesWhole() {
        // The values that a 32-bit slot would corrupt: a negative, one past
        // 2^32, and both ends of the range.
        val b = SceListBuf(2)
        b.add(-5L)
        b.add(5_000_000_001L)
        b.add(Long.MIN_VALUE)
        b.add(Long.MAX_VALUE)
        assertTrue(
            longArrayOf(-5L, 5_000_000_001L, Long.MIN_VALUE, Long.MAX_VALUE)
                .contentEquals(b.toLongArray())
        )
    }

    @OptIn(ExperimentalUnsignedTypes::class)
    @Test
    fun listBufRoundTripsUnsignedBits() {
        // ULong.MAX_VALUE is -1 as a Long; the unsigned view must give the
        // unsigned value back, not the signed reading of its bits.
        val b = SceListBuf(1)
        b.add(ULong.MAX_VALUE)
        b.add(0x8000_0000u.toULong())
        assertEquals(ULong.MAX_VALUE, b.toULongArray()[0])
        assertEquals(0x8000_0000uL, b.toULongArray()[1])

        val narrow = SceListBuf(1)
        narrow.add(UByte.MAX_VALUE)
        assertEquals(UByte.MAX_VALUE, narrow.toUByteArray()[0])
    }

    @Test
    fun listBufRoundTripsFloatsAndBools() {
        // A float goes through the raw bits of a Double, which is exact for
        // every Float; -0.0 and NaN are the values a numeric cast would lose.
        val d = SceListBuf(0)
        d.add(-0.0)
        d.add(Double.NaN)
        d.add(0.1)
        val out = d.toDoubleArray()
        assertEquals((-0.0).toRawBits(), out[0].toRawBits())
        assertTrue(out[1].isNaN())
        assertEquals(0.1, out[2])

        val f = SceListBuf(0)
        f.add(1.1f)
        assertEquals(1.1f, f.toFloatArray()[0])

        val flags = SceListBuf(0)
        flags.add(true)
        flags.add(false)
        assertTrue(booleanArrayOf(true, false).contentEquals(flags.toBooleanArray()))
    }
}
