// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The reader of a suite image (docs/adr/0242, D3; docs/SCE_SUITE_IMAGE.md),
// on images written here by hand: what an image holds is read as it was
// written, and one that is cut short, of another version, or names what is not
// there is refused whole.

#include <gtest/gtest.h>

#include <cstdint>
#include <string>
#include <vector>

#include "saved/SavedJson.h"
#include "test/Image.h"
#include "test/ImageValue.h"
#include "test/TraceRefusal.h"

namespace {

namespace Image = SCE::Test::Image;

/// The bytes of one section.
struct Bytes {
    std::vector<std::uint8_t> out;

    Bytes &u8(std::uint8_t value) {
        out.push_back(value);
        return *this;
    }

    Bytes &little(std::uint64_t value, int width) {
        for (int i = 0; i < width; ++i) {
            out.push_back(static_cast<std::uint8_t>(value >> (8 * i)));
        }
        return *this;
    }

    Bytes &u16(std::uint16_t value) {
        return little(value, 2);
    }

    Bytes &u32(std::uint32_t value) {
        return little(value, 4);
    }
};

/// The string table of @p strings.
Bytes table(const std::vector<std::string> &strings) {
    Bytes out;
    out.u32(static_cast<std::uint32_t>(strings.size()));
    for (const std::string &text : strings) {
        out.u32(static_cast<std::uint32_t>(text.size()));
        out.out.insert(out.out.end(), text.begin(), text.end());
    }
    return out;
}

/// An image of @p sections, the eight of them in the order of their kinds.
std::vector<std::uint8_t> image(const std::vector<Bytes> &sections) {
    Bytes out;
    for (const char byte : Image::MAGIC) {
        out.u8(static_cast<std::uint8_t>(byte));
    }
    out.u16(Image::VERSION).u16(0).u32(static_cast<std::uint32_t>(sections.size()));
    std::uint32_t offset = static_cast<std::uint32_t>(out.out.size() + sections.size() * 12);
    std::uint32_t kind = 1;
    for (const Bytes &section : sections) {
        out.u32(kind++).u32(offset).u32(static_cast<std::uint32_t>(section.out.size()));
        offset += static_cast<std::uint32_t>(section.out.size());
    }
    for (const Bytes &section : sections) {
        out.out.insert(out.out.end(), section.out.begin(), section.out.end());
    }
    return out.out;
}

Bytes none() {
    Bytes out;
    out.u32(0);
    return out;
}

/// An image that holds one type, one template over it, and nothing else:
/// the template matches a value equal to 7.
std::vector<std::uint8_t> oneTemplate(std::uint32_t typeOfTemplate) {
    Bytes provenance;
    provenance.u32(0).u32(0);
    Bytes types;
    types.u32(1).u8(1).u8(32).u8(0);  // uint32
    Bytes suite;
    suite.u8(0);
    Bytes templates;
    templates.u32(1).u32(1).u32(typeOfTemplate).u32(0);
    // compare, equal, subject, int u32 7
    templates.u8(1).u8(0).u8(27);
    templates.u8(1).u8(1).u8(32).little(7, 8).little(0, 8);
    templates.u8(0);  // no value
    return image({table({"digest", "seven"}), provenance, types, none(), none(), none(), suite, templates});
}

TEST(SuiteImageTest, ReadsWhatAnImageHolds) {
    const Image::SuiteImage read = Image::read(oneTemplate(0));
    ASSERT_EQ(read.types.size(), 1u);
    EXPECT_EQ(read.types[0].kind, Image::TypeKind::Int);
    ASSERT_EQ(read.templates.size(), 1u);
    const Image::Template &seven = read.templates[0];
    EXPECT_EQ(seven.name, "seven");
    EXPECT_EQ(seven.matcher.op, Image::MatcherOp::Compare);
    ASSERT_EQ(seven.matcher.operands.size(), 2u);
    EXPECT_EQ(seven.matcher.operands[0].op, Image::Op::Subject);
    EXPECT_EQ(seven.matcher.operands[1].op, Image::Op::Int);
    EXPECT_EQ(seven.matcher.operands[1].number.low, 7u);
    EXPECT_FALSE(read.suite.has_value());
}

TEST(SuiteImageTest, RefusesEveryPrefixAndAByteBeyond) {
    const std::vector<std::uint8_t> bytes = oneTemplate(0);
    for (std::size_t length = 0; length < bytes.size(); ++length) {
        EXPECT_THROW(Image::read(bytes.data(), length), Image::ImageError) << length;
    }
    std::vector<std::uint8_t> longer = bytes;
    longer.push_back(0);
    EXPECT_THROW(Image::read(longer), Image::ImageError);
}

TEST(SuiteImageTest, RefusesAnotherVersionAndAnotherMagic) {
    std::vector<std::uint8_t> version = oneTemplate(0);
    version[8] = 2;
    EXPECT_THROW(Image::read(version), Image::ImageError);
    std::vector<std::uint8_t> magic = oneTemplate(0);
    magic[0] = 'X';
    EXPECT_THROW(Image::read(magic), Image::ImageError);
}

TEST(SuiteImageTest, RefusesANumberThatNamesWhatIsNotThere) {
    EXPECT_THROW(Image::read(oneTemplate(1)), Image::ImageError);
}

/// The types of a record of a closed enum, an open enum, an integer, an
/// optional byte string and a list of optional integers.
std::vector<Image::Type> recordTypes() {
    std::vector<Image::Type> types(8);
    types[0].kind = Image::TypeKind::Enum;
    types[0].integer = {8, false};
    types[0].strict = true;
    types[0].variants = {{"red", {1, 0}}};
    types[1].kind = Image::TypeKind::Enum;
    types[1].integer = {8, false};
    types[1].variants = {{"on", {1, 0}}};
    types[2].kind = Image::TypeKind::Int;
    types[2].integer = {16, true};
    types[3].kind = Image::TypeKind::Bytes;
    types[3].max = 4;
    types[4].kind = Image::TypeKind::Optional;
    types[4].element = 3;
    types[5].kind = Image::TypeKind::Optional;
    types[5].element = 2;
    types[6].kind = Image::TypeKind::List;
    types[6].element = 5;
    types[6].max = 2;
    types[7].kind = Image::TypeKind::Record;
    types[7].fields = {{"color", 0}, {"mode", 1}, {"n", 2}, {"data", 4}, {"ns", 6}};
    return types;
}

std::string written(const std::vector<Image::Type> &types, const Image::Datum &value) {
    return SCE::Saved::writeCanonical(Image::canonical(types, 7, value));
}

Image::Datum read(const std::vector<Image::Type> &types, const std::string &text) {
    return Image::fromCanonical(types, 7, SCE::Saved::parseJson(text), "Record");
}

TEST(SuiteImageValueTest, ReadsBackTheFormItWrites) {
    const std::vector<Image::Type> types = recordTypes();
    const std::string text = R"({"color":"red","data":"00FF","mode":"3","n":"-2","ns":["1",null]})";
    EXPECT_EQ(written(types, read(types, text)), text);
    const std::string omitted = R"({"color":"red","mode":"on","n":"32767","ns":[]})";
    EXPECT_EQ(written(types, read(types, omitted)), omitted);
}

TEST(SuiteImageValueTest, RefusesEveryOtherSpelling) {
    const std::vector<Image::Type> types = recordTypes();
    for (const char *refused : {
             R"({"color":"blue","mode":"on","n":"1","ns":[]})",
             R"({"color":"red","mode":"1","n":"1","ns":[]})",
             R"({"color":"red","mode":"on","n":"32768","ns":[]})",
             R"({"color":"red","mode":"on","n":"01","ns":[]})",
             R"({"color":"red","mode":"on","ns":[]})",
             R"({"color":"red","mode":"on","n":"1","ns":[],"x":"1"})",
             R"({"color":"red","mode":"on","n":"1","ns":["1","2","3"]})",
             R"({"color":"red","mode":"on","n":"1","ns":[],"data":"ff"})",
         }) {
        EXPECT_THROW(read(types, refused), SCE::Test::TraceRefusal) << refused;
    }
}

}  // namespace
