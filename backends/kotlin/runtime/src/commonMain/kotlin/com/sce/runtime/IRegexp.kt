// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package com.sce.runtime

/**
 * A regular expression supplied at run time, checked where it enters (docs/adr/0149, D3).
 *
 * A value of `regexp[N]` is a text of at most N UTF-8 bytes that is an I-Regexp (RFC 9485)
 * whose Thompson automaton has at most the build's `regexp_nfa_states` states. The automaton
 * is counted from the text alone, without being built: one state per character, dot or class,
 * one split per alternative, `?`, `*` and `+`, every counted repetition expanded, and one
 * accepting state. A class is one state whatever its ranges, so the check reads no Unicode
 * data, and a value made under one Unicode version is one under every later one.
 *
 * The reading and the count are sce-rust-regexp's `check` (`backends/rust/regexp`), the one
 * every runtime's reader is held to by tests/json_text/payload_refusal.json. Matching a text
 * against a value is the Rust lane's (docs/adr/0149, D6); this lane holds, receives, sends and
 * saves one.
 */
object IRegexp {
    /** What the check found: the automaton's [states], or the [stop] byte where the grammar stops. */
    class Verdict internal constructor(val states: Long?, val stop: Int?)

    /** Where a count stops: past every bound a build names. */
    private const val CEILING: Long = 1L shl 62

    /** The General Category groups RFC 9485's IsCategory names, each to the second letters of its values. */
    private val CATEGORIES =
        mapOf('L' to "lmotu", 'M' to "cen", 'N' to "dlo", 'P' to "cdefios", 'Z' to "lps", 'S' to "ckmo", 'C' to "cfno")

    /** The characters a SingleCharEsc names after its backslash. */
    private const val SINGLE = "()*+-.?[\\]^{|}nrt"

    private fun add(a: Long, b: Long): Long = if (a + b < CEILING) a + b else CEILING

    private fun times(a: Long, b: Long): Long =
        when {
            a == 0L || b == 0L -> 0L
            a > CEILING / b -> CEILING
            else -> add(a * b, 0L)
        }

    /**
     * Why a value of [verdict] is no value of a type whose automaton has at most [states] states,
     * as a refusal says it after the value's path, and whether it is past that bound; null for a
     * value that is one.
     */
    internal fun why(verdict: Verdict, states: Int): Pair<String, Boolean>? {
        val stop = verdict.stop
        if (stop != null) {
            return "is no I-Regexp (RFC 9485): its grammar stops at byte $stop" to false
        }
        val count = verdict.states ?: 0L
        if (count > states) {
            return "is a regular expression of $count states, past the $states its type holds" to true
        }
        return null
    }

    /**
     * `regexp(t)` (docs/adr/0149, D3): [text] made a value of `regexp[N]` held to [states], the
     * build's `regexp_nfa_states`, or why it is none, by the check a decode of a field of the type
     * runs, so a value is made exactly where a delivery of the same text is read: a text that is no
     * I-Regexp fails `invalid-regexp`, and one past [states] fails `regexp-too-large`.
     */
    fun made(
        text: String,
        states: Int,
    ): com.sce.forge.runtime.AlgorithmResult<String> {
        val refused = why(check(text), states)
        return when {
            refused == null -> com.sce.forge.runtime.AlgorithmResult.Ok(text)
            refused.second ->
                com.sce.forge.runtime.AlgorithmResult.Failed(com.sce.forge.runtime.AlgorithmError.RegexpTooLarge)
            else -> com.sce.forge.runtime.AlgorithmResult.Failed(com.sce.forge.runtime.AlgorithmError.InvalidRegexp)
        }
    }

    /** The grammar stops at the code point [at]. */
    private class Stop(val at: Int) : RuntimeException()

    /** One group while it is open: the states of its alternatives read so far, and of its branch. */
    private class Group {
        var alternatives: Long? = null
        var branch = 0L

        fun alternative() {
            alternatives = close()
            branch = 0L
        }

        fun close(): Long = alternatives?.let { add(add(it, branch), 1L) } ?: branch
    }

    /** The code points of a text, and where the reading stands. */
    private class Reader(val points: IntArray) {
        var at = 0

        fun has(ahead: Int = 0): Boolean = at + ahead < points.size

        fun peek(ahead: Int = 0): Int = if (has(ahead)) points[at + ahead] else -1

        fun expect(want: Char) {
            if (peek() != want.code) {
                throw Stop(at)
            }
            at++
        }

        /** A SingleCharEsc, from the character after its backslash. */
        fun single(): Int {
            val c = peek()
            if (c < 0 || c > 0x7F || SINGLE.indexOf(c.toChar()) < 0) {
                throw Stop(at)
            }
            at++
            return when (c) {
                'n'.code -> 0x0A
                'r'.code -> 0x0D
                't'.code -> 0x09
                else -> c
            }
        }

        /** A catEsc or complEsc, from its `p` or `P`. */
        fun category() {
            at++
            expect('{')
            val major = peek()
            val minors = if (major in 0..0x7F) CATEGORIES[major.toChar()] else null
            if (minors == null) {
                throw Stop(at)
            }
            at++
            if (peek() != '}'.code) {
                val minor = peek()
                if (minor !in 0..0x7F || minors.indexOf(minor.toChar()) < 0) {
                    throw Stop(at)
                }
                at++
            }
            expect('}')
        }

        /** An escape outside a class, from its backslash. */
        fun escape() {
            at++
            if (peek() == 'p'.code || peek() == 'P'.code) {
                category()
            } else {
                single()
            }
        }

        /** A CCchar: any character but `[`, `]`, `-` and the backslash, or a SingleCharEsc. */
        fun classChar(): Int {
            val c = peek()
            if (c < 0 || c == '['.code || c == ']'.code || c == '-'.code) {
                throw Stop(at)
            }
            at++
            return if (c == '\\'.code) single() else c
        }

        /** A charClassExpr, from its `[` to its `]`. */
        fun classExpr() {
            at++
            if (peek() == '^'.code) {
                at++
            }
            var items = 0
            if (peek() == '-'.code) {
                at++
                items++
            }
            while (true) {
                val from = at
                val c = peek()
                if (c == ']'.code) {
                    if (items == 0) {
                        throw Stop(from)
                    }
                    at++
                    return
                }
                if (c == '-'.code) {
                    // A hyphen that ends no range stands last.
                    at++
                    if (peek() != ']'.code) {
                        throw Stop(at)
                    }
                } else if (c == '\\'.code && (peek(1) == 'p'.code || peek(1) == 'P'.code)) {
                    at++
                    category()
                    items++
                } else {
                    val first = classChar()
                    if (peek() == '-'.code && has(1) && peek(1) != ']'.code) {
                        at++
                        if (classChar() < first) {
                            throw Stop(from)
                        }
                    }
                    items++
                }
            }
        }

        /** A QuantExact: its value, held at the ceiling past it, and its digits past any leading zero. */
        fun count(): Pair<Long, String> {
            val from = at
            var value = 0L
            val digits = StringBuilder()
            while (peek() in '0'.code..'9'.code) {
                val digit = peek() - '0'.code
                value = add(times(value, 10L), digit.toLong())
                if (digits.isNotEmpty() || digit != 0) {
                    digits.append(digit)
                }
                at++
            }
            if (at == from) {
                throw Stop(at)
            }
            return value to digits.toString()
        }

        /** The quantifier after an atom of [atom] states, and the states of the piece. */
        fun piece(atom: Long): Long {
            val from = at
            val c = peek()
            if (c == '*'.code || c == '+'.code || c == '?'.code) {
                at++
                return if (atom == 0L) 0L else add(atom, 1L)
            }
            if (c != '{'.code) {
                return atom
            }
            at++
            val (low, lowDigits) = count()
            var high = low
            var highDigits = lowDigits
            var bounded = true
            if (peek() == ','.code) {
                at++
                if (peek() == '}'.code) {
                    bounded = false
                } else {
                    val most = count()
                    high = most.first
                    highDigits = most.second
                }
            }
            expect('}')
            val outOfOrder =
                highDigits.length < lowDigits.length || (highDigits.length == lowDigits.length && highDigits < lowDigits)
            if (bounded && outOfOrder) {
                throw Stop(from)
            }
            if (atom == 0L) {
                return 0L
            }
            // Expanded: the least count of copies, then one optional copy for each more up to
            // the most, or one split that repeats the last copy where there is no most.
            val copies = if (bounded) high else maxOf(low, 1L)
            if (copies == 0L) {
                return 0L
            }
            return add(times(copies, atom), if (bounded) high - low else 1L)
        }
    }

    /** [text] read by RFC 9485's grammar (section 3), and its automaton's states counted. */
    fun check(text: String): Verdict {
        val points = ArrayList<Int>(text.length)
        val starts = ArrayList<Int>(text.length + 1)
        var unit = 0
        var byte = 0
        while (unit < text.length) {
            val high = text[unit]
            val paired = high.isHighSurrogate() && unit + 1 < text.length && text[unit + 1].isLowSurrogate()
            val point = if (paired) 0x10000 + ((high.code - 0xD800) shl 10) + (text[unit + 1].code - 0xDC00) else high.code
            points.add(point)
            starts.add(byte)
            byte +=
                when {
                    point < 0x80 -> 1
                    point < 0x800 -> 2
                    point < 0x10000 -> 3
                    else -> 4
                }
            unit += if (paired) 2 else 1
        }
        starts.add(byte)
        val reader = Reader(points.toIntArray())
        return try {
            Verdict(read(reader), null)
        } catch (stop: Stop) {
            Verdict(null, starts[stop.at])
        }
    }

    /** The states of the automaton [reader] reads; a group is a frame of an explicit stack, not a call. */
    private fun read(reader: Reader): Long {
        val frames = ArrayList<Group>()
        var group = Group()
        while (reader.has()) {
            val c = reader.peek()
            var atom = 1L
            when (c) {
                '|'.code -> {
                    reader.at++
                    group.alternative()
                    continue
                }
                '('.code -> {
                    reader.at++
                    frames.add(group)
                    group = Group()
                    continue
                }
                ')'.code -> {
                    if (frames.isEmpty()) {
                        throw Stop(reader.at)
                    }
                    reader.at++
                    atom = group.close()
                    group = frames.removeAt(frames.size - 1)
                }
                '*'.code, '+'.code, '?'.code, '{'.code, ']'.code, '}'.code -> throw Stop(reader.at)
                '['.code -> reader.classExpr()
                '\\'.code -> reader.escape()
                else -> reader.at++
            }
            group.branch = add(group.branch, reader.piece(atom))
        }
        if (frames.isNotEmpty()) {
            throw Stop(reader.at)
        }
        return add(group.close(), 1L)
    }
}
