// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// sce/forge/codec.h - the cursor's and the sink's QUIC variable-length
// integers on their own (RFC 9000 section 16, docs/adr/0198). The two highest
// bits of the first byte name a length of 1, 2, 4 or 8 bytes; a read takes
// every length and holds the value to its width (`VleWidthOverflow` past it,
// `NeedMoreBytes` for an integer the buffer ends inside), and a write takes the
// shortest length and refuses a value past 2^62 - 1. The vectors are RFC 9000
// Appendix A.1's. What a generated codec does with them is judged by the
// conformance harness (codec_quic_varint_positions).

#include "sce/forge/codec.h"

#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <optional>
#include <utility>
#include <vector>

namespace {

int failures = 0;

#define CHECK(cond, what)                                                                                              \
    do {                                                                                                               \
        if (!(cond)) {                                                                                                 \
            ++failures;                                                                                                \
            std::fprintf(stderr, "FAIL %s:%d %s\n", __FILE__, __LINE__, what);                                         \
        }                                                                                                              \
    } while (0)

using ::SCE::Forge::CodecError;
using ::SCE::Forge::CountingSink;
using ::SCE::Forge::Decoded;
using ::SCE::Forge::SceCursor;
using ::SCE::Forge::SpanSink;
using ::SCE::Forge::VectorSink;

/// Whether `read` is refused as `kind`.
bool refused_as(const Decoded<std::uint64_t> &read, CodecError kind) {
    return !read.has_value() && read.error() == kind;
}

struct Vector {
    std::vector<std::uint8_t> wire;
    std::uint64_t value;
};

/// RFC 9000 Appendix A.1, each the shortest encoding of its value.
const std::vector<Vector> &rfc_vectors() {
    static const std::vector<Vector> vectors = {
        {{0xC2, 0x19, 0x7C, 0x5E, 0xFF, 0x14, 0xE8, 0x8C}, 151288809941952652ULL},
        {{0x9D, 0x7F, 0x3E, 0x7D}, 494878333ULL},
        {{0x7B, 0xBD}, 15293ULL},
        {{0x25}, 37ULL},
    };
    return vectors;
}

void a_u64_reads_each_rfc_vector() {
    for (const Vector &v : rfc_vectors()) {
        SceCursor cursor(v.wire.data(), v.wire.size());
        const Decoded<std::uint64_t> read = cursor.read_quic_varint_u64();
        CHECK(read.has_value() && *read == v.value, "a u64 reads the vector's value");
        CHECK(cursor.remaining() == 0, "the read takes the whole integer");
    }
}

void a_narrow_read_takes_a_value_it_holds_at_every_length() {
    const std::vector<std::uint8_t> four = {0x9D, 0x7F, 0x3E, 0x7D};
    SceCursor u32(four.data(), four.size());
    const Decoded<std::uint64_t> read32 = u32.read_quic_varint_u32();
    CHECK(read32.has_value() && *read32 == 494878333ULL, "a u32 reads 494878333 in four bytes");
    const std::vector<std::uint8_t> two = {0x7B, 0xBD};
    SceCursor u16(two.data(), two.size());
    const Decoded<std::uint64_t> read16 = u16.read_quic_varint_u16();
    CHECK(read16.has_value() && *read16 == 15293ULL, "a u16 reads 15293 in two bytes");
    // RFC 9000 A.1: 40 25 is 37 in two bytes, not the shortest, and read.
    const std::vector<std::uint8_t> padded = {0x40, 0x25};
    SceCursor u8(padded.data(), padded.size());
    const Decoded<std::uint64_t> read8 = u8.read_quic_varint_u8();
    CHECK(read8.has_value() && *read8 == 37ULL, "a u8 reads 37 padded to two bytes");
    CHECK(u8.remaining() == 0, "the padded read takes both bytes");
    const std::vector<std::uint8_t> eight = {0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFF};
    SceCursor max8(eight.data(), eight.size());
    const Decoded<std::uint64_t> read_max = max8.read_quic_varint_u8();
    CHECK(read_max.has_value() && *read_max == 255ULL, "a u8 reads its largest value padded to eight bytes");
}

void a_narrow_read_refuses_the_first_value_past_its_width() {
    const std::vector<std::uint8_t> past8 = {0x41, 0x00};
    SceCursor u8(past8.data(), past8.size());
    CHECK(refused_as(u8.read_quic_varint_u8(), CodecError::VleWidthOverflow), "256 is past a u8");
    const std::vector<std::uint8_t> past16 = {0x80, 0x01, 0x00, 0x00};
    SceCursor u16(past16.data(), past16.size());
    CHECK(refused_as(u16.read_quic_varint_u16(), CodecError::VleWidthOverflow), "65536 is past a u16");
    const std::vector<std::uint8_t> past32 = {0xC0, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00};
    SceCursor u32(past32.data(), past32.size());
    CHECK(refused_as(u32.read_quic_varint_u32(), CodecError::VleWidthOverflow), "2^32 is past a u32");
}

void every_prefix_of_an_integer_needs_more_bytes() {
    for (const Vector &v : rfc_vectors()) {
        for (std::size_t cut = 0; cut < v.wire.size(); ++cut) {
            SceCursor cursor(v.wire.data(), cut);
            CHECK(refused_as(cursor.read_quic_varint_u64(), CodecError::NeedMoreBytes),
                  "an input that ends inside the integer needs more bytes");
            CHECK(cursor.remaining() == cut, "a read that needs more takes nothing");
        }
    }
}

void a_write_takes_the_shortest_length() {
    for (const Vector &v : rfc_vectors()) {
        std::vector<std::uint8_t> out;
        VectorSink sink(out);
        CHECK(!sink.write_quic_varint_u64(v.value).has_value(), "a u64 writes the vector's value");
        CHECK(out == v.wire, "the write is the vector's bytes");
    }
    const std::vector<std::pair<std::uint64_t, std::size_t>> edges = {
        {63ULL, 1}, {64ULL, 2}, {16383ULL, 2}, {16384ULL, 4}, {1073741823ULL, 4}, {1073741824ULL, 8},
    };
    for (const auto &edge : edges) {
        CountingSink counted;
        CHECK(!counted.write_quic_varint_u64(edge.first).has_value() && counted.position() == edge.second,
              "each length holds the values below the next");
    }
    std::vector<std::uint8_t> out8;
    VectorSink sink8(out8);
    CHECK(!sink8.write_quic_varint_u8(37).has_value() && out8 == std::vector<std::uint8_t>{0x25},
          "a u8 writes 37 in one byte");
    // The expected bytes are named: a braced list's commas would split the
    // macro's arguments.
    const std::vector<std::uint8_t> two{0x7B, 0xBD};
    std::vector<std::uint8_t> out16;
    VectorSink sink16(out16);
    CHECK(!sink16.write_quic_varint_u16(15293).has_value() && out16 == two, "a u16 writes 15293 in two bytes");
    const std::vector<std::uint8_t> four{0x9D, 0x7F, 0x3E, 0x7D};
    std::vector<std::uint8_t> out32;
    VectorSink sink32(out32);
    CHECK(!sink32.write_quic_varint_u32(494878333U).has_value() && out32 == four,
          "a u32 writes 494878333 in four bytes");
}

void a_u64_write_refuses_a_value_past_62_bits() {
    std::vector<std::uint8_t> out;
    VectorSink sink(out);
    CHECK(!sink.write_quic_varint_u64(0x3FFFFFFFFFFFFFFFULL).has_value() && out == std::vector<std::uint8_t>(8, 0xFF),
          "2^62 - 1 is eight bytes of ones");
    std::vector<std::uint8_t> refused;
    VectorSink past(refused);
    const std::optional<CodecError> error = past.write_quic_varint_u64(0x4000000000000000ULL);
    CHECK(error.has_value() && *error == CodecError::VleWidthOverflow, "2^62 is refused");
    CHECK(refused.empty(), "a refused value writes nothing");
    VectorSink top(refused);
    const std::optional<CodecError> top_error = top.write_quic_varint_u64(0xFFFFFFFFFFFFFFFFULL);
    CHECK(top_error.has_value() && *top_error == CodecError::VleWidthOverflow, "2^64 - 1 is refused");
}

void a_write_with_no_room_writes_nothing() {
    std::uint8_t buf[3] = {};
    SpanSink sink(buf, sizeof(buf));
    const std::optional<CodecError> error = sink.write_quic_varint_u32(494878333U);
    CHECK(error.has_value() && *error == CodecError::BufferOverflow, "four bytes do not fit in three");
    CHECK(sink.position() == 0, "the integer is written whole or not at all");
}

}  // namespace

int main() {
    a_u64_reads_each_rfc_vector();
    a_narrow_read_takes_a_value_it_holds_at_every_length();
    a_narrow_read_refuses_the_first_value_past_its_width();
    every_prefix_of_an_integer_needs_more_bytes();
    a_write_takes_the_shortest_length();
    a_u64_write_refuses_a_value_past_62_bits();
    a_write_with_no_room_writes_nothing();
    if (failures != 0) {
        std::fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    std::puts("quic_varint_runtime_test: all checks passed");
    return 0;
}
