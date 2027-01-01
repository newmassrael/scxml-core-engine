// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The codec walker over a CBOR codec's program (docs/adr/0242, D4), over the
// bytes the generator writes for the program of a two-entry codec.

#include <gtest/gtest.h>

#include <cstdint>
#include <vector>

#include "test/ImageCbor.h"

namespace {

namespace Image = SCE::Test::Image;
using Image::Datum;
using SCE::Forge::CodecError;

/// The program of `urgent: optional<bool>` at key 7 and `id: uint8` at key 3,
/// as the generator writes it.
const std::vector<std::uint8_t> PROGRAM = {1, 2, 0, 0, 0, 7, 0, 3, 3, 1, 0, 8, 0, 0,
                                           0, 0, 2, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0};

/// The descriptors of its record view: a truth value, an unsigned byte, the
/// optional truth value and the record.
std::vector<Image::Type> types() {
    Image::Type truth;
    truth.kind = Image::TypeKind::Bool;
    Image::Type byte;
    byte.kind = Image::TypeKind::Int;
    byte.integer = {8, false};
    Image::Type optional;
    optional.kind = Image::TypeKind::Optional;
    optional.element = 0;
    Image::Type record;
    record.kind = Image::TypeKind::Record;
    record.fields = {{"urgent", 2}, {"id", 1}};
    return {truth, byte, optional, record};
}

SCE::Forge::Decoded<Datum> decode(const std::vector<std::uint8_t> &frame) {
    const auto program = Image::readCborProgram(PROGRAM);
    SCE::Forge::SceCursor cursor(frame.data(), frame.size());
    return Image::decodeCbor(program, types(), 3, cursor);
}

TEST(SuiteImageCborTest, ReadsAFrameWhateverTheOrderOfItsKeys) {
    const auto decoded = decode({0xA2, 0x07, 0xF5, 0x03, 0x05});
    ASSERT_TRUE(decoded);
    EXPECT_TRUE((*decoded).items.at(0).flag);
    EXPECT_EQ((*decoded).items.at(1).number, 5U);
}

TEST(SuiteImageCborTest, WritesTheEntriesPresentInAscendingKeyOrder) {
    const auto program = Image::readCborProgram(PROGRAM);
    const auto decoded = decode({0xA2, 0x07, 0xF5, 0x03, 0x05});
    ASSERT_TRUE(decoded);
    std::vector<std::uint8_t> out;
    EXPECT_FALSE(Image::encodeCbor(program, types(), 3, *decoded, out));
    EXPECT_EQ(out, (std::vector<std::uint8_t>{0xA2, 0x03, 0x05, 0x07, 0xF5}));

    Datum absent = *decoded;
    absent.items.at(0) = Datum{};
    out.clear();
    EXPECT_FALSE(Image::encodeCbor(program, types(), 3, absent, out));
    EXPECT_EQ(out, (std::vector<std::uint8_t>{0xA1, 0x03, 0x05}));
}

TEST(SuiteImageCborTest, RefusesWhatTheCodecRefusesWithItsCode) {
    EXPECT_EQ(decode({0xA2, 0x03, 0x05, 0x03, 0x05}).error(), CodecError::CborDuplicateKey);
    EXPECT_EQ(decode({0xA1, 0x07, 0xF5}).error(), CodecError::CborRequiredKeyMissing);
    EXPECT_EQ(decode({0xA1, 0x03, 0x19, 0x01, 0x00}).error(), CodecError::CborOutOfRange);
    EXPECT_EQ(decode({0xA2, 0x03, 0x05}).error(), CodecError::NeedMoreBytes);
}

TEST(SuiteImageCborTest, SkipsAKeyNoEntryHas) {
    const auto decoded = decode({0xA2, 0x03, 0x05, 0x09, 0x00});
    ASSERT_TRUE(decoded);
    EXPECT_TRUE((*decoded).items.at(0).isNull());
}

TEST(SuiteImageCborTest, RefusesEveryPrefixOfAProgram) {
    for (std::size_t length = 0; length < PROGRAM.size(); ++length) {
        const std::vector<std::uint8_t> cut(PROGRAM.begin(), PROGRAM.begin() + static_cast<std::ptrdiff_t>(length));
        EXPECT_THROW(Image::readCborProgram(cut), Image::ImageError) << length;
    }
}

}  // namespace
