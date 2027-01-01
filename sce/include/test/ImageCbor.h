// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The codec walker of a CBOR codec's program (docs/adr/0242, D3 and D4): the
// decode of a frame into the value of its record view, and the encode of such a
// value into a frame. The program says the wire's facts (docs/SCE_SUITE_IMAGE.md,
// "Codec programs"), the type descriptors the value's; both are walked side by
// side, and every byte is read and written by the CBOR runtime the generated
// C++ codecs use, so a refusal is the code they refuse with.

#ifndef SCE_CPP_TEST_IMAGE_CBOR_H
#define SCE_CPP_TEST_IMAGE_CBOR_H

#include <cstddef>
#include <cstdint>
#include <limits>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "sce/forge/cbor.h"
#include "sce/forge/codec.h"
#include "test/Image.h"
#include "test/ImageValue.h"

namespace SCE::Test::Image {

/// What the wire says of a value a CBOR codec holds.
struct CborShape {
    enum class Kind : std::uint8_t { Int, Float, Decimal, Bool, Text, Bytes, Enum, Record, Union, List, Nullable };

    Kind kind = Kind::Bool;
    /// The width of a number, and whether an integer is signed.
    std::uint32_t bits = 0;
    bool isSigned = false;
    /// The most bytes of a text or byte string, elements of a list, and the
    /// fewest elements of a list.
    std::uint32_t max = 0;
    std::uint32_t min = 0;
    /// A byte string of `max` bytes and no other number; an enum that refuses
    /// an undeclared number.
    bool exact = false;
    bool closed = false;
    /// A record's fields by id, with whether each may be absent and the bytes a
    /// map that lacks the key reads, and their places in the order the map
    /// writes them.
    struct Field;
    std::vector<Field> fields;
    std::vector<std::uint32_t> byKey;
    /// A union's cases by variant name, each with its record's shape.
    struct Case;
    std::vector<Case> cases;
    /// The element of a list, or of one that may be absent: one or none.
    std::vector<CborShape> element;
};

struct CborShape::Field {
    std::string id;
    bool optional = false;
    std::optional<std::vector<std::uint8_t>> lacked;
    CborShape shape;
};

struct CborShape::Case {
    std::string variant;
    /// The record the case holds: one or none.
    std::vector<CborShape> record;
};

/// The program of a CBOR codec: its entries in the order of the record view's
/// fields, and their places in ascending key order.
struct CborProgram {
    struct Entry {
        std::uint8_t key = 0;
        bool required = false;
        CborShape shape;
    };

    std::vector<Entry> entries;
    std::vector<std::uint32_t> byKey;
};

namespace cbordetail {

using ::SCE::Forge::CodecError;
namespace cbor = ::SCE::Forge::Cbor;

/// The deepest shape a reader follows.
inline constexpr std::size_t MAX_DEPTH = 64;

class ProgramReader {
public:
    explicit ProgramReader(const std::vector<std::uint8_t> &bytes) : bytes_(bytes) {}

    std::uint8_t u8() {
        need(1);
        return bytes_[at_++];
    }

    std::uint32_t u32() {
        need(4);
        std::uint32_t out = 0;
        for (int i = 0; i < 4; ++i) {
            out |= static_cast<std::uint32_t>(bytes_[at_ + static_cast<std::size_t>(i)]) << (8 * i);
        }
        at_ += 4;
        return out;
    }

    /// A count of at most the bytes left, since each thing counted takes one.
    std::uint32_t count() {
        const std::uint32_t out = u32();
        need(out);
        return out;
    }

    bool flag() {
        const std::uint8_t out = u8();
        if (out > 1) {
            throw ImageError("a flag that is neither 0 nor 1");
        }
        return out != 0;
    }

    std::vector<std::uint8_t> octets() {
        const std::uint32_t size = count();
        std::vector<std::uint8_t> out(bytes_.begin() + static_cast<std::ptrdiff_t>(at_),
                                      bytes_.begin() + static_cast<std::ptrdiff_t>(at_ + size));
        at_ += size;
        return out;
    }

    std::string string() {
        const std::vector<std::uint8_t> raw = octets();
        return std::string(raw.begin(), raw.end());
    }

    std::vector<std::uint32_t> places(std::size_t of) {
        std::vector<std::uint32_t> out(count());
        if (out.size() != of) {
            throw ImageError("an order that is not of every place");
        }
        for (std::uint32_t &place : out) {
            place = u32();
            if (place >= of) {
                throw ImageError("a place that is not there");
            }
        }
        return out;
    }

    CborShape shape(std::size_t depth) {
        if (depth > MAX_DEPTH) {
            throw ImageError("a shape nested past the depth a reader follows");
        }
        CborShape out;
        const std::uint8_t tag = u8();
        switch (tag) {
        case 0:
            out.kind = CborShape::Kind::Int;
            out.bits = u32();
            out.isSigned = flag();
            if (out.bits != 8 && out.bits != 16 && out.bits != 32 && out.bits != 64) {
                throw ImageError("an integer of no width");
            }
            return out;
        case 1:
            out.kind = CborShape::Kind::Float;
            out.bits = u32();
            return out;
        case 2:
            out.kind = CborShape::Kind::Decimal;
            static_cast<void>(u8());
            static_cast<void>(u8());
            return out;
        case 3:
            out.kind = CborShape::Kind::Bool;
            return out;
        case 4:
            out.kind = CborShape::Kind::Text;
            out.max = u32();
            return out;
        case 5:
            out.kind = CborShape::Kind::Bytes;
            out.max = u32();
            out.exact = flag();
            return out;
        case 6:
            out.kind = CborShape::Kind::Enum;
            out.closed = flag();
            return out;
        case 7: {
            out.kind = CborShape::Kind::Record;
            const std::uint32_t fields = count();
            for (std::uint32_t i = 0; i < fields; ++i) {
                CborShape::Field field;
                field.id = string();
                field.optional = flag();
                if (flag()) {
                    field.lacked = octets();
                }
                field.shape = shape(depth + 1);
                out.fields.push_back(std::move(field));
            }
            out.byKey = places(out.fields.size());
            return out;
        }
        case 8: {
            out.kind = CborShape::Kind::Union;
            const std::uint32_t cases = count();
            for (std::uint32_t i = 0; i < cases; ++i) {
                CborShape::Case each;
                each.variant = string();
                if (flag()) {
                    each.record.push_back(shape(depth + 1));
                    if (each.record.front().kind != CborShape::Kind::Record) {
                        throw ImageError("a case that holds no record");
                    }
                }
                out.cases.push_back(std::move(each));
            }
            return out;
        }
        case 9:
            out.kind = CborShape::Kind::List;
            out.max = u32();
            out.min = u32();
            out.element.push_back(shape(depth + 1));
            return out;
        case 10:
            out.kind = CborShape::Kind::Nullable;
            out.element.push_back(shape(depth + 1));
            return out;
        default:
            throw ImageError("a shape of no known kind");
        }
    }

    bool atEnd() const {
        return at_ == bytes_.size();
    }

private:
    void need(std::size_t size) const {
        if (bytes_.size() - at_ < size) {
            throw ImageError("it ends early");
        }
    }

    const std::vector<std::uint8_t> &bytes_;
    std::size_t at_ = 0;
};

/// The type a field of a value holds where it is there: the element of an
/// optional one.
inline std::uint32_t presentType(const std::vector<Type> &types, std::uint32_t type) {
    return types.at(type).kind == TypeKind::Optional ? types[type].element : type;
}

inline std::size_t fieldAt(const Type &record, const std::string &name) {
    const std::optional<std::size_t> at = detail::fieldOf(record, name);
    if (!at) {
        throw ImageError("a field its record's descriptor does not hold");
    }
    return *at;
}

/// A record of `type`, every field absent.
inline Datum emptyRecord(const Type &type) {
    Datum out;
    out.kind = Kind::Record;
    out.items.resize(type.fields.size());
    for (const auto &[name, field] : type.fields) {
        static_cast<void>(field);
        out.names.push_back(name);
    }
    return out;
}

using Read = ::SCE::Forge::Decoded<Datum>;

inline Read readShape(const CborShape &shape, const std::vector<Type> &types, std::uint32_t type,
                      ::SCE::Forge::SceCursor &c);

inline Read readNumber(std::uint64_t bits, bool isSigned, ::SCE::Forge::SceCursor &c) {
    if (!isSigned) {
        const std::uint64_t most =
            bits >= 64 ? std::numeric_limits<std::uint64_t>::max() : (std::uint64_t{1} << bits) - 1;
        const auto value = cbor::read_uint_upto(c, most);
        if (!value) {
            return value.error();
        }
        return Datum::integer(*value, false);
    }
    const std::int64_t most =
        bits >= 64 ? std::numeric_limits<std::int64_t>::max() : (std::int64_t{1} << (bits - 1)) - 1;
    const auto value = cbor::read_int_within(c, -most - 1, most);
    if (!value) {
        return value.error();
    }
    return Datum::integer(static_cast<std::uint64_t>(*value), true);
}

inline Read readRecord(const CborShape &shape, const std::vector<Type> &types, std::uint32_t type,
                       ::SCE::Forge::SceCursor &c) {
    const Type &record = types.at(type);
    const auto count = cbor::read_map_len(c);
    if (!count) {
        return count.error();
    }
    Datum out = emptyRecord(record);
    std::vector<bool> held(shape.fields.size(), false);
    for (std::uint64_t i = 0; i < *count; ++i) {
        const auto key = cbor::read_text(c, std::nullopt);
        if (!key) {
            return key.error();
        }
        std::size_t at = 0;
        while (at < shape.fields.size() && shape.fields[at].id != *key) {
            ++at;
        }
        if (at == shape.fields.size()) {
            const auto skipped = cbor::skip(c);
            if (!skipped) {
                return skipped.error();
            }
            continue;
        }
        // A key given twice is not one map entry.
        if (held[at]) {
            return CodecError::CborDuplicateKey;
        }
        const std::size_t member = fieldAt(record, shape.fields[at].id);
        Read value = readShape(shape.fields[at].shape, types, presentType(types, record.fields[member].second), c);
        if (!value) {
            return value.error();
        }
        out.items[member] = std::move(*value);
        held[at] = true;
    }
    for (std::size_t at = 0; at < shape.fields.size(); ++at) {
        const CborShape::Field &field = shape.fields[at];
        if (held[at] || field.optional) {
            continue;
        }
        if (!field.lacked) {
            return CodecError::CborRequiredKeyMissing;
        }
        // A map of a revision before the field was added lacks its key, and
        // reads its default (docs/adr/0044).
        const std::size_t member = fieldAt(record, field.id);
        ::SCE::Forge::SceCursor lacked(field.lacked->data(), field.lacked->size());
        Read value = readShape(field.shape, types, presentType(types, record.fields[member].second), lacked);
        if (!value) {
            return value.error();
        }
        out.items[member] = std::move(*value);
    }
    return out;
}

inline Read readUnion(const CborShape &shape, const std::vector<Type> &types, std::uint32_t type,
                      ::SCE::Forge::SceCursor &c) {
    const Type &held = types.at(type);
    const auto entries = cbor::read_map_len(c);
    if (!entries) {
        return entries.error();
    }
    if (*entries != 1) {
        return CodecError::CborUnionEntries;
    }
    const auto name = cbor::read_text(c, std::nullopt);
    if (!name) {
        return name.error();
    }
    for (const CborShape::Case &each : shape.cases) {
        if (each.variant != *name) {
            continue;
        }
        const UnionCase *declared = nullptr;
        for (const UnionCase &one : held.cases) {
            if (one.variant == each.variant) {
                declared = &one;
            }
        }
        if (declared == nullptr) {
            throw ImageError("a case its union's descriptor does not hold");
        }
        Datum out;
        out.kind = Kind::Union;
        out.text = each.variant;
        out.names = {held.tag};
        out.number = detail::bitsOf(declared->value);
        out.flag = types.at(held.tagEnum).integer.isSigned;
        if (!each.record.empty()) {
            Read record = readRecord(each.record.front(), types, declared->record.value(), c);
            if (!record) {
                return record.error();
            }
            out.items.push_back(std::move(*record));
        } else {
            const auto empty = cbor::read_empty_case(c);
            if (!empty) {
                return empty.error();
            }
        }
        return out;
    }
    return CodecError::CborUnknownVariant;
}

inline Read readShape(const CborShape &shape, const std::vector<Type> &types, std::uint32_t type,
                      ::SCE::Forge::SceCursor &c) {
    switch (shape.kind) {
    case CborShape::Kind::Int:
        return readNumber(shape.bits, shape.isSigned, c);
    case CborShape::Kind::Float:
    case CborShape::Kind::Decimal:
        // A codec door refuses a value no trace writes, so no program of a
        // message type holds one.
        throw ImageError("a value no trace writes");
    case CborShape::Kind::Bool: {
        const auto value = cbor::read_bool(c);
        if (!value) {
            return value.error();
        }
        return Datum::boolean(*value);
    }
    case CborShape::Kind::Text: {
        auto value = cbor::read_text(c, shape.max);
        if (!value) {
            return value.error();
        }
        return Datum::string(std::move(*value));
    }
    case CborShape::Kind::Bytes: {
        auto value = shape.exact ? cbor::read_bytes_exact(c, shape.max) : cbor::read_bytes(c, shape.max);
        if (!value) {
            return value.error();
        }
        return Datum::bytes(std::move(*value));
    }
    case CborShape::Kind::Enum: {
        const Type &held = types.at(type);
        Read number = readNumber(held.integer.bits, held.integer.isSigned, c);
        if (!number) {
            return number.error();
        }
        const std::uint64_t bits = (*number).number;
        if (shape.closed && detail::variantOf(held, bits) == nullptr) {
            return CodecError::UndeclaredEnumValue;
        }
        return Datum::enumerated(bits, held.integer.isSigned);
    }
    case CborShape::Kind::Record:
        return readRecord(shape, types, type, c);
    case CborShape::Kind::Union:
        return readUnion(shape, types, type, c);
    case CborShape::Kind::List: {
        const auto length = cbor::read_array_len(c);
        if (!length) {
            return length.error();
        }
        // Judged before any element is read (docs/adr/0101, section 3.3).
        if (*length > shape.max || *length < shape.min) {
            return CodecError::CborOutOfRange;
        }
        Datum out;
        out.kind = Kind::List;
        for (std::uint64_t i = 0; i < *length; ++i) {
            Read element = readShape(shape.element.at(0), types, types.at(type).element, c);
            if (!element) {
                return element.error();
            }
            out.items.push_back(std::move(*element));
        }
        return out;
    }
    case CborShape::Kind::Nullable: {
        const auto null = cbor::take_null(c);
        if (!null) {
            return null.error();
        }
        if (*null) {
            return Datum{};
        }
        return readShape(shape.element.at(0), types, presentType(types, type), c);
    }
    }
    throw ImageError("a shape of no known kind");
}

using Written = std::optional<CodecError>;

inline Written writeShape(const CborShape &shape, const std::vector<Type> &types, std::uint32_t type,
                          const Datum &value, ::SCE::Forge::SceSink &w);

inline Written writeRecord(const CborShape &shape, const std::vector<Type> &types, std::uint32_t type,
                           const Datum &value, ::SCE::Forge::SceSink &w) {
    const Type &record = types.at(type);
    std::uint64_t count = 0;
    for (const CborShape::Field &field : shape.fields) {
        if (!value.items.at(fieldAt(record, field.id)).isNull()) {
            ++count;
        }
    }
    if (auto e = cbor::write_map_head(w, count)) {
        return e;
    }
    for (const std::uint32_t at : shape.byKey) {
        const CborShape::Field &field = shape.fields.at(at);
        const std::size_t member = fieldAt(record, field.id);
        const Datum &item = value.items.at(member);
        if (item.isNull()) {
            continue;
        }
        if (auto e = cbor::write_text(w, field.id)) {
            return e;
        }
        if (auto e = writeShape(field.shape, types, presentType(types, record.fields[member].second), item, w)) {
            return e;
        }
    }
    return std::nullopt;
}

inline Written writeShape(const CborShape &shape, const std::vector<Type> &types, std::uint32_t type,
                          const Datum &value, ::SCE::Forge::SceSink &w) {
    switch (shape.kind) {
    case CborShape::Kind::Int:
        return shape.isSigned ? cbor::write_int(w, static_cast<std::int64_t>(value.number))
                              : cbor::write_uint(w, value.number);
    case CborShape::Kind::Float:
    case CborShape::Kind::Decimal:
        throw ImageError("a value no trace writes");
    case CborShape::Kind::Bool:
        return cbor::write_bool(w, value.flag);
    case CborShape::Kind::Text:
        if (value.text.size() > shape.max) {
            return CodecError::CborOutOfRange;
        }
        return cbor::write_text(w, value.text);
    case CborShape::Kind::Bytes:
        if (shape.exact && value.octets.size() != shape.max) {
            return CodecError::CborWrongLength;
        }
        if (value.octets.size() > shape.max) {
            return CodecError::CborOutOfRange;
        }
        return cbor::write_bytes(w, {value.octets.data(), value.octets.size()});
    case CborShape::Kind::Enum: {
        const Type &held = types.at(type);
        if (shape.closed && detail::variantOf(held, value.number) == nullptr) {
            return CodecError::UndeclaredEnumValue;
        }
        return held.integer.isSigned ? cbor::write_int(w, static_cast<std::int64_t>(value.number))
                                     : cbor::write_uint(w, value.number);
    }
    case CborShape::Kind::Record:
        return writeRecord(shape, types, type, value, w);
    case CborShape::Kind::Union: {
        const Type &held = types.at(type);
        for (const CborShape::Case &each : shape.cases) {
            if (each.variant != value.text) {
                continue;
            }
            if (auto e = cbor::write_variant(w, each.variant)) {
                return e;
            }
            if (each.record.empty()) {
                return cbor::write_map_head(w, 0);
            }
            for (const UnionCase &one : held.cases) {
                if (one.variant == each.variant) {
                    return writeRecord(each.record.front(), types, one.record.value(), value.items.at(0), w);
                }
            }
        }
        return CodecError::CborUnknownVariant;
    }
    case CborShape::Kind::List: {
        if (value.items.size() > shape.max || value.items.size() < shape.min) {
            return CodecError::CborOutOfRange;
        }
        if (auto e = cbor::write_array_head(w, value.items.size())) {
            return e;
        }
        for (const Datum &element : value.items) {
            if (auto e = writeShape(shape.element.at(0), types, types.at(type).element, element, w)) {
                return e;
            }
        }
        return std::nullopt;
    }
    case CborShape::Kind::Nullable:
        if (value.isNull()) {
            return cbor::write_null(w);
        }
        return writeShape(shape.element.at(0), types, presentType(types, type), value, w);
    }
    throw ImageError("a shape of no known kind");
}

}  // namespace cbordetail

/// The program `bytes` states, which is a CBOR codec's; ImageError where they
/// are not one.
inline CborProgram readCborProgram(const std::vector<std::uint8_t> &bytes) {
    cbordetail::ProgramReader r(bytes);
    if (r.u8() != 1) {
        throw ImageError("a program of no CBOR codec");
    }
    CborProgram out;
    const std::uint32_t entries = r.count();
    for (std::uint32_t i = 0; i < entries; ++i) {
        CborProgram::Entry entry;
        entry.key = r.u8();
        entry.required = r.flag();
        entry.shape = r.shape(0);
        out.entries.push_back(std::move(entry));
    }
    out.byKey = r.places(out.entries.size());
    if (!r.atEnd()) {
        throw ImageError("bytes nothing reads");
    }
    return out;
}

/// The value of the record view, of type `type` of `types`, the frame at
/// `cursor` holds: one CBOR map, its keys in any order, a key no entry has
/// skipped, a key given twice and a required entry missing refused. The cursor
/// passes the map on success and stays where a refusal finds it.
inline ::SCE::Forge::Decoded<Datum> decodeCbor(const CborProgram &program, const std::vector<Type> &types,
                                               std::uint32_t type, ::SCE::Forge::SceCursor &cursor) {
    namespace cbor = ::SCE::Forge::Cbor;
    using ::SCE::Forge::CodecError;
    const Type &record = types.at(type);
    if (record.fields.size() != program.entries.size()) {
        throw ImageError("a program of another record");
    }
    ::SCE::Forge::SceCursor c = cursor;
    const auto count = cbor::read_map_len(c);
    if (!count) {
        return count.error();
    }
    Datum out = cbordetail::emptyRecord(record);
    std::vector<bool> held(program.entries.size(), false);
    for (std::uint64_t i = 0; i < *count; ++i) {
        const auto key = cbor::read_uint(c);
        if (!key) {
            return key.error();
        }
        std::size_t at = 0;
        while (at < program.entries.size() && program.entries[at].key != *key) {
            ++at;
        }
        if (at == program.entries.size()) {
            const auto skipped = cbor::skip(c);
            if (!skipped) {
                return skipped.error();
            }
            continue;
        }
        if (held[at]) {
            return CodecError::CborDuplicateKey;
        }
        auto value = cbordetail::readShape(program.entries[at].shape, types,
                                           cbordetail::presentType(types, record.fields[at].second), c);
        if (!value) {
            return value.error();
        }
        out.items[at] = std::move(*value);
        held[at] = true;
    }
    for (std::size_t at = 0; at < program.entries.size(); ++at) {
        if (program.entries[at].required && !held[at]) {
            return CodecError::CborRequiredKeyMissing;
        }
    }
    cursor = c;
    return out;
}

/// Append to `out` the frame of `value`, of type `type` of `types`: the
/// entries present in ascending key order, every head in its shortest form
/// (RFC 8949, section 4.2.1). A value the wire cannot carry is refused and
/// `out` is left as it was.
inline std::optional<::SCE::Forge::CodecError> encodeCbor(const CborProgram &program, const std::vector<Type> &types,
                                                          std::uint32_t type, const Datum &value,
                                                          std::vector<std::uint8_t> &out) {
    namespace cbor = ::SCE::Forge::Cbor;
    const Type &record = types.at(type);
    if (record.fields.size() != program.entries.size() || value.items.size() != program.entries.size()) {
        throw ImageError("a program of another record");
    }
    std::vector<std::uint8_t> frame;
    ::SCE::Forge::VectorSink w(frame);
    std::uint64_t count = 0;
    for (const Datum &item : value.items) {
        if (!item.isNull()) {
            ++count;
        }
    }
    if (auto e = cbor::write_map_head(w, count)) {
        return e;
    }
    for (const std::uint32_t at : program.byKey) {
        if (value.items.at(at).isNull()) {
            continue;
        }
        if (auto e = cbor::write_uint(w, program.entries.at(at).key)) {
            return e;
        }
        if (auto e =
                cbordetail::writeShape(program.entries[at].shape, types,
                                       cbordetail::presentType(types, record.fields[at].second), value.items[at], w)) {
            return e;
        }
    }
    out.insert(out.end(), frame.begin(), frame.end());
    return std::nullopt;
}

}  // namespace SCE::Test::Image

#endif  // SCE_CPP_TEST_IMAGE_CBOR_H
