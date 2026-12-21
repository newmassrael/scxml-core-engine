// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package com.sce.runtime

/**
 * The incarnation of a root session (docs/adr/0150, D6): 16 bytes drawn with
 * the root's id when it is created, from the same platform randomness, so a
 * session made again under the id an earlier one had is told apart from it.
 * A restore keeps it; every session of a tree holds its root's; a host keys
 * what it keeps of an invocation under it beside the session id, the invoke id
 * and the start.
 *
 * A saved state writes it once, at its root, as [text]: the 16 bytes in 32
 * lowercase hexadecimal digits, the one spelling [ofText] reads back.
 *
 * Cross-language sibling: `sce_rust_runtime::helpers::session_id::Incarnation`.
 */
class Incarnation private constructor(private val bytes: ByteArray) {
    /** The 16 bytes, a copy the caller may keep. */
    fun toByteArray(): ByteArray = bytes.copyOf()

    /** The bytes in 32 lowercase hexadecimal digits, as a saved state writes them. */
    val text: String
        get() = bytes.joinToString("") { (it.toInt() and 0xFF).toString(16).padStart(2, '0') }

    override fun equals(other: Any?): Boolean = other is Incarnation && other.bytes.contentEquals(bytes)

    override fun hashCode(): Int = bytes.contentHashCode()

    override fun toString(): String = text

    companion object {
        /** How many bytes an incarnation is. */
        const val SIZE: Int = 16

        /**
         * The incarnation of [bytes], 16 of them, which a host that draws its own
         * gives where it creates a root, and a test gives fixed as it gives an id.
         *
         * @throws IllegalArgumentException when [bytes] is not 16 bytes.
         */
        fun of(bytes: ByteArray): Incarnation {
            require(bytes.size == SIZE) { "an incarnation is $SIZE bytes, and ${bytes.size} were given" }
            return Incarnation(bytes.copyOf())
        }

        /** The incarnation [text] spells in 32 lowercase hexadecimal digits, or `null` for any other text. */
        fun ofText(text: String): Incarnation? {
            if (text.length != SIZE * 2 || text.any { it !in '0'..'9' && it !in 'a'..'f' }) return null
            return Incarnation(ByteArray(SIZE) { text.substring(it * 2, it * 2 + 2).toInt(16).toByte() })
        }

        /** An incarnation drawn from the platform's secure randomness, for a root a host creates. */
        fun drawn(): Incarnation = Incarnation(secureRandomBytes(SIZE))
    }
}

/** [count] bytes from the platform's cryptographically secure source of randomness. */
internal expect fun secureRandomBytes(count: Int): ByteArray
