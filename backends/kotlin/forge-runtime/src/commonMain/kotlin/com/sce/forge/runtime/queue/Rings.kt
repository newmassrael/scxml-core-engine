// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

/**
 * The table ADR 0157 D1 gives a bounded FIFO that declares what it does when
 * full, run over one array of slots: the full policies, the close, the count of
 * what was lost and the drain. The two rows of ADR 0157 D3 run it, [SequentialRing]
 * in one thread and [LockedRing] under the queue's monitor; the table is written
 * once, here.
 *
 * An element the queue does not deliver goes back to the push that lost it: a
 * refused, dropped or closed-out push leaves its element with the caller, which
 * still holds the reference, and an evicting push hands the oldest element back
 * in [RingPush.Evicted]. The queue disposes of nothing.
 */
package com.sce.forge.runtime.queue

import kotlin.jvm.Synchronized

/** What a push into a full queue does (`<sce:on-full>`). */
public enum class OnFull {
    /** The push is refused and the caller keeps its element (`refuse`). */
    Refuse,

    /** The push's element is dropped and counted lost; the caller keeps it (`drop-newest`). */
    DropNewest,

    /**
     * The push's element is taken, and the oldest leaves the queue, is handed
     * back and is counted lost (`evict-oldest`).
     */
    EvictOldest,
}

/** What a push into a ring answers. A queue answers only the arms its policy and close produce. */
public sealed interface RingPush<out T : Any> {
    /** The queue took the element. */
    public data object Pushed : RingPush<Nothing>

    /** The queue was full and refused the push; the caller keeps its element. */
    public data object Full : RingPush<Nothing>

    /** The queue was full and dropped the push's element, counted lost; the caller keeps it. */
    public data object Dropped : RingPush<Nothing>

    /** The queue was full, took the push's element and evicted [oldest], counted lost. */
    public data class Evicted<out T : Any>(public val oldest: T) : RingPush<T>

    /** The queue was closed; the caller keeps its element. */
    public data object Closed : RingPush<Nothing>
}

/** What a pop of a ring answers. */
public sealed interface RingPop<out T : Any> {
    /** The oldest element left the queue. */
    public data class Popped<out T : Any>(public val value: T) : RingPop<T>

    /** The queue held nothing and was not closed. */
    public data object Empty : RingPop<Nothing>

    /** The queue held nothing and was closed: every later pop answers the same. */
    public data object Closed : RingPop<Nothing>
}

/**
 * D1's state over an array of slots: the elements are the [length] slots from
 * [start], wrapping at the end of the array.
 */
internal class RingTable<T : Any>(private val slots: Array<Any?>, val capacity: Int, private val onFull: OnFull) {
    private var start = 0
    var length = 0
        private set

    /** The elements lost, saturating at the largest count. */
    var lost: ULong = 0u
        private set
    var closed = false

    /** The slot [offset] places after the oldest element's, with no sum that can overflow. */
    private fun at(offset: Int): Int {
        val toEnd = slots.size - start
        return if (offset >= toEnd) offset - toEnd else start + offset
    }

    private fun countLoss() {
        if (lost != ULong.MAX_VALUE) {
            lost++
        }
    }

    @Suppress("UNCHECKED_CAST")
    private fun oldest(): T = slots[start] as T

    /** D1's push(v). */
    fun push(value: T): RingPush<T> {
        if (closed) {
            return RingPush.Closed
        }
        if (length < capacity) {
            slots[at(length)] = value
            length++
            return RingPush.Pushed
        }
        return when (onFull) {
            OnFull.Refuse -> RingPush.Full
            OnFull.DropNewest -> {
                countLoss()
                RingPush.Dropped
            }
            OnFull.EvictOldest -> {
                // The oldest leaves, the new element takes the slot after the
                // newest and the start moves on by one, so no other element is
                // moved. At a capacity of every slot that slot is the oldest
                // one's own, read first.
                val evicted = oldest()
                slots[at(length)] = value
                start = at(1)
                countLoss()
                RingPush.Evicted(evicted)
            }
        }
    }

    /** D1's pop(). The slot is cleared, so the queue keeps no reference to an element that left it. */
    fun pop(): RingPop<T> {
        if (length == 0) {
            return if (closed) RingPop.Closed else RingPop.Empty
        }
        val value = oldest()
        slots[start] = null
        start = at(1)
        length--
        return RingPop.Popped(value)
    }

    /** D1's drain(): every element still held, oldest first, and the queue empty after it. */
    fun drain(into: (T) -> Unit) {
        while (length > 0) {
            val value = oldest()
            slots[start] = null
            start = at(1)
            length--
            into(value)
        }
    }

    companion object {
        /** An empty table over [capacity] slots of its own; refuses a capacity below one. */
        fun <T : Any> own(capacity: Int, onFull: OnFull): RingTable<T> {
            require(capacity >= 1) { "a queue's capacity must be at least one element" }
            return RingTable(arrayOfNulls(capacity), capacity, onFull)
        }

        /** An empty table over the slots a caller lends, or `null` for a capacity outside 1..slots.size. */
        fun <T : Any> over(slots: Array<Any?>, capacity: Int, onFull: OnFull): RingTable<T>? {
            if (capacity < 1 || capacity > slots.size) {
                return null
            }
            slots.fill(null)
            return RingTable(slots, capacity, onFull)
        }
    }
}

/**
 * The `bounded` row of an `owner` queue (ADR 0157 D3): the table run in the one
 * thread that owns the queue (`<sce:sharing>owner</sce:sharing>`), with no lock
 * and no atomic access, wait-free on both sides. Keeping it in that thread is
 * the owner's.
 */
public class SequentialRing<T : Any> internal constructor(private val table: RingTable<T>) {
    /** An empty queue of [capacity] elements over slots of its own; refuses a capacity below one. */
    public constructor(capacity: Int, onFull: OnFull) : this(RingTable.own(capacity, onFull))

    /** The most elements the queue holds. */
    public val capacity: Int get() = table.capacity

    /** D1's push(v). */
    public fun tryPush(value: T): RingPush<T> = table.push(value)

    /** D1's pop(). */
    public fun tryPop(): RingPop<T> = table.pop()

    /** D1's close(): every later push answers Closed. A second close changes nothing. */
    public fun close() {
        table.closed = true
    }

    /** How many elements the queue dropped or evicted, saturating. */
    public fun lost(): ULong = table.lost

    /** D1's drain(): every element still held, oldest first, handed to [into]. */
    public fun drain(into: (T) -> Unit) {
        table.drain(into)
    }

    public companion object {
        /** An empty queue over the slots a caller lends, or `null` for a capacity outside 1..slots.size. */
        public fun <T : Any> over(slots: Array<Any?>, capacity: Int, onFull: OnFull): SequentialRing<T>? =
            RingTable.over<T>(slots, capacity, onFull)?.let { SequentialRing(it) }
    }
}

/**
 * The `bounded` row of a `shared` queue that drops, evicts or closes (ADR 0157
 * D3): the table under the queue's monitor, for any number of producers and
 * consumers. Every operation is one step of the table inside one critical
 * section, a read of [lost] included, and nothing but the table runs under the
 * lock. Progress is `blocking` on both sides.
 */
public class LockedRing<T : Any> internal constructor(private val table: RingTable<T>) {
    /** An empty queue of [capacity] elements over slots of its own; refuses a capacity below one. */
    public constructor(capacity: Int, onFull: OnFull) : this(RingTable.own(capacity, onFull))

    /** The most elements the queue holds. */
    public val capacity: Int get() = table.capacity

    /** D1's push(v). */
    @Synchronized
    public fun tryPush(value: T): RingPush<T> = table.push(value)

    /** D1's pop(). */
    @Synchronized
    public fun tryPop(): RingPop<T> = table.pop()

    /** D1's close(): every later push answers Closed. A second close changes nothing. */
    @Synchronized
    public fun close() {
        table.closed = true
    }

    /** How many elements the queue dropped or evicted, saturating, read under the lock. */
    @Synchronized
    public fun lost(): ULong = table.lost

    /**
     * D1's drain(): every element still held, oldest first, handed to [into]
     * outside the lock, so [into] may use the queue.
     */
    public fun drain(into: (T) -> Unit) {
        taken().forEach(into)
    }

    @Synchronized
    private fun taken(): List<T> {
        val held = ArrayList<T>(table.length)
        table.drain { held.add(it) }
        return held
    }

    public companion object {
        /** An empty queue over the slots a caller lends, or `null` for a capacity outside 1..slots.size. */
        public fun <T : Any> over(slots: Array<Any?>, capacity: Int, onFull: OnFull): LockedRing<T>? =
            RingTable.over<T>(slots, capacity, onFull)?.let { LockedRing(it) }
    }
}
