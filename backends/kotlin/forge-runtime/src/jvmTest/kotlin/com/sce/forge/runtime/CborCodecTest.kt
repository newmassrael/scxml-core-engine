// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// SCE_FORGE.md §4.6.1 — a `sce:encoding="cbor"` codec, generated for Kotlin
// from tests/forge/resources/codec_cbor_map.scxml and held to the SAME bytes
// the Rust suite holds its codec to (backends/rust/forge-conformance/tests/
// forge_cbor_codec.rs): the shortest heads, the entries present in ascending
// key order, keys read in any order, an unknown key skipped whole, and every
// refusal — each leaving the cursor where it was.

package com.sce.forge.runtime

import com.sce.generated.codec_cbor_map.CodecCborMap
import com.sce.generated.codec_cbor_map.CodecCborMapIdBytes
import com.sce.generated.codec_cbor_map.CodecCborMapPayloadBytes
import com.sce.generated.codec_cbor_map.CodecCborMapSourceText
import com.sce.generated.envelope.Envelope
import com.sce.generated.envelope.EnvelopeDataBytes
import com.sce.generated.envelope.EnvelopeEventTypeText
import com.sce.generated.envelope.EnvelopeIdBytes
import com.sce.generated.envelope.EnvelopeInstanceText
import com.sce.generated.envelope.EnvelopeQuotedIssuerText
import com.sce.generated.envelope.EnvelopeQuotedSubjectText
import com.sce.generated.envelope.EnvelopeSourceText
import com.sce.generated.pattern_kind.PatternKind
import com.sce.generated.payload_codec.PayloadCodec
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlin.test.fail

class CborCodecTest {
    private val id = ByteArray(16) { it.toByte() }

    private fun value() = CodecCborMap(
        source = CodecCborMapSourceText.of("node-a")!!,
        id = CodecCborMapIdBytes.of(id)!!,
        pattern = 3.toUByte(),
        payload = CodecCborMapPayloadBytes.of(byteArrayOf(0xde.toByte(), 0xad.toByte()))!!,
        deadline = null,
        urgent = true,
    )

    private fun bytes(vararg b: Int) = ByteArray(b.size) { b[it].toByte() }

    /** `{0: h'000102…0f', 1: "node-a", 3: 3, 5: h'dead', 7: true}`. */
    private fun expected(): ByteArray =
        bytes(0xa5, 0x00, 0x50) + id + bytes(0x01, 0x66) + "node-a".encodeToByteArray() +
            bytes(0x03, 0x03, 0x05, 0x42, 0xde, 0xad, 0x07, 0xf5)

    private fun assertSame(want: CodecCborMap, decoded: Decoded<CodecCborMap>) {
        val got = decoded.valueOr { fail("the map is refused as ${it.error}") }
        assertEquals(want.source, got.source)
        assertContentEquals(want.id.bytes, got.id.bytes)
        assertEquals(want.pattern, got.pattern)
        assertContentEquals(want.payload.bytes, got.payload.bytes)
        assertEquals(want.deadline, got.deadline)
        assertEquals(want.urgent, got.urgent)
    }

    @Test
    fun aValueIsWrittenInItsOneDeterministicEncoding() {
        assertContentEquals(expected(), value().encodeToByteArray())
    }

    @Test
    fun anOptionalEntryIsWrittenOnlyWhenPresentAndInKeyOrder() {
        val v = value().copy(deadline = 1UL shl 32)
        val want = expected()
        want[0] = 0xa6.toByte()
        assertContentEquals(
            want + bytes(0x0c, 0x1b, 0, 0, 0, 1, 0, 0, 0, 0),
            v.encodeToByteArray(),
        )
    }

    @Test
    fun whatWasWrittenIsReadBack() {
        val cursor = SceCursor(expected())
        assertSame(value(), CodecCborMap.decode(cursor))
        assertEquals(0, cursor.remaining())
    }

    @Test
    fun keysAreReadInAnyOrderAndAnUnknownOneIsSkippedWhole() {
        // {7: true, 20: [1, {2: h'00'}], 5: h'dead', 3: 3, 1: "node-a", 0: id}
        val input = bytes(0xa6, 0x07, 0xf5, 0x14, 0x82, 0x01, 0xa1, 0x02, 0x41, 0x00) +
            bytes(0x05, 0x42, 0xde, 0xad, 0x03, 0x03, 0x01, 0x66) + "node-a".encodeToByteArray() +
            bytes(0x00, 0x50) + id
        assertSame(value(), CodecCborMap.decode(SceCursor(input)))
    }

    @Test
    fun aHeadLongerThanItNeedsIsStillRead() {
        val input = expected().toMutableList()
        val at = (0 until input.size - 1).first { input[it] == 0x03.toByte() && input[it + 1] == 0x03.toByte() }
        input[at + 1] = 0x18.toByte()
        input.add(at + 2, 0x03.toByte())
        assertSame(value(), CodecCborMap.decode(SceCursor(input.toByteArray())))
    }

    @Test
    fun everyRefusalNamesItsKindAndLeavesTheCursorWhereItWas() {
        fun refused(kind: CodecError, input: ByteArray) {
            val cursor = SceCursor(input)
            assertEquals(
                Decoded.Refused(kind),
                CodecCborMap.decode(cursor),
                input.joinToString(" ") { "%02x".format(it) },
            )
            assertEquals(input.size, cursor.remaining(), "the cursor moved")
        }
        val e = expected()
        val pair = (0 until e.size - 1).first { e[it] == 0x03.toByte() && e[it + 1] == 0x03.toByte() }

        // A required key absent.
        refused(CodecError.CborRequiredKeyMissing, bytes(0xa4) + e.copyOfRange(1, pair) + e.copyOfRange(pair + 2, e.size))
        // The id one byte short of its exact length.
        refused(CodecError.CborWrongLength, bytes(0xa5, 0x00, 0x4f) + id.copyOfRange(0, 15) + e.copyOfRange(19, e.size))
        // A key given twice: a map that is not valid CBOR (RFC 8949 section 5.6).
        refused(CodecError.CborDuplicateKey, bytes(0xa6) + e.copyOfRange(1, e.size) + bytes(0x07, 0xf4))
        // `pattern` holding 300, past a UByte.
        refused(
            CodecError.CborOutOfRange,
            e.copyOfRange(0, pair + 1) + bytes(0x19, 0x01, 0x2c) + e.copyOfRange(pair + 2, e.size),
        )
        // A text where the map expected a truth value, and `null` under the
        // optional deadline's key: items of a type the place does not take.
        refused(CodecError.CborWrongType, e.copyOfRange(0, e.size - 1) + bytes(0x61, 'x'.code))
        refused(CodecError.CborWrongType, bytes(0xa6) + e.copyOfRange(1, e.size) + bytes(0x0c, 0xf6))
        // A text where the map expected a key, which is an unsigned integer.
        refused(CodecError.CborWrongType, bytes(0xa1, 0x61, 'x'.code, 0x00))
        // An indefinite-length map.
        refused(CodecError.CborMalformed, bytes(0xbf, 0xff))
        // The value of an undeclared key in chunks, outside the profile.
        refused(CodecError.CborMalformed, bytes(0xa1, 0x02, 0x7f, 0x61, 'x'.code, 0xff))
        // The value of an undeclared key nested sixteen arrays deep.
        refused(CodecError.CborTooDeep, bytes(0xa1, 0x02) + ByteArray(16) { 0x81.toByte() } + bytes(0x00))
        // A text that is not UTF-8.
        refused(
            CodecError.InvalidUtf8,
            bytes(0xa5, 0x00, 0x50) + id + bytes(0x01, 0x62, 0xc3, 0x28) +
                bytes(0x03, 0x03, 0x05, 0x42, 0xde, 0xad, 0x07, 0xf5),
        )
        // The map cut short.
        refused(CodecError.NeedMoreBytes, e.copyOfRange(0, e.size - 1))
    }

    /**
     * The C++ codec's `GoldenBytesForFixedEnvelope`
     * (tests/mesh/MeshEnvelopeCodecTest.cpp), read and written by the codec
     * generated from `sce:std/mesh/envelope.scxml` — the vector the Rust
     * suite holds its envelope to as well.
     */
    @Test
    fun theMeshEnvelopeWritesTheBytesTheCppCodecWrites() {
        val sampleId = bytes(
            0x01, 0x82, 0xb1, 0x4d, 0xa3, 0x5c, 0x70, 0x12, 0xb4, 0xde, 0xf0, 0x42, 0x9a, 0x88, 0x77, 0x66,
        )
        val envelope = Envelope(
            id = EnvelopeIdBytes.of(sampleId)!!,
            source = EnvelopeSourceText.of("ecu")!!,
            event_type = EnvelopeEventTypeText.of("evt")!!,
            pattern = PatternKind.FIRE_FORGET,
            datacontenttype = PayloadCodec.JSON,
            data = EnvelopeDataBytes.of(bytes(0xAA, 0xBB))!!,
        )
        val golden = bytes(0xA6, 0x00, 0x50) + sampleId +
            bytes(0x01, 0x63, 'e'.code, 'c'.code, 'u'.code) +
            bytes(0x02, 0x63, 'e'.code, 'v'.code, 't'.code) +
            bytes(0x03, 0x01, 0x04, 0x01, 0x05, 0x42, 0xAA, 0xBB)

        assertContentEquals(golden, envelope.encodeToByteArray())
        val decoded = Envelope.decode(SceCursor(golden)).valueOr { fail("the envelope is refused as ${it.error}") }
        assertContentEquals(sampleId, decoded.id.bytes)
        assertEquals("ecu", decoded.source.text)
        assertEquals("evt", decoded.event_type.text)
        assertEquals(PatternKind.FIRE_FORGET, decoded.pattern)
        assertEquals(PayloadCodec.JSON, decoded.datacontenttype)
        assertContentEquals(bytes(0xAA, 0xBB), decoded.data.bytes)
        assertNull(decoded.deadline_unix_ms)

        // No pattern is 0: a number no variant declares is not a value of the closed set.
        val reserved = golden.copyOf()
        val at = (0 until reserved.size - 1).first { reserved[it] == 0x03.toByte() && reserved[it + 1] == 0x01.toByte() }
        reserved[at + 1] = 0x00
        assertEquals(Decoded.Refused(CodecError.UndeclaredEnumValue), Envelope.decode(SceCursor(reserved)))
    }

    /**
     * docs/adr/0113, D1: an instance of the sending machine is key 21, a text
     * of at most 64 bytes after every other entry, and absent from the envelope
     * of a machine that is one. Red if the key or its bound moves, or an absent
     * instance is written.
     */
    @Test
    fun anInstanceIsKey21OfTheMeshEnvelopeAndAbsentFromEveryOther() {
        val closed = Envelope(
            id = EnvelopeIdBytes.of(ByteArray(16))!!,
            source = EnvelopeSourceText.of("phone")!!,
            event_type = EnvelopeEventTypeText.of("evt")!!,
            pattern = PatternKind.FIRE_FORGET,
            datacontenttype = PayloadCodec.NONE,
            data = EnvelopeDataBytes.of(ByteArray(0))!!,
        )
        val plain = assertNotNull(closed.encodeToByteArray())
        assertEquals(0xA6.toByte(), plain[0])
        assertNull(Envelope.decode(SceCursor(plain)).valueOr { fail("the envelope is refused as ${it.error}") }.instance)

        val open = closed.copy(instance = EnvelopeInstanceText.of("Z-9_.b")!!)
        val golden = bytes(0xA7) + plain.copyOfRange(1, plain.size) +
            bytes(0x15, 0x66, 'Z'.code, '-'.code, '9'.code, '_'.code, '.'.code, 'b'.code)
        assertContentEquals(golden, open.encodeToByteArray())
        val decoded = Envelope.decode(SceCursor(golden)).valueOr { fail("the envelope is refused as ${it.error}") }
        assertEquals("Z-9_.b", decoded.instance?.text)

        assertNotNull(EnvelopeInstanceText.of("x".repeat(64)))
        assertNull(EnvelopeInstanceText.of("x".repeat(65)))
        val past = bytes(0xA7) + plain.copyOfRange(1, plain.size) + bytes(0x15, 0x78, 65) +
            ByteArray(65) { 'x'.code.toByte() }
        assertTrue(Envelope.decode(SceCursor(past)) is Decoded.Refused)
    }

    /**
     * docs/adr/0194, the amendment of 2026-12-27, A1: whom an envelope quotes is
     * keys 23 and 24, the subject and its issuer, after every other entry, and
     * absent from an envelope that quotes nobody. Red if a key or a bound moves,
     * or an absent half is written.
     */
    @Test
    fun aQuoteIsKeys23And24OfTheMeshEnvelopeAndAbsentFromEveryOther() {
        val own = Envelope(
            id = EnvelopeIdBytes.of(ByteArray(16))!!,
            source = EnvelopeSourceText.of("gate")!!,
            event_type = EnvelopeEventTypeText.of("evt")!!,
            pattern = PatternKind.FIRE_FORGET,
            datacontenttype = PayloadCodec.NONE,
            data = EnvelopeDataBytes.of(ByteArray(0))!!,
        )
        val plain = assertNotNull(own.encodeToByteArray())
        assertEquals(0xA6.toByte(), plain[0])
        val alone = Envelope.decode(SceCursor(plain)).valueOr { fail("the envelope is refused as ${it.error}") }
        assertNull(alone.quoted_subject)
        assertNull(alone.quoted_issuer)

        val quoting = own.copy(
            quoted_subject = EnvelopeQuotedSubjectText.of("7")!!,
            quoted_issuer = EnvelopeQuotedIssuerText.of("https://id.example")!!,
        )
        val golden = bytes(0xA8) + plain.copyOfRange(1, plain.size) + bytes(0x17, 0x61) + "7".encodeToByteArray() +
            bytes(0x18, 0x18, 0x72) + "https://id.example".encodeToByteArray()
        assertContentEquals(golden, quoting.encodeToByteArray())
        val decoded = Envelope.decode(SceCursor(golden)).valueOr { fail("the envelope is refused as ${it.error}") }
        assertEquals("7", decoded.quoted_subject?.text)
        assertEquals("https://id.example", decoded.quoted_issuer?.text)

        assertNotNull(EnvelopeQuotedSubjectText.of("x".repeat(256)))
        assertNull(EnvelopeQuotedSubjectText.of("x".repeat(257)))
        assertNotNull(EnvelopeQuotedIssuerText.of("x".repeat(1024)))
        assertNull(EnvelopeQuotedIssuerText.of("x".repeat(1025)))
    }

    /**
     * A value past its bound is no value of the entry's class (docs/adr/0081
     * §2): the class's factory answers `null`, so no map holds one to write.
     */
    @Test
    fun aValueThatBreaksItsBoundIsNotMade() {
        assertNull(CodecCborMapIdBytes.of(id.copyOfRange(0, 15)))
        assertNull(CodecCborMapSourceText.of("x".repeat(65)))
        assertNull(CodecCborMapPayloadBytes.of(ByteArray(257)))
    }

    @Test
    fun anArrayHeadIsWrittenShortestAndReadAsItsCountAndNoOtherItemIs() {
        fun written(items: ULong): ByteArray {
            val out = mutableListOf<Byte>()
            assertNull(Cbor.writeArrayHead(MutableListSink(out), items))
            return out.toByteArray()
        }
        assertContentEquals(bytes(0x82), written(2UL))
        assertContentEquals(bytes(0x98, 0x18), written(24UL))
        assertEquals(Decoded.Ok(3UL), Cbor.readArrayLen(SceCursor(bytes(0x83))))
        assertEquals(Decoded.Ok(24UL), Cbor.readArrayLen(SceCursor(bytes(0x98, 0x18))))
        // An indefinite-length array, and a map where an array stands.
        assertEquals(Decoded.Refused(CodecError.CborMalformed), Cbor.readArrayLen(SceCursor(bytes(0x9F))))
        assertEquals(Decoded.Refused(CodecError.CborWrongType), Cbor.readArrayLen(SceCursor(bytes(0xA1))))
    }
}
