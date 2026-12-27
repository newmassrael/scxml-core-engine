// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The frames of the protocol of a test manager (docs/adr/0247, D3): what the
// program of a suite writes for it,
// `schemas/sce-test-run-frame.v1.schema.json`, each a JSON object on a line of its
// own, in the JSON Canonicalization Scheme, with an integer as the text of its
// digits. The Rust sibling is `managed/frame.rs` of the Rust runtime.

#ifndef SCE_CPP_TEST_MANAGED_FRAME_H
#define SCE_CPP_TEST_MANAGED_FRAME_H

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <optional>
#include <string>
#include <utility>
#include <variant>
#include <vector>

#include "common/SourceDigest.h"
#include "saved/SavedJson.h"
#include "sce/forge/utf8.h"
#include "test/Clock.h"
#include "test/Failure.h"
#include "test/ModuleParameters.h"
#include "test/Port.h"
#include "test/Refusal.h"
#include "test/Suite.h"
#include "test/TestCaseRun.h"
#include "test/TestLog.h"
#include "test/Trace.h"
#include "test/Verdict.h"

namespace SCE::Test::Managed {

/// The name of the protocol a request and the frames of its answer are of.
inline constexpr const char *TEST_RUN_PROTOCOL = "sce-test-run.v1";

/// The stability status of the frames' wire schema, pinned to the schema file's own
/// `x-sce-schema-status` by the tests of this header. `SCE_WIRE_CONTRACTS.md`
/// requires one commit to move both, and the Rust runtime's
/// `TEST_RUN_FRAME_SCHEMA_STATUS` with them.
inline constexpr const char *TEST_RUN_FRAME_SCHEMA_STATUS = "pre-release";

/// The stability status of the requests' wire schema, pinned as
/// TEST_RUN_FRAME_SCHEMA_STATUS is.
inline constexpr const char *TEST_RUN_REQUEST_SCHEMA_STATUS = "pre-release";

/// The runtime a frame says it was written by, as the generator names it.
inline constexpr const char *TEST_RUN_BACKEND = "cpp";

/// How many frames of each kind the manager is given, and how many it is not.
struct Counts {
    std::uint64_t records = 0;
    std::uint64_t crossings = 0;
    std::uint64_t unsent = 0;
    /// Those of any kind the run made and that are not written.
    std::uint64_t lost = 0;

    bool operator==(const Counts &other) const {
        return records == other.records && crossings == other.crossings && unsent == other.unsent && lost == other.lost;
    }
};

/// Which way a message crossed the system adapter.
enum class Direction : std::uint8_t {
    /// The run took it.
    Input,
    /// The adapter took it.
    Output
};

namespace Frame {

using SCE::Saved::JsonArray;
using SCE::Saved::JsonObject;
using SCE::Saved::JsonValue;

namespace detail {

/// @p text where it is well-formed UTF-8, and otherwise with U+FFFD in the place of
/// each byte that is part of no character. A frame is JSON, whose text is UTF-8, and
/// the words of a failure are whatever its adapter was given by a system call.
inline std::string words(const std::string &text) {
    if (SCE::Forge::is_well_formed_utf8(text.data(), text.size())) {
        return text;
    }
    std::string written;
    std::size_t at = 0;
    while (at < text.size()) {
        // No character is longer than four bytes, and none is the beginning of
        // another.
        std::size_t length = 1;
        const std::size_t most = std::min<std::size_t>(4, text.size() - at);
        while (length <= most && !SCE::Forge::is_well_formed_utf8(text.data() + at, length)) {
            ++length;
        }
        if (length > most) {
            written += "\xEF\xBF\xBD";
            ++at;
        } else {
            written.append(text, at, length);
            at += length;
        }
    }
    return written;
}

/// The names of @p names, a container of texts.
template <typename Names> JsonValue namesOf(const Names &names) {
    JsonArray written;
    for (const std::string &name : names) {
        written.emplace_back(name);
    }
    return JsonValue(std::move(written));
}

/// The frame of the kind @p kind with @p members.
inline JsonValue frame(const char *kind, JsonObject members) {
    members.set("kind", kind);
    return JsonValue(std::move(members));
}

/// The `end` with the outcome @p outcome and @p members.
inline JsonValue end(const char *outcome, JsonObject members) {
    members.set("outcome", outcome);
    return frame("end", std::move(members));
}

/// The counts every `end` of a run states.
inline JsonObject told(const Counts &counts) {
    JsonObject members;
    members.set("records", std::to_string(counts.records));
    members.set("crossings", std::to_string(counts.crossings));
    return members;
}

/// The type of a module parameter, by what a value of it is filled in by: its bound
/// in bytes, or the values an enum has.
struct TypeOf {
    JsonObject operator()(ParameterType::Bool) const {
        return based("bool");
    }

    JsonObject operator()(ParameterType::Integer type) const {
        return based(nameOf(type));
    }

    JsonObject operator()(const ParameterType::Text &type) const {
        return bounded("string", type.bound);
    }

    JsonObject operator()(const ParameterType::Bytes &type) const {
        return bounded("bytes", type.bound);
    }

    JsonObject operator()(const ParameterType::Enum &type) const {
        JsonObject members = based("enum");
        members.set("name", type.name);
        members.set("variants", namesOf(type.variants));
        return members;
    }

private:
    static JsonObject based(const char *base) {
        JsonObject members;
        members.set("base", base);
        return members;
    }

    static JsonObject bounded(const char *base, std::size_t bound) {
        JsonObject members = based(base);
        members.set("bound", std::to_string(bound));
        return members;
    }
};

inline JsonValue feature(const Feature &feature) {
    JsonObject members;
    members.set("name", feature.name);
    members.set("requires", namesOf(feature.required));
    return JsonValue(std::move(members));
}

inline JsonValue moduleParameter(const ModuleParameter &parameter) {
    JsonObject members;
    members.set("name", parameter.id);
    members.set("type", std::visit(TypeOf{}, parameter.parameterType));
    members.set("secret", parameter.secret);
    if (parameter.defaultValue) {
        members.set("default", *parameter.defaultValue);
    }
    if (parameter.description) {
        members.set("description", *parameter.description);
    }
    return JsonValue(std::move(members));
}

inline JsonValue testCase(const Execute &execute, const Features &world) {
    const TestCase &testCase = execute.testCase;
    JsonObject members;
    members.set("name", testCase.name);
    members.set("selected", execute.isSelected(world));
    members.set("module_parameters", namesOf(testCase.componentValues()));
    members.set("test_bed_values", namesOf(testCase.testBedValues()));
    if (testCase.description) {
        members.set("description", *testCase.description);
    }
    if (execute.guard) {
        members.set("guard_us", std::to_string(*execute.guard));
    }
    return JsonValue(std::move(members));
}

}  // namespace detail

/// The line @p frame is written as, its line feed with it. Throws
/// SCE::Saved::JsonError where a value of a message in it has no canonical text,
/// which no canonical value is without (test/Canonical.h).
inline std::string line(const JsonValue &frame) {
    return SCE::Saved::writeCanonical(frame) + "\n";
}

/// `hello`: who the program is and what it speaks. @p sourceHash is the digest of
/// the documents the unit of @p suite was generated from.
inline JsonValue hello(const Suite &suite, const std::string &sourceHash) {
    JsonObject said;
    said.set("name", suite.name);
    said.set("source_hash", sourceHash);
    if (suite.version) {
        said.set("version", *suite.version);
    }
    JsonObject members;
    members.set("protocols", JsonArray{JsonValue(TEST_RUN_PROTOCOL)});
    members.set("suite", std::move(said));
    members.set("backend", TEST_RUN_BACKEND);
    members.set("generator", sourceDigest());
    return detail::frame("hello", std::move(members));
}

/// `suite`: what the suite asks a person for, and what @p world selects of it.
inline JsonValue suite(const Suite &suite, const Features &world) {
    JsonArray features;
    for (const Feature &feature : suite.features) {
        features.push_back(detail::feature(feature));
    }
    JsonArray parameters;
    for (const ModuleParameter &parameter : suite.moduleParameters) {
        parameters.push_back(detail::moduleParameter(parameter));
    }
    JsonArray testCases;
    for (const Execute *execute : suite.testCases(world)) {
        testCases.push_back(detail::testCase(*execute, world));
    }
    JsonObject members;
    members.set("features", std::move(features));
    members.set("module_parameters", std::move(parameters));
    members.set("test_cases", std::move(testCases));
    return detail::frame("suite", std::move(members));
}

/// `started`: the clock @p clock of the run of @p testCase stands at 0.
inline JsonValue started(const std::string &testCase, const Clock &clock) {
    JsonObject members;
    members.set("test_case", testCase);
    if (clock.utcUs()) {
        members.set("clock", "real");
        members.set("utc_us", std::to_string(*clock.utcUs()));
    } else {
        members.set("clock", "virtual");
    }
    return detail::frame("started", std::move(members));
}

/// `record`: a record of the test log.
inline JsonValue record(const TestLogRecord &record) {
    JsonObject members;
    members.set("record", record.toValue());
    return detail::frame("record", std::move(members));
}

/// `crossing`: a message that crossed the system adapter.
inline JsonValue crossing(Direction direction, const TraceMessage &message) {
    JsonObject members;
    members.set("direction", direction == Direction::Input ? "input" : "output");
    members.set("crossing", message.toValue());
    return detail::frame("crossing", std::move(members));
}

/// `unsent`: a message the system adapter did not take, in the place of its
/// `crossing`.
inline JsonValue unsent(const TraceMessage &message) {
    JsonObject members;
    members.set("unsent", message.toValue());
    return detail::frame("unsent", std::move(members));
}

/// The `end` of a `describe` that was answered.
inline JsonValue described() {
    return detail::end("described", JsonObject());
}

/// The `end` of a `check` that found nothing to refuse.
inline JsonValue accepted() {
    return detail::end("accepted", JsonObject());
}

/// The `end` of a request that is refused, with each of @p refusals.
inline JsonValue refused(const Refusals &refusals) {
    JsonArray written;
    for (const Refusal &refusal : refusals.all()) {
        JsonObject members;
        members.set("subject", subjectOf(refusal.misfit));
        members.set("name", refusal.name);
        members.set("reason", reasonOf(refusal.misfit));
        members.set("detail", refusal.detail);
        written.emplace_back(std::move(members));
    }
    JsonObject members;
    members.set("refusals", std::move(written));
    return detail::end("refused", std::move(members));
}

/// The `end` of a run whose test case ended, as @p result says.
inline JsonValue verdict(const TestCaseResult &result, const Counts &counts) {
    JsonObject members = detail::told(counts);
    members.set("verdict", verdictName(result.verdict));
    if (result.error) {
        JsonObject error;
        error.set("cause", nameOf(result.error->cause));
        error.set("detail", detail::words(result.error->text()));
        members.set("error", std::move(error));
    }
    return detail::end("verdict", std::move(members));
}

/// The `end` of a run the test system failed in, at @p at where its test case had
/// started.
inline JsonValue failed(const RunFailure &failure, const std::optional<Instant> &at, const Counts &counts) {
    const char *failureClass = nameOf(failure.failureClass);
    JsonObject stated;
    stated.set("class", failureClass);
    // The words are the adapter's, which is asked for some and may give none; a
    // frame without any is none of the protocol.
    stated.set("detail", failure.detail.empty() ? std::string(failureClass) : detail::words(failure.detail));
    if (failure.systemPort && !failure.systemPort->empty()) {
        stated.set("system_port", detail::words(*failure.systemPort));
    }
    JsonObject members = detail::told(counts);
    members.set("failure", std::move(stated));
    members.set("unsent", std::to_string(counts.unsent));
    members.set("lost", std::to_string(counts.lost));
    if (at) {
        members.set("at", std::to_string(*at));
    }
    return detail::end("failed", std::move(members));
}

/// The `end` of a run that was stopped, as @p by says, at @p at where its test case
/// had started.
inline JsonValue stopped(const char *by, const std::optional<Instant> &at, const Counts &counts) {
    JsonObject members = detail::told(counts);
    members.set("by", by);
    members.set("lost", std::to_string(counts.lost));
    if (at) {
        members.set("at", std::to_string(*at));
    }
    return detail::end("stopped", std::move(members));
}

}  // namespace Frame

}  // namespace SCE::Test::Managed

#endif  // SCE_CPP_TEST_MANAGED_FRAME_H
