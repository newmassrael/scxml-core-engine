// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A value of a type a suite image describes (docs/adr/0242, D3), and its
// canonical form in the test log (docs/SCE_TEST_PROFILE.md §12.5): written
// and read by the image's type descriptors, so one walk serves every type of a
// suite. The forms, and the refusals of a value that is none, are those of
// test/Canonical.h and test/FromCanonical.h, which the generated units spell.

#ifndef SCE_CPP_TEST_IMAGE_VALUE_H
#define SCE_CPP_TEST_IMAGE_VALUE_H

#include <cstddef>
#include <cstdint>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "test/Canonical.h"
#include "test/FromCanonical.h"
#include "test/Image.h"

namespace SCE::Test::Image {

/// What a value holds.
enum class Kind : std::uint8_t {
    /// An optional value that is absent, and the value of a place nothing set.
    Null,
    Bool,
    Int,
    Float,
    Text,
    Bytes,
    Enum,
    Record,
    Union,
    List,
};

/// One value. An integer and the number of an enum are held as the 64 bits of
/// its two's complement, and `flag` says whether they are read as signed. A
/// record holds one item for each field of its type, an absent one Null, and
/// `names` the field of each; a union names its case in `text`, holds its
/// record or nothing, and `names` holds its tag where it was read from a value;
/// a list holds its elements.
struct Datum {
    Kind kind = Kind::Null;
    bool flag = false;
    std::uint64_t number = 0;
    double real = 0;
    std::string text;
    std::vector<std::uint8_t> octets;
    std::vector<Datum> items;
    std::vector<std::string> names;

    static Datum boolean(bool value) {
        Datum out;
        out.kind = Kind::Bool;
        out.flag = value;
        return out;
    }

    static Datum integer(std::uint64_t bits, bool isSigned) {
        Datum out;
        out.kind = Kind::Int;
        out.flag = isSigned;
        out.number = bits;
        return out;
    }

    static Datum enumerated(std::uint64_t bits, bool isSigned) {
        Datum out;
        out.kind = Kind::Enum;
        out.flag = isSigned;
        out.number = bits;
        return out;
    }

    static Datum string(std::string value) {
        Datum out;
        out.kind = Kind::Text;
        out.text = std::move(value);
        return out;
    }

    static Datum bytes(std::vector<std::uint8_t> value) {
        Datum out;
        out.kind = Kind::Bytes;
        out.octets = std::move(value);
        return out;
    }

    bool isNull() const {
        return kind == Kind::Null;
    }

    friend bool operator==(const Datum &left, const Datum &right) {
        return left.kind == right.kind && left.flag == right.flag && left.number == right.number &&
               left.real == right.real && left.text == right.text && left.octets == right.octets &&
               left.items == right.items && left.names == right.names;
    }

    friend bool operator!=(const Datum &left, const Datum &right) {
        return !(left == right);
    }
};

namespace detail {

/// The declared number `value` of an enum or union case, as the 64 bits a
/// value holds.
inline std::uint64_t bitsOf(const Wide &value) {
    return value.low;
}

/// The variant of `type` whose number `bits` are, or none.
inline const Variant *variantOf(const Type &type, std::uint64_t bits) {
    for (const Variant &variant : type.variants) {
        if (bitsOf(variant.value) == bits) {
            return &variant;
        }
    }
    return nullptr;
}

/// The field of `record` named `name`, or none.
inline std::optional<std::size_t> fieldOf(const Type &record, const std::string &name) {
    for (std::size_t i = 0; i < record.fields.size(); ++i) {
        if (record.fields[i].first == name) {
            return i;
        }
    }
    return std::nullopt;
}

/// `bits` as a signed or unsigned integer's decimal text.
inline Canonical::Value integerText(std::uint64_t bits, bool isSigned) {
    if (isSigned) {
        return Canonical::integer(static_cast<std::int64_t>(bits));
    }
    return Canonical::integer(bits);
}

}  // namespace detail

/// The canonical form of `value`, of type `type` of `types`. A value of a
/// closed enum that no variant declares is refused with
/// std::invalid_argument.
inline Canonical::Value canonical(const std::vector<Type> &types, std::uint32_t type, const Datum &value) {
    const Type &held = types.at(type);
    switch (held.kind) {
    case TypeKind::Bool:
        return Canonical::boolean(value.flag);
    case TypeKind::Int:
        return detail::integerText(value.number, held.integer.isSigned);
    case TypeKind::Float:
        break;
    case TypeKind::Text:
        return Canonical::text(value.text);
    case TypeKind::Bytes:
        return Canonical::bytes(value.octets);
    case TypeKind::Enum: {
        const Variant *variant = detail::variantOf(held, value.number);
        if (variant != nullptr) {
            return Canonical::text(variant->name);
        }
        if (held.strict) {
            return Canonical::enumerated(nullptr);
        }
        return detail::integerText(value.number, held.integer.isSigned);
    }
    case TypeKind::Record: {
        std::vector<Canonical::Field> fields;
        for (std::size_t i = 0; i < held.fields.size(); ++i) {
            std::size_t at = i;
            for (std::size_t each = 0; each < value.names.size(); ++each) {
                if (value.names[each] == held.fields[i].first) {
                    at = each;
                }
            }
            const Datum &item = value.items.at(at);
            std::optional<Canonical::Value> written;
            const std::uint32_t field = held.fields[i].second;
            if (types.at(field).kind == TypeKind::Optional) {
                if (!item.isNull()) {
                    written = canonical(types, types[field].element, item);
                }
            } else {
                written = canonical(types, field, item);
            }
            fields.push_back({held.fields[i].first, std::move(written)});
        }
        return Canonical::record(fields);
    }
    case TypeKind::Union: {
        std::optional<Canonical::Value> record;
        for (const UnionCase &each : held.cases) {
            if (each.variant == value.text && each.record) {
                record = canonical(types, *each.record, value.items.at(0));
            }
        }
        return Canonical::unionCase(value.text, std::move(record));
    }
    case TypeKind::Optional:
        if (value.isNull()) {
            return Canonical::Value(nullptr);
        }
        return canonical(types, held.element, value);
    case TypeKind::List:
        return Canonical::list(value.items,
                               [&](const Datum &element) { return canonical(types, held.element, element); });
    }
    throw std::invalid_argument("a value of this type has no canonical form");
}

/// The value the canonical form `value` writes, of type `type` of `types`,
/// standing at `what`: the one spelling of each value, everything else refused
/// with TraceRefusal.
inline Datum fromCanonical(const std::vector<Type> &types, std::uint32_t type, const FromCanonical::Value &value,
                           const std::string &what) {
    namespace From = SCE::Test::FromCanonical;
    const Type &held = types.at(type);
    switch (held.kind) {
    case TypeKind::Bool:
        return Datum::boolean(From::boolean(value, what));
    case TypeKind::Int: {
        const bool isSigned = held.integer.isSigned;
        const auto whole = [isSigned](std::uint64_t bits) { return Datum::integer(bits, isSigned); };
        switch (held.integer.bits) {
        case 8:
            return whole(isSigned ? static_cast<std::uint64_t>(From::integer<std::int8_t>(value, what))
                                  : From::integer<std::uint8_t>(value, what));
        case 16:
            return whole(isSigned ? static_cast<std::uint64_t>(From::integer<std::int16_t>(value, what))
                                  : From::integer<std::uint16_t>(value, what));
        case 32:
            return whole(isSigned ? static_cast<std::uint64_t>(From::integer<std::int32_t>(value, what))
                                  : From::integer<std::uint32_t>(value, what));
        default:
            return whole(isSigned ? static_cast<std::uint64_t>(From::integer<std::int64_t>(value, what))
                                  : From::integer<std::uint64_t>(value, what));
        }
    }
    case TypeKind::Float:
        break;
    case TypeKind::Text:
        return Datum::string(From::text<std::string>(value, held.max, what));
    case TypeKind::Bytes:
        return Datum::bytes(From::bytes<std::vector<std::uint8_t>>(value, held.max, what));
    case TypeKind::Enum: {
        if (!value.isString()) {
            throw From::detail::notA(value, what, "a value of an enum, which is its name");
        }
        const std::string &name = value.asString();
        for (const Variant &variant : held.variants) {
            if (variant.name == name) {
                return Datum::enumerated(detail::bitsOf(variant.value), held.integer.isSigned);
            }
        }
        if (held.strict) {
            throw From::detail::refused(what, "'" + name + "' names no variant of its enum");
        }
        if (!From::decimal(name)) {
            throw From::detail::refused(what, "'" + name + "' names no variant of its enum, and is no number");
        }
        const Type number{TypeKind::Int, held.integer};
        std::optional<std::uint64_t> raw;
        try {
            raw = fromCanonical({number}, 0, value, what).number;
        } catch (const TraceRefusal &) {
            throw From::detail::refused(what, name + " is past the range of its enum");
        }
        if (detail::variantOf(held, *raw) != nullptr) {
            throw From::detail::refused(what,
                                        name + " is the number of a declared variant, which is written by its name");
        }
        return Datum::enumerated(*raw, held.integer.isSigned);
    }
    case TypeKind::Record: {
        if (!value.isObject()) {
            throw From::detail::notA(value, what, "a record, which is an object of its fields");
        }
        for (const std::string &name : value.asObject().keys()) {
            if (!detail::fieldOf(held, name)) {
                throw From::detail::refused(what, "'" + name + "' is no field of its record");
            }
        }
        Datum out;
        out.kind = Kind::Record;
        for (const auto &[name, field] : held.fields) {
            const FromCanonical::Value *member = value.asObject().get(name);
            const std::string at = what + "." + name;
            out.names.push_back(name);
            if (types.at(field).kind == TypeKind::Optional) {
                out.items.push_back(member == nullptr ? Datum{}
                                                      : fromCanonical(types, types[field].element, *member, at));
                continue;
            }
            if (member == nullptr) {
                throw From::detail::refused(at, "the field is absent, and its type is not optional");
            }
            out.items.push_back(fromCanonical(types, field, *member, at));
        }
        return out;
    }
    case TypeKind::Union: {
        if (!value.isObject()) {
            throw From::detail::notA(value, what, "a value of a union, which is an object of one member");
        }
        const SCE::Saved::JsonObject &members = value.asObject();
        if (members.size() != 1) {
            throw From::detail::refused(what, "a value of a union is an object of one member, and this one has " +
                                                  std::to_string(members.size()));
        }
        const std::string &variant = members.keys().front();
        for (const UnionCase &each : held.cases) {
            if (each.variant != variant) {
                continue;
            }
            Datum out;
            out.kind = Kind::Union;
            out.text = variant;
            out.names = {held.tag};
            out.number = detail::bitsOf(each.value);
            out.flag = held.cases.empty() || types.at(held.tagEnum).integer.isSigned;
            if (each.record) {
                out.items.push_back(fromCanonical(types, *each.record, members.valueAt(0), what));
            } else {
                From::noRecord(members.valueAt(0), what);
            }
            return out;
        }
        throw From::detail::refused(what, "'" + variant + "' names no case of its union");
    }
    case TypeKind::Optional:
        return value.isNull() ? Datum{} : fromCanonical(types, held.element, value, what);
    case TypeKind::List: {
        const From::CanonicalList elements = From::elements(value, 0, held.max, what);
        Datum out;
        out.kind = Kind::List;
        for (const auto &element : elements) {
            out.items.push_back(fromCanonical(types, held.element, element, what + "[]"));
        }
        return out;
    }
    }
    throw From::detail::refused(what, "a value of this type has no canonical form");
}

}  // namespace SCE::Test::Image

#endif  // SCE_CPP_TEST_IMAGE_VALUE_H
