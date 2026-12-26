// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A record whose byte string and whose record may each be absent (docs/adr/0055),
// the C++ unit of sce-build/tests/fixtures/cbor_codec/cbor_sealed_entry.scxml beside
// the CBOR codec codec_cbor_sealed.scxml that writes it (docs/adr/0101, section 2.1).
// The unit holds the byte string in the std::optional over the vector a present one
// is held in, the type a call of a seam carries one in (docs/adr/0212, the order of
// work, step 6), and the record in the std::optional of the record's own unit, so an
// absent byte string and an empty one are two values. The codec leaves an absent
// field out of the map and its count and writes an empty byte string as one of no
// byte, so they are two on the wire too, and reads each back; a present byte string
// past its bound is refused on the write and on the read. The bytes are the ones the
// Rust lane holds its unit to (backends/rust/forge-conformance/tests/forge_cbor_sealed.rs).

#include "codec_cbor_sealed.h"

#include <cstdint>
#include <cstdio>
#include <initializer_list>
#include <optional>
#include <type_traits>
#include <vector>

namespace {

int failures = 0;

#define CHECK(cond, ...)                                                                                               \
    do {                                                                                                               \
        if (!(cond)) {                                                                                                 \
            std::fprintf(stderr, "FAIL %s:%d: ", __FILE__, __LINE__);                                                  \
            std::fprintf(stderr, __VA_ARGS__);                                                                         \
            std::fprintf(stderr, "\n");                                                                                \
            ++failures;                                                                                                \
        }                                                                                                              \
    } while (0)

using Bytes = std::vector<std::uint8_t>;
using Value = ::SCE::Generated::CodecCborSealed::CodecCborSealed;
// The entry holds a byte string, so its unit is named in the storage a codec
// holds one in (docs/adr/0086, section 16.12); the spot holds none.
using Entry = ::SCE::Generated::CborSealedEntry::CborSealedEntryPayload<::SCE::Forge::Heap>;
using Spot = ::SCE::Generated::CborSealedSpot::CborSealedSpotPayload;
using Seal = ::SCE::Forge::OwnedBytes<4, ::SCE::Forge::Heap>;

static_assert(std::is_same_v<decltype(Entry::seal), std::optional<Seal>>,
              "a byte string that may be absent is held to its bound where it is present");
static_assert(std::is_same_v<decltype(Entry::origin), std::optional<Spot>>,
              "a record that may be absent is held in the optional of its own unit's struct");

/// The record's `id`, written first: its key is the shortest.
const Bytes kId{0x62, 'i', 'd', 0x07};
/// The key of `seal`, four bytes of text.
const Bytes kSealKey{0x64, 's', 'e', 'a', 'l'};
/// The key of `origin`, six bytes of text, so it follows `seal`.
const Bytes kOriginKey{0x66, 'o', 'r', 'i', 'g', 'i', 'n'};
/// {"x": 1, "y": 300}, the spot every present `origin` here holds.
const Bytes kSpot{0xA2, 0x61, 'x', 0x01, 0x61, 'y', 0x19, 0x01, 0x2C};

Spot spot() {
    Spot s;
    s.x = 1;
    s.y = 300;
    return s;
}

/// The record of id 7 holding `seal` and `origin`.
Entry entry(const std::optional<Bytes> &seal, const std::optional<Spot> &origin) {
    Entry e;
    e.id = 7;
    if (seal) {
        e.seal = Seal::make(*seal);
        CHECK(e.seal.has_value(), "the seal is within its bound");
    }
    e.origin = origin;
    return e;
}

/// The codec's map, {0: record}, around the record's own map, given in parts.
Bytes framed(std::initializer_list<Bytes> parts) {
    Bytes bytes{0xA1, 0x00};
    for (const Bytes &part : parts) {
        bytes.insert(bytes.end(), part.begin(), part.end());
    }
    return bytes;
}

std::optional<Bytes> encoded(const Entry &e) {
    const Value value(e);
    return value.encode_to_vec();
}

bool spot_is(const std::optional<Spot> &held, std::uint16_t x, std::uint16_t y) {
    return held.has_value() && held->x == x && held->y == y;
}

void an_absent_byte_string_and_an_absent_record_are_left_out_of_the_map() {
    const Bytes want = framed({Bytes{0xA1}, kId});
    CHECK(encoded(entry(std::nullopt, std::nullopt)) == std::optional<Bytes>(want),
          "an absent field is no entry of the map and no part of its count");
    ::SCE::Forge::SceCursor cursor(want.data(), want.size());
    const auto decoded = Value::decode(cursor);
    CHECK(decoded && decoded->entry().id == 7 && !decoded->entry().seal.has_value() &&
              !decoded->entry().origin.has_value(),
          "a map without the keys reads both fields absent");
}

void an_empty_byte_string_is_written_and_read_as_present() {
    const Bytes want = framed({Bytes{0xA2}, kId, kSealKey, Bytes{0x40}});
    const auto empty = encoded(entry(Bytes{}, std::nullopt));
    CHECK(empty == std::optional<Bytes>(want), "an empty byte string is written as one of no byte");
    CHECK(empty != encoded(entry(std::nullopt, std::nullopt)), "absent and empty are two encodings");
    ::SCE::Forge::SceCursor cursor(want.data(), want.size());
    const auto decoded = Value::decode(cursor);
    CHECK(decoded && decoded->entry().seal.has_value() && decoded->entry().seal->empty() &&
              !decoded->entry().origin.has_value(),
          "a byte string of no byte reads present and empty, not absent");
}

void a_present_byte_string_and_record_are_written_in_the_order_of_their_keys() {
    const Bytes want = framed({Bytes{0xA3}, kId, kSealKey, Bytes{0x44, 0x01, 0x02, 0x03, 0x04}, kOriginKey, kSpot});
    CHECK(encoded(entry(Bytes{1, 2, 3, 4}, spot())) == std::optional<Bytes>(want),
          "every field present, each under its key, the shorter key first");
    ::SCE::Forge::SceCursor cursor(want.data(), want.size());
    const auto decoded = Value::decode(cursor);
    CHECK(decoded && decoded->entry().id == 7 && decoded->entry().seal == std::optional<Bytes>(Bytes{1, 2, 3, 4}) &&
              spot_is(decoded->entry().origin, 1, 300),
          "what was written is read back");
}

void a_record_without_its_byte_string_holds_the_other_field_that_may_be_absent() {
    const Bytes want = framed({Bytes{0xA2}, kId, kOriginKey, kSpot});
    CHECK(encoded(entry(std::nullopt, spot())) == std::optional<Bytes>(want),
          "the record is written, the byte string left out");
    ::SCE::Forge::SceCursor cursor(want.data(), want.size());
    const auto decoded = Value::decode(cursor);
    CHECK(decoded && !decoded->entry().seal.has_value() && spot_is(decoded->entry().origin, 1, 300),
          "the record reads present and the byte string absent");
}

void a_record_is_read_with_its_keys_in_any_order() {
    const Bytes bytes = framed({Bytes{0xA3}, kOriginKey, kSpot, kSealKey, Bytes{0x42, 0x09, 0x08}, kId});
    ::SCE::Forge::SceCursor cursor(bytes.data(), bytes.size());
    const auto decoded = Value::decode(cursor);
    CHECK(decoded && decoded->entry().id == 7 && decoded->entry().seal == std::optional<Bytes>(Bytes{9, 8}) &&
              spot_is(decoded->entry().origin, 1, 300),
          "`origin` before `seal` before `id` reads the same record");
}

void a_byte_string_past_its_bound_is_no_value_and_is_refused_on_the_read() {
    CHECK(!Seal::make(Bytes{1, 2, 3, 4, 5}).has_value(), "no seal holds five bytes past its bound of four");
    CHECK(encoded(entry(Bytes{1, 2, 3, 4}, std::nullopt)).has_value(), "one at its bound is written");
    const Bytes bytes = framed({Bytes{0xA2}, kId, kSealKey, Bytes{0x45, 0x01, 0x02, 0x03, 0x04, 0x05}});
    ::SCE::Forge::SceCursor cursor(bytes.data(), bytes.size());
    CHECK(!Value::decode(cursor) && cursor.remaining() == bytes.size(),
          "a byte string past its bound is refused, the cursor where it was");
}

}  // namespace

int main() {
    an_absent_byte_string_and_an_absent_record_are_left_out_of_the_map();
    an_empty_byte_string_is_written_and_read_as_present();
    a_present_byte_string_and_record_are_written_in_the_order_of_their_keys();
    a_record_without_its_byte_string_holds_the_other_field_that_may_be_absent();
    a_record_is_read_with_its_keys_in_any_order();
    a_byte_string_past_its_bound_is_no_value_and_is_refused_on_the_read();
    if (failures != 0) {
        std::fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    std::printf("cbor_sealed_generated: every check passed\n");
    return 0;
}
