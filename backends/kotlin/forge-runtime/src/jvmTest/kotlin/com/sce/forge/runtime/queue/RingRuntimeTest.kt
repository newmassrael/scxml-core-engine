// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// The table of ADR 0157 D1 as the two rings of D3 run it (Rings.kt): each row of
// the table on the sequential ring and on the locked ring, and the locked ring on
// many threads, where every element pushed has exactly one owner.

package com.sce.forge.runtime.queue

import kotlin.concurrent.thread
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotNull
import kotlin.test.assertNull

/** What both rings offer, so each row is checked on both. */
internal interface RingUnderTest {
    fun tryPush(value: Long): RingPush<Long>

    fun tryPop(): RingPop<Long>

    fun close()

    fun lost(): ULong

    fun drain(into: (Long) -> Unit)
}

internal fun sequentialUnderTest(ring: SequentialRing<Long>): RingUnderTest =
    object : RingUnderTest {
        override fun tryPush(value: Long) = ring.tryPush(value)

        override fun tryPop() = ring.tryPop()

        override fun close() = ring.close()

        override fun lost() = ring.lost()

        override fun drain(into: (Long) -> Unit) = ring.drain(into)
    }

internal fun lockedUnderTest(ring: LockedRing<Long>): RingUnderTest =
    object : RingUnderTest {
        override fun tryPush(value: Long) = ring.tryPush(value)

        override fun tryPop() = ring.tryPop()

        override fun close() = ring.close()

        override fun lost() = ring.lost()

        override fun drain(into: (Long) -> Unit) = ring.drain(into)
    }

internal fun eachRing(capacity: Int, onFull: OnFull, body: (RingUnderTest) -> Unit) {
    body(sequentialUnderTest(SequentialRing(capacity, onFull)))
    body(lockedUnderTest(LockedRing(capacity, onFull)))
}

internal fun RingUnderTest.pushAll(vararg values: Long) {
    for (value in values) {
        assertEquals(RingPush.Pushed, tryPush(value), "push $value into a queue with room")
    }
}

internal fun RingUnderTest.popAll(): List<Long> {
    val popped = ArrayList<Long>()
    while (true) {
        when (val answer = tryPop()) {
            is RingPop.Popped -> popped.add(answer.value)
            else -> return popped
        }
    }
}

class RingRuntimeTest {
    @Test
    fun aRefusingRingRefusesWhenFullAndLosesNothing() {
        eachRing(2, OnFull.Refuse) { q ->
            q.pushAll(1, 2)
            assertEquals(RingPush.Full, q.tryPush(3))
            assertEquals(0uL, q.lost())
            assertEquals(listOf(1L, 2L), q.popAll())
        }
    }

    @Test
    fun aDroppingRingDropsTheNewValueAndCountsIt() {
        eachRing(2, OnFull.DropNewest) { q ->
            q.pushAll(1, 2)
            assertEquals(RingPush.Dropped, q.tryPush(3))
            assertEquals(1uL, q.lost())
            assertEquals(listOf(1L, 2L), q.popAll())
        }
    }

    @Test
    fun anEvictingRingHandsTheOldestBackAndCountsIt() {
        eachRing(2, OnFull.EvictOldest) { q ->
            q.pushAll(1, 2)
            for (value in 3L..11L) {
                assertEquals(RingPush.Evicted(value - 2), q.tryPush(value), "push $value")
            }
            assertEquals(9uL, q.lost())
            assertEquals(listOf(10L, 11L), q.popAll())
        }
    }

    @Test
    fun anEvictingRingOverLentSlotsWrapsAtItsCapacity() {
        val q = lockedUnderTest(assertNotNull(LockedRing.over<Long>(arrayOfNulls(4), 2, OnFull.EvictOldest)))
        q.pushAll(1, 2)
        for (value in 3L..9L) {
            assertEquals(RingPush.Evicted(value - 2), q.tryPush(value), "push $value")
        }
        assertEquals(listOf(8L, 9L), q.popAll())
    }

    @Test
    fun aClosedRingDeliversWhatItHeldAndThenAnswersClosed() {
        eachRing(3, OnFull.Refuse) { q ->
            q.pushAll(1, 2)
            q.close()
            q.close()
            assertEquals(RingPush.Closed, q.tryPush(3))
            assertEquals(RingPop.Popped(1L), q.tryPop())
            assertEquals(RingPop.Popped(2L), q.tryPop())
            assertEquals(RingPop.Closed, q.tryPop())
            assertEquals(RingPop.Closed, q.tryPop())
        }
    }

    @Test
    fun anOpenRingThatHoldsNothingAnswersEmpty() {
        eachRing(1, OnFull.Refuse) { q -> assertEquals(RingPop.Empty, q.tryPop()) }
    }

    @Test
    fun aDrainHandsBackWhatTheRingHeldOldestFirst() {
        eachRing(3, OnFull.EvictOldest) { q ->
            q.pushAll(1, 2, 3)
            assertEquals(RingPush.Evicted(1L), q.tryPush(4))
            val drained = ArrayList<Long>()
            q.drain { drained.add(it) }
            assertEquals(listOf(2L, 3L, 4L), drained)
            assertEquals(RingPop.Empty, q.tryPop())
        }
    }

    @Test
    fun aCapacityOutsideTheLentSlotsOrBelowOneIsRefused() {
        for (capacity in listOf(0, 3)) {
            assertNull(SequentialRing.over<Long>(arrayOfNulls(2), capacity, OnFull.Refuse), "capacity $capacity")
            assertNull(LockedRing.over<Long>(arrayOfNulls(2), capacity, OnFull.Refuse), "capacity $capacity")
        }
        assertFailsWith<IllegalArgumentException> { LockedRing<Long>(0, OnFull.Refuse) }
        assertFailsWith<IllegalArgumentException> { SequentialRing<Long>(0, OnFull.Refuse) }
    }

    /**
     * Producers evict into a locked ring while a consumer pops until the close:
     * every value pushed is popped, evicted back to its producer or drained,
     * exactly once, and lost() counts every eviction.
     */
    @Test
    fun theLockedRingGivesEveryValueOneOwnerOnManyThreads() {
        val producers = 3
        val perProducer = 2000L
        val q = LockedRing<Long>(2, OnFull.EvictOldest)
        val evicted = Array(producers) { ArrayList<Long>() }
        val pushing = (0 until producers).map { who ->
            thread {
                for (k in 0 until perProducer) {
                    when (val answer = q.tryPush(who * perProducer + k)) {
                        is RingPush.Evicted -> evicted[who].add(answer.oldest)
                        RingPush.Pushed -> {}
                        else -> error("an open evicting queue answered $answer")
                    }
                }
            }
        }
        val popped = ArrayList<Long>()
        val consumer = thread {
            while (true) {
                when (val answer = q.tryPop()) {
                    is RingPop.Popped -> popped.add(answer.value)
                    RingPop.Empty -> Thread.onSpinWait()
                    RingPop.Closed -> break
                }
            }
        }
        pushing.forEach { it.join() }
        val lost = q.lost()
        q.close()
        consumer.join()
        val owners = ArrayList<Long>(popped)
        q.drain { owners.add(it) }
        evicted.forEach { owners.addAll(it) }
        assertEquals(evicted.sumOf { it.size }.toULong(), lost, "lost counts every eviction")
        assertEquals((0 until producers * perProducer).toList(), owners.sorted(), "every value has one owner")
    }
}
