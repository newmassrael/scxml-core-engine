// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The requests of the protocol of a test manager (docs/adr/0247, D2 to D5): what a
// manager writes for the program of a suite,
// `schemas/sce-test-run-request.v1.schema.json`, each a JSON object on a line of its
// own, in any spelling JSON allows.
//
// A request is an instruction, so one that is not wholly understood is refused, with
// everything that is wrong with its form at once: a member its kind does not have is
// not passed over. The Rust sibling is `managed/request.rs` of the Rust runtime.

#ifndef SCE_CPP_TEST_MANAGED_REQUEST_H
#define SCE_CPP_TEST_MANAGED_REQUEST_H

#include <cstddef>
#include <limits>
#include <optional>
#include <set>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <variant>
#include <vector>

#include "saved/SavedJson.h"
#include "sce/forge/utf8.h"
#include "test/ModuleParameters.h"
#include "test/Refusal.h"
#include "test/Suite.h"
#include "test/Trace.h"
#include "test/TraceRefusal.h"
#include "test/managed/Frame.h"

namespace SCE::Test::Managed {

/// The most bytes of the frames of a run that may wait for the manager to read them
/// where its request does not say, 16 MiB (docs/adr/0247, D9).
inline constexpr std::size_t DEFAULT_BUFFER_BYTES = std::size_t{16} * 1024 * 1024;

/// What the suite asks a person for, and what `world` selects of it.
struct DescribeRequest {
    Features world;
};

/// Whether a run of each of `testCases` in `world` with `parameters` would be
/// refused.
struct CheckRequest {
    Features world;
    std::set<std::string> testCases;
    GivenValues parameters;
};

/// The run of one test case.
struct RunRequest {
    Features world;
    std::string testCase;
    GivenValues parameters;
    /// The trace to replay in place of the program's system adapter.
    std::optional<Trace> replay;
    /// The most bytes of frames that may wait for the manager.
    std::size_t bufferBytes = DEFAULT_BUFFER_BYTES;
};

/// What a manager asks of the program.
using Request = std::variant<DescribeRequest, CheckRequest, RunRequest>;

/// The first line of the input names no protocol the program speaks, so there is
/// none to answer in. The exception's text is why, for a person.
class NoProtocol : public std::runtime_error {
public:
    using std::runtime_error::runtime_error;
};

namespace detail {

/// What a member holds has not the form it is written in. The exception's text is
/// what the form takes.
class WrongForm : public std::runtime_error {
public:
    using std::runtime_error::runtime_error;
};

inline std::string name(const SCE::Saved::JsonValue &value) {
    if (!value.isString() || value.asString().empty()) {
        throw WrongForm("a name is a text, and not an empty one");
    }
    return value.asString();
}

/// The names of the list @p value.
inline std::set<std::string> names(const SCE::Saved::JsonValue &value) {
    const WrongForm refused("a list of names, each a text and each once");
    if (!value.isArray()) {
        throw refused;
    }
    std::set<std::string> named;
    for (const SCE::Saved::JsonValue &item : value.asArray()) {
        if (!item.isString() || item.asString().empty() || !named.insert(item.asString()).second) {
            throw refused;
        }
    }
    return named;
}

inline std::set<std::string> someNames(const SCE::Saved::JsonValue &value) {
    std::set<std::string> named = names(value);
    if (named.empty()) {
        throw WrongForm("at least one name");
    }
    return named;
}

/// The values the object @p value gives, by the names of their module parameters.
/// Whether each is one of its type is the suite's to judge (Suite::judgedFor()).
inline GivenValues parameters(const SCE::Saved::JsonValue &value) {
    const WrongForm refused("a value for each module parameter by its name, a text or a truth value, an integer being "
                            "the text of its digits");
    if (!value.isObject()) {
        throw refused;
    }
    const SCE::Saved::JsonObject &members = value.asObject();
    GivenValues given;
    for (std::size_t at = 0; at < members.size(); ++at) {
        const std::string &id = members.keys()[at];
        const SCE::Saved::JsonValue &held = members.valueAt(at);
        if (id.empty() || !(held.isString() || held.isBool())) {
            throw refused;
        }
        given.give(id, held);
    }
    return given;
}

inline Trace trace(const SCE::Saved::JsonValue &value) {
    try {
        return Trace::ofValue(value);
    } catch (const TraceRefusal &refused) {
        throw WrongForm(refused.reason());
    }
}

/// A count of bytes, at least 1. One past what the machine counts to is as good as
/// none.
inline std::size_t bytes(const SCE::Saved::JsonValue &value) {
    const WrongForm refused("a count of bytes is the text of its digits, at least 1");
    if (!value.isString() || value.asString().empty() || value.asString().front() == '0') {
        throw refused;
    }
    constexpr std::size_t most = std::numeric_limits<std::size_t>::max();
    std::size_t count = 0;
    for (const char digit : value.asString()) {
        if (digit < '0' || digit > '9') {
            throw refused;
        }
        const std::size_t units = static_cast<std::size_t>(digit - '0');
        count = count > (most - units) / 10 ? most : count * 10 + units;
    }
    return count;
}

/// The members of a request as they are read, one after another in the order its
/// kind has them, with what is wrong with each.
class Form {
public:
    /// The form of @p request, whose kind it names @p kind.
    Form(std::string kind, const SCE::Saved::JsonObject &request) : kind_(std::move(kind)), request_(request) {}

    /// What @p read makes of the member @p name; none where the request does not have
    /// it, or where it is refused.
    template <typename T> std::optional<T> optional(const char *name, T (*read)(const SCE::Saved::JsonValue &)) {
        known_.insert(name);
        const SCE::Saved::JsonValue *held = request_.get(name);
        if (held == nullptr) {
            return std::nullopt;
        }
        try {
            return read(*held);
        } catch (const WrongForm &refused) {
            refuse(name, RequestMisfit::WrongForm, refused.what());
            return std::nullopt;
        }
    }

    /// optional(), of a member the kind is not without.
    template <typename T> std::optional<T> required(const char *name, T (*read)(const SCE::Saved::JsonValue &)) {
        if (!request_.has(name)) {
            refuse(name, RequestMisfit::Missing, "a " + kind_ + " has a member '" + name + "'");
        }
        return optional(name, read);
    }

    /// Refuses the request with Refusals where anything of its form is wrong, a
    /// member nobody asked for among it. Every required member was read where this
    /// returns.
    void judge() {
        std::set<std::string> unknown(request_.keys().begin(), request_.keys().end());
        for (const std::string &name : known_) {
            unknown.erase(name);
        }
        for (const std::string &name : unknown) {
            refuse(name, RequestMisfit::Unknown, "a " + kind_ + " has no such member");
        }
        if (!refusals_.empty()) {
            throw Refusals(std::move(refusals_));
        }
    }

private:
    void refuse(const std::string &name, RequestMisfit misfit, std::string detail) {
        refusals_.push_back(Refusal{name, misfit, std::move(detail)});
    }

    std::string kind_;
    const SCE::Saved::JsonObject &request_;
    /// The members that were asked for.
    std::set<std::string> known_ = {"protocol", "request"};
    std::vector<Refusal> refusals_;
};

/// The object @p line holds, of a protocol the program speaks.
inline SCE::Saved::JsonObject ofProtocol(std::string_view line) {
    if (line.empty() || line.back() != '\n') {
        throw NoProtocol("the input ended before a request");
    }
    line.remove_suffix(1);
    if (!SCE::Forge::is_well_formed_utf8(line.data(), line.size())) {
        throw NoProtocol("the first line is not UTF-8");
    }
    SCE::Saved::JsonValue value;
    try {
        // The trace of a run stands in one container more than a trace alone.
        value = SCE::Saved::parseJsonAround(line, SCE::Test::detail::MESSAGE_WITHIN + 1);
    } catch (const SCE::Saved::JsonError &refused) {
        throw NoProtocol(std::string("the first line is ") + refused.what());
    }
    const SCE::Saved::JsonValue *protocol = value.isObject() ? value.asObject().get("protocol") : nullptr;
    if (protocol == nullptr || !protocol->isString()) {
        throw NoProtocol("the first line names no protocol, so it is no request");
    }
    if (protocol->asString() != TEST_RUN_PROTOCOL) {
        throw NoProtocol("the request is of the protocol '" + protocol->asString() + "', and this program speaks " +
                         TEST_RUN_PROTOCOL);
    }
    return std::move(value.asObject());
}

}  // namespace detail

/// The request @p line holds, the first line of the input up to its line feed and
/// that with it, or to the end of the input where that came first. Throws NoProtocol
/// where it is none of a protocol the program speaks, and Refusals where it has not
/// the form of its kind.
inline Request readRequest(std::string_view line) {
    const SCE::Saved::JsonObject request = detail::ofProtocol(line);
    const SCE::Saved::JsonValue *named = request.get("request");
    const std::string kind = named != nullptr && named->isString() ? named->asString() : std::string("request");
    detail::Form form(kind, request);
    if (kind == "describe") {
        std::optional<Features> world = form.required("world", detail::names);
        form.judge();
        return DescribeRequest{std::move(*world)};
    }
    if (kind == "check") {
        std::optional<Features> world = form.required("world", detail::names);
        std::optional<std::set<std::string>> testCases = form.required("test_cases", detail::someNames);
        std::optional<GivenValues> parameters = form.required("parameters", detail::parameters);
        form.judge();
        return CheckRequest{std::move(*world), std::move(*testCases), std::move(*parameters)};
    }
    if (kind == "run") {
        std::optional<Features> world = form.required("world", detail::names);
        std::optional<std::string> testCase = form.required("test_case", detail::name);
        std::optional<GivenValues> parameters = form.required("parameters", detail::parameters);
        std::optional<Trace> replay = form.optional("replay", detail::trace);
        const std::optional<std::size_t> bufferBytes = form.optional("buffer_bytes", detail::bytes);
        form.judge();
        return RunRequest{std::move(*world), std::move(*testCase), std::move(*parameters), std::move(replay),
                          bufferBytes.value_or(DEFAULT_BUFFER_BYTES)};
    }
    // What the others of its members are is the kind's to say.
    throw Refusals(std::vector<Refusal>{
        named == nullptr ? Refusal{"request", RequestMisfit::Missing, "a request says which it is"}
                         : Refusal{"request", RequestMisfit::WrongForm, "a request is a describe, a check or a run"}});
}

/// Whether @p line, a line after the request with its line feed, is a `stop`: the one
/// request that may follow another, and it holds nothing else.
inline bool isStop(std::string_view line) {
    if (!SCE::Forge::is_well_formed_utf8(line.data(), line.size())) {
        return false;
    }
    try {
        const SCE::Saved::JsonValue value = SCE::Saved::parseJson(line);
        if (!value.isObject() || value.asObject().size() != 1) {
            return false;
        }
        const SCE::Saved::JsonValue *kind = value.asObject().get("request");
        return kind != nullptr && kind->isString() && kind->asString() == "stop";
    } catch (const SCE::Saved::JsonError &) {
        return false;
    }
}

}  // namespace SCE::Test::Managed

#endif  // SCE_CPP_TEST_MANAGED_REQUEST_H
