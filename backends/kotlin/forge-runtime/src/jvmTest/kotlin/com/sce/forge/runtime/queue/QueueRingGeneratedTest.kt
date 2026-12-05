// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// The rings of ADR 0157 D3 as the queue kind's generated files, compiled and
// used: the locked ring of a queue that many threads push into, which evicts its
// oldest element and can be closed (queue_conformance_locked.scxml), and the
// sequential ring of a queue one thread owns, which drops the newest
// (queue_conformance_sequential.scxml). The files come from the
// generateQueueFixtures task of build.gradle.kts.

package com.sce.forge.runtime.queue

import com.sce.generated.queue_conformance_event.QueueConformanceEvent
import com.sce.generated.queue_conformance_locked.ALGORITHM as LOCKED_ALGORITHM
import com.sce.generated.queue_conformance_locked.CAPACITY as LOCKED_CAPACITY
import com.sce.generated.queue_conformance_locked.CLOSABLE as LOCKED_CLOSABLE
import com.sce.generated.queue_conformance_locked.ON_FULL as LOCKED_ON_FULL
import com.sce.generated.queue_conformance_locked.ON_FULL_WORD as LOCKED_ON_FULL_WORD
import com.sce.generated.queue_conformance_locked.POP_PROGRESS as LOCKED_POP_PROGRESS
import com.sce.generated.queue_conformance_locked.PUSH_PROGRESS as LOCKED_PUSH_PROGRESS
import com.sce.generated.queue_conformance_locked.QueueConformanceLocked
import com.sce.generated.queue_conformance_locked.newQueueConformanceLocked
import com.sce.generated.queue_conformance_locked.newQueueConformanceLockedOver
import com.sce.generated.queue_conformance_sequential.CAPACITY as SEQUENTIAL_CAPACITY
import com.sce.generated.queue_conformance_sequential.CLOSABLE as SEQUENTIAL_CLOSABLE
import com.sce.generated.queue_conformance_sequential.ON_FULL as SEQUENTIAL_ON_FULL
import com.sce.generated.queue_conformance_sequential.POP_PROGRESS as SEQUENTIAL_POP_PROGRESS
import com.sce.generated.queue_conformance_sequential.PUSH_PROGRESS as SEQUENTIAL_PUSH_PROGRESS
import com.sce.generated.queue_conformance_sequential.QueueConformanceSequential
import com.sce.generated.queue_conformance_sequential.newQueueConformanceSequential
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

private fun ringEvent(sensor: Int, value: Int) = QueueConformanceEvent(sensor_id = sensor.toUByte(), value = value.toUShort())

class QueueRingGeneratedTest {
    @Test
    fun theLockedRingFileStatesWhatTheDocumentRequiredAndWhatItGives() {
        assertEquals(4, LOCKED_CAPACITY)
        assertEquals(OnFull.EvictOldest, LOCKED_ON_FULL)
        assertEquals("evict-oldest", LOCKED_ON_FULL_WORD)
        assertTrue(LOCKED_CLOSABLE)
        assertEquals("blocking", LOCKED_PUSH_PROGRESS)
        assertEquals("blocking", LOCKED_POP_PROGRESS)
        assertTrue(LOCKED_ALGORITHM.contains("locked"), LOCKED_ALGORITHM)
        val q: QueueConformanceLocked = newQueueConformanceLocked()
        assertEquals(LOCKED_CAPACITY, q.capacity)
    }

    @Test
    fun theLockedRingFileEvictsTheOldestAndDeliversWhatItHeldAfterTheClose() {
        val q = newQueueConformanceLocked()
        for (i in 0 until LOCKED_CAPACITY) {
            assertEquals(RingPush.Pushed, q.tryPush(ringEvent(1, i)), "push $i")
        }
        val evicted = q.tryPush(ringEvent(1, 50))
        assertTrue(evicted is RingPush.Evicted, "a full evicting queue answered $evicted")
        assertEquals(0.toUShort(), evicted.oldest.value, "the oldest is handed back")
        assertEquals(1uL, q.lost())
        q.close()
        assertEquals(RingPush.Closed, q.tryPush(ringEvent(9, 99)))
        for (want in listOf(1, 2, 3, 50)) {
            val popped = q.tryPop()
            assertTrue(popped is RingPop.Popped, "a closed queue still holding answered $popped")
            assertEquals(want.toUShort(), popped.value.value)
        }
        assertEquals(RingPop.Closed, q.tryPop())
    }

    @Test
    fun theLockedRingFileRunsOverSlotsItsCallerLends() {
        val lent = arrayOfNulls<Any?>(2)
        assertNull(newQueueConformanceLockedOver(lent, 3), "a capacity above the slots lent")
        val q = assertNotNull(newQueueConformanceLockedOver(lent, 2))
        assertEquals(2, q.capacity)
        for (i in 0 until 3) {
            q.tryPush(ringEvent(2, i))
        }
        val drained = ArrayList<Int>()
        q.drain { drained.add(it.value.toInt()) }
        assertEquals(listOf(1, 2), drained, "the two newest")
    }

    @Test
    fun theSequentialRingFileDropsTheNewestAndCountsIt() {
        assertEquals(3, SEQUENTIAL_CAPACITY)
        assertEquals(OnFull.DropNewest, SEQUENTIAL_ON_FULL)
        assertEquals(false, SEQUENTIAL_CLOSABLE)
        assertEquals("wait-free", SEQUENTIAL_PUSH_PROGRESS)
        assertEquals("wait-free", SEQUENTIAL_POP_PROGRESS)
        val q: QueueConformanceSequential = newQueueConformanceSequential()
        for (i in 0 until SEQUENTIAL_CAPACITY) {
            assertEquals(RingPush.Pushed, q.tryPush(ringEvent(3, i)), "push $i")
        }
        assertEquals(RingPush.Dropped, q.tryPush(ringEvent(3, 77)))
        assertEquals(1uL, q.lost())
        for (i in 0 until SEQUENTIAL_CAPACITY) {
            val popped = q.tryPop()
            assertTrue(popped is RingPop.Popped, "pop $i answered $popped")
            assertEquals(i.toUShort(), popped.value.value, "pop $i")
        }
        assertEquals(RingPop.Empty, q.tryPop())
    }
}
