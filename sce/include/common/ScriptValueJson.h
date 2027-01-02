// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#ifndef SCE_CPP_COMMON_SCRIPT_VALUE_JSON_H
#define SCE_CPP_COMMON_SCRIPT_VALUE_JSON_H

#include "SCXMLTypes.h"
#include "common/JsonText.h"

#include <algorithm>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <map>
#include <memory>
#include <string>
#include <utility>
#include <variant>
#include <vector>

/**
 * @brief The one JSON text of a script value: what a value that leaves the data model is
 * written as
 *
 * The compact form every engine writes (ARCHITECTURE.md, "JSON Text", "JSON Number Text"
 * and "JSON Object Key Order"): `null` for an absent value, a string escaped by
 * `JsonText`, a whole number as its digits, a float as ECMAScript spells it and `null` for
 * one that is not finite, an array in its order, and the members of an object ascending by
 * their keys' bytes at every depth.
 *
 * Header-only, because the text form of a value is asked for where no SCE library is
 * linked: a generated machine under `datamodel="sce-static"` gives a `<param>` its text by
 * `ScriptResultUtils::valueText`. The event JSON a `<send>` carries
 * (`EventDataHelper::buildEventDataJson`) is written by the same functions, so the text a
 * form parameter carries and the value the event carries are one spelling.
 */
namespace SCE::ScriptValueJson {

/**
 * @brief Append the object whose members are `members`, each a key with the JSON text of its
 * value, ascending by the keys' bytes (a `std::map` of `std::string` iterates in that order)
 */
inline void appendObject(std::string &out, const std::map<std::string, std::string> &members) {
    out += '{';
    bool first = true;
    for (const auto &[key, value] : members) {
        if (!first) {
            out += ',';
        }
        first = false;
        out += '"';
        JsonText::appendEscaped(out, key);
        out += "\":";
        out += value;
    }
    out += '}';
}

/** @brief The object `appendObject` writes, as its own text */
inline std::string object(const std::map<std::string, std::string> &members) {
    std::string out;
    appendObject(out, members);
    return out;
}

namespace detail {

/// The key of a member still to be written, with the colon after it.
struct PendingKey {
    const std::string *key;
};

/// What of an array or an object is still to be written: a value, a member's key, or a mark.
using Pending = std::variant<const ScriptValue *, PendingKey, char>;

/// Writes one value to `out`. A scalar is written at once; an array or an object writes its
/// opening mark and leaves the rest on `pending`, the last of it first, so a value nested to
/// any depth is walked by a loop and not by a call of a function by itself.
struct ScriptValueWriter {
    std::string &out;
    std::vector<Pending> &pending;

    // JSON has no `undefined`; an absent value is `null`.
    void operator()(const ScriptUndefined & /*held*/) const {
        out += "null";
    }

    void operator()(const ScriptNull & /*held*/) const {
        out += "null";
    }

    void operator()(bool held) const {
        out += held ? "true" : "false";
    }

    void operator()(int64_t held) const {
        out += std::to_string(held);
    }

    // JSON has no spelling for a float that is not finite.
    void operator()(double held) const {
        out += std::isfinite(held) ? JsonText::numberText(held) : "null";
    }

    void operator()(const std::string &held) const {
        out += '"';
        JsonText::appendEscaped(out, held);
        out += '"';
    }

    void operator()(const std::shared_ptr<ScriptArray> &held) const {
        out += '[';
        pending.emplace_back(']');
        if (held) {
            for (std::size_t at = held->elements.size(); at > 0U; --at) {
                pending.emplace_back(&held->elements[at - 1U]);
                if (at > 1U) {
                    pending.emplace_back(',');
                }
            }
        }
    }

    // The properties are held unordered; the text orders them by their keys' bytes.
    void operator()(const std::shared_ptr<ScriptObject> &held) const {
        out += '{';
        pending.emplace_back('}');
        if (held) {
            std::vector<const std::pair<const std::string, ScriptValue> *> members;
            members.reserve(held->properties.size());
            for (const auto &member : held->properties) {
                members.push_back(&member);
            }
            std::sort(members.begin(), members.end(),
                      [](const auto *left, const auto *right) { return left->first < right->first; });
            for (std::size_t at = members.size(); at > 0U; --at) {
                pending.emplace_back(&members[at - 1U]->second);
                pending.emplace_back(PendingKey{&members[at - 1U]->first});
                if (at > 1U) {
                    pending.emplace_back(',');
                }
            }
        }
    }
};

}  // namespace detail

/** @brief Append the JSON text of `value` */
inline void append(std::string &out, const ScriptValue &value) {
    std::vector<detail::Pending> pending;
    const detail::ScriptValueWriter write{out, pending};
    std::visit(write, value);
    while (!pending.empty()) {
        const detail::Pending next = pending.back();
        pending.pop_back();
        if (const auto *mark = std::get_if<char>(&next)) {
            out += *mark;
        } else if (const auto *member = std::get_if<detail::PendingKey>(&next)) {
            write(*member->key);
            out += ':';
        } else {
            std::visit(write, *std::get<const ScriptValue *>(next));
        }
    }
}

/** @brief The JSON text of `value` */
inline std::string text(const ScriptValue &value) {
    std::string out;
    append(out, value);
    return out;
}

}  // namespace SCE::ScriptValueJson

#endif  // SCE_CPP_COMMON_SCRIPT_VALUE_JSON_H
