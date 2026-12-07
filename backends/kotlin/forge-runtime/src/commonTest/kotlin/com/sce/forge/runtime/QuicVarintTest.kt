// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package com.sce.forge.runtime

import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertNull

/**
 * A `quic_varint_u<N>` field is a QUIC variable-length integer (RFC 9000 §16,
 * docs/adr/0198): a read takes every length and holds the value to its width,
 * refusing a value past it as [CodecError.VleWidthOverflow] and an integer the
 * buffer ends inside as [CodecError.NeedMoreBytes]; a write takes the shortest
 * length and refuses a value past 2^62 - 1. The vectors are RFC 9000
 * Appendix A.1's.
 */
class QuicVarintTest {

    private fun wire(vararg bytes: Int): ByteArray = ByteArray(bytes.size) { bytes[it].toByte() }

    private val rfcVectors = listOf(
        wire(0xC2, 0x19, 0x7C, 0x5E, 0xFF, 0x14, 0xE8, 0x8C) to 151288809941952652uL,
        wire(0x9D, 0x7F, 0x3E, 0x7D) to 494878333uL,
        wire(0x7B, 0xBD) to 15293uL,
        wire(0x25) to 37uL,
    )

    private fun written(write: (SceSink) -> CodecError?): Pair<CodecError?, ByteArray> {
        val out = mutableListOf<Byte>()
        val error = write(MutableListSink(out))
        return error to out.toByteArray()
    }

    @Test
    fun aU64ReadsEachRfcVector() {
        for ((bytes, value) in rfcVectors) {
            val cursor = SceCursor(bytes)
            assertEquals(Decoded.Ok(value), cursor.readQuicVarintU64(), bytes.joinToString())
            assertEquals(0, cursor.remaining(), "${bytes.joinToString()} left bytes unread")
        }
    }

    @Test
    fun aNarrowReadTakesAValueItHoldsAtEveryLength() {
        assertEquals(Decoded.Ok(494878333u), SceCursor(wire(0x9D, 0x7F, 0x3E, 0x7D)).readQuicVarintU32())
        assertEquals(Decoded.Ok(15293.toUShort()), SceCursor(wire(0x7B, 0xBD)).readQuicVarintU16())
        // RFC 9000 A.1: 40 25 is 37 in two bytes, not the shortest, and read.
        val padded = SceCursor(wire(0x40, 0x25))
        assertEquals(Decoded.Ok(37.toUByte()), padded.readQuicVarintU8())
        assertEquals(0, padded.remaining(), "the padded read takes both bytes")
        assertEquals(
            Decoded.Ok(UByte.MAX_VALUE),
            SceCursor(wire(0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFF)).readQuicVarintU8(),
        )
    }

    @Test
    fun aNarrowReadRefusesTheFirstValuePastItsWidth() {
        val overflow = Decoded.Refused(CodecError.VleWidthOverflow)
        assertEquals(overflow, SceCursor(wire(0x41, 0x00)).readQuicVarintU8(), "256 is past a u8")
        assertEquals(overflow, SceCursor(wire(0x80, 0x01, 0x00, 0x00)).readQuicVarintU16(), "65536 is past a u16")
        assertEquals(
            overflow,
            SceCursor(wire(0xC0, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00)).readQuicVarintU32(),
            "2^32 is past a u32",
        )
    }

    @Test
    fun everyPrefixOfAnIntegerNeedsMoreBytes() {
        val needMore = Decoded.Refused(CodecError.NeedMoreBytes)
        for ((bytes, _) in rfcVectors) {
            for (cut in 0 until bytes.size) {
                val cursor = SceCursor(bytes.copyOfRange(0, cut))
                assertEquals(needMore, cursor.readQuicVarintU64(), "${bytes.joinToString()} cut at $cut")
                assertEquals(cut, cursor.remaining(), "a read that needs more takes nothing")
            }
        }
    }

    @Test
    fun aWriteTakesTheShortestLength() {
        for ((bytes, value) in rfcVectors) {
            val (error, out) = written { it.writeQuicVarintU64(value) }
            assertNull(error, "$value")
            assertContentEquals(bytes, out, "$value")
        }
        val edges = listOf(63uL to 1, 64uL to 2, 16383uL to 2, 16384uL to 4, 1073741823uL to 4, 1073741824uL to 8)
        for ((value, len) in edges) {
            val (error, out) = written { it.writeQuicVarintU64(value) }
            assertNull(error, "$value")
            assertEquals(len, out.size, "$value")
        }
        assertContentEquals(wire(0x25), written { it.writeQuicVarintU8(37.toUByte()) }.second)
        assertContentEquals(wire(0x7B, 0xBD), written { it.writeQuicVarintU16(15293.toUShort()) }.second)
        assertContentEquals(wire(0x9D, 0x7F, 0x3E, 0x7D), written { it.writeQuicVarintU32(494878333u) }.second)
    }

    @Test
    fun aU64WriteRefusesAValuePast62Bits() {
        val (error, out) = written { it.writeQuicVarintU64(QUIC_VARINT_MAX) }
        assertNull(error)
        assertContentEquals(wire(0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF), out)
        val (past, pastOut) = written { it.writeQuicVarintU64(QUIC_VARINT_MAX + 1uL) }
        assertEquals(CodecError.VleWidthOverflow, past, "2^62 is refused")
        assertEquals(0, pastOut.size, "a refused value writes nothing")
        assertEquals(CodecError.VleWidthOverflow, written { it.writeQuicVarintU64(ULong.MAX_VALUE) }.first)
    }

    @Test
    fun aWriteWithNoRoomWritesNothing() {
        val sink = ByteArraySink(ByteArray(3))
        assertEquals(CodecError.BufferOverflow, sink.writeQuicVarintU32(494878333u))
        assertEquals(0, sink.position(), "the integer is written whole or not at all")
    }
}
