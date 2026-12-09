// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package com.sce.forge.runtime

/**
 * The order of two texts (docs/adr/0151, D2): by their code points, the first
 * that differs deciding, and a text that is a prefix of another before it. It
 * is the order of the texts' UTF-8 bytes, which is what every other backend
 * compares.
 *
 * A Kotlin `String` is UTF-16, and `compareTo` compares its code units: a
 * code point past U+FFFF is a surrogate pair, whose first unit lies between
 * U+D800 and U+DBFF, so it is ordered before every code point from U+E000 to
 * U+FFFF although it is above each. A generated comparison of two texts calls
 * [order] instead of `<`, `<=`, `>` or `>=` on the strings.
 */
object SceText {
    /**
     * Below zero where [left] is before [right], zero where the two are the same
     * text, above zero where [left] is after [right]: the code points of each are
     * read in turn, a surrogate pair as the one code point it encodes.
     */
    fun order(left: String, right: String): Int {
        var at = 0
        while (at < left.length && at < right.length) {
            val a = codePointAt(left, at)
            val b = codePointAt(right, at)
            if (a != b) return if (a < b) -1 else 1
            // The two are the same code point, so each spans the same units.
            at += if (a > 0xFFFF) 2 else 1
        }
        return when {
            at < left.length -> 1
            at < right.length -> -1
            else -> 0
        }
    }

    /**
     * The code point that starts at [at]: a high surrogate followed by a low one
     * is the pair's, any other unit its own value. A text holds no lone surrogate
     * (it has no UTF-8, [Utf8.size]), so the second answer is a code point too.
     */
    private fun codePointAt(text: String, at: Int): Int {
        val unit = text[at]
        if (unit.isHighSurrogate() && at + 1 < text.length) {
            val low = text[at + 1]
            if (low.isLowSurrogate()) {
                return 0x10000 + ((unit.code - 0xD800) shl 10) + (low.code - 0xDC00)
            }
        }
        return unit.code
    }
}
