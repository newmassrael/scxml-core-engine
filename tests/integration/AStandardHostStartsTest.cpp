// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// What the C++ reference host records of a start (docs/adr/0193, D6; docs/adr/0183, D8): each field the
// standard library marks `sce:sensitivity="secret"` in a request (`stdlib/host/*_request.scxml`) as
// `sce-secret`, and every other field as given, through the one table `SECRET_FIELDS`, which is the
// library's marks and no more, as the Rust host's `SECRET_FIELDS` is
// (`each_field_a_request_marks_secret_is_recorded_as_sce_secret`). The scenario of static_host_cose
// holds a derivation's start to it through the host, in a build with the COSE feature. And how the host
// answers the start a restore makes again of an exchange (docs/adr/0150, D6).

#include "host/StandardHost.h"

#include <gtest/gtest.h>

#include <cstdint>
#include <filesystem>
#include <fstream>
#include <nlohmann/json.hpp>
#include <optional>
#include <set>
#include <string>
#include <utility>
#include <vector>

namespace {

namespace host = SCE::StandardHost;

using json = nlohmann::json;

using Mark = std::pair<std::string, std::string>;

/// Answers every exchange `200` and keeps the method of each request it was given, in order.
struct Kept : host::Transport {
    std::vector<std::string> sent;

    host::Exchange exchange(const host::HttpRequest &request) override {
        sent.push_back(request.method);
        return {host::Exchange::Kind::Response, {200, {}, "done"}};
    }
};

/// An exchange's request of `method` to `url`, with a body.
host::Params exchangeOf(const std::string &method, const std::string &url = "https://api.example.com/items") {
    return {{"method", method}, {"url", url}, {"headers", "Content-Type: text/plain"}, {"body", "one"}};
}

/// The record a completion carries, read back.
json recordOf(const std::optional<host::Outcome> &outcome) {
    EXPECT_TRUE(outcome && outcome->kind == host::Outcome::Kind::Done);
    return outcome && outcome->kind == host::Outcome::Kind::Done ? json::parse(outcome->data) : json::object();
}

/// Every field a request of the standard library marks secret, as its operation and its name: the
/// operation is `sce-host-` and the record's name before `_request`, each `_` written `-`.
std::set<Mark> libraryMarks() {
    std::set<Mark> marks;
    const std::filesystem::path library = std::filesystem::path(SCE_PROJECT_ROOT) / "stdlib" / "host";
    for (const auto &entry : std::filesystem::directory_iterator(library)) {
        const std::string stem = entry.path().stem().string();
        const std::string suffix = "_request";
        if (entry.path().extension() != ".scxml" || stem.size() <= suffix.size() ||
            stem.compare(stem.size() - suffix.size(), suffix.size(), suffix) != 0) {
            continue;
        }
        std::string operation = "sce-host-" + stem.substr(0, stem.size() - suffix.size());
        for (char &c : operation) {
            if (c == '_') {
                c = '-';
            }
        }
        std::ifstream in(entry.path());
        std::string line;
        while (std::getline(in, line)) {
            const std::string open = "<data id=\"";
            const auto at = line.find(open);
            if (at == std::string::npos || line.find("sce:sensitivity=\"secret\"") == std::string::npos) {
                continue;
            }
            const auto from = at + open.size();
            marks.emplace(operation, line.substr(from, line.find('"', from) - from));
        }
    }
    return marks;
}

}  // namespace

TEST(AStandardHostStarts, TheTableOfSecretFieldsIsTheLibrarysMarks) {
    const std::set<Mark> library = libraryMarks();
    ASSERT_FALSE(library.empty()) << "the library marks no field: the read is broken, not the library";
    std::set<Mark> table;
    for (const host::SecretField &secret : host::SECRET_FIELDS) {
        table.emplace(secret.operation, secret.field);
    }
    EXPECT_EQ(table, library) << "a field the library marks secret is a field every host records as sce-secret";
}

TEST(AStandardHostStarts, AStartRecordsEachMarkedFieldAsTheMarkerAndEveryOtherAsGiven) {
    for (const auto &[operation, field] : libraryMarks()) {
        const host::Params given = {{field, "given"}, {"other", "given"}};
        const host::Params recorded = host::recordedParams(operation, given);
        EXPECT_EQ(recorded.at(field), "sce-secret") << operation << " " << field;
        EXPECT_EQ(recorded.at("other"), "given") << operation << ": a field no request marks";
        EXPECT_EQ(host::recordedParams("sce-host-kv-put", {{field, "given"}}).at(field), "given")
            << "a field of the name in a request that does not mark it";
    }
}

/// docs/adr/0150, D6: a `POST` or a `PATCH` started again by a restore may follow one the server applied,
/// so it is not sent a second time and completes `outcome_unknown` with every other field at its zero; a
/// refusal is judged first, as for any start.
TEST(AStandardHostStarts, APostOrAPatchStartedAgainByARestoreIsNotSentAgain) {
    host::ScriptedClock clock;
    Kept transport;
    host::ReferenceHost reference(clock, transport);
    std::uint64_t number = 0;
    for (const std::string method : {"POST", "PATCH"}) {
        const host::Invocation started{"session", "fetch", ++number};
        const json sent = recordOf(reference.start("sce-host-http-fetch", started, exchangeOf(method)));
        EXPECT_EQ(sent.value("status", -1), 200) << method;
        EXPECT_EQ(sent.value("error", "?"), "") << method;
        const json again = recordOf(reference.restart("sce-host-http-fetch", started, exchangeOf(method)));
        EXPECT_EQ(again.value("error", "?"), "outcome_unknown") << method;
        EXPECT_EQ(again.value("status", -1), 0) << method;
        EXPECT_EQ(again.value("headers", "?"), "") << method;
        EXPECT_EQ(again.value("body", "?"), "") << method;
    }
    const auto refused = reference.restart("sce-host-http-fetch", host::Invocation{"session", "fetch", ++number},
                                           exchangeOf("POST", "ftp://api.example.com/items"));
    ASSERT_TRUE(refused.has_value());
    EXPECT_EQ(refused->kind, host::Outcome::Kind::Refuse);
    EXPECT_EQ(transport.sent, (std::vector<std::string>{"POST", "PATCH"})) << "each sent once, by its first start";
    EXPECT_EQ(reference.takeStarts().size(), 5u) << "every start is recorded";
}

/// docs/adr/0150, D6: a request of an idempotent method (RFC 9110 section 9.2.2) started again by a restore
/// is sent again, as its first start sent it.
TEST(AStandardHostStarts, ARequestOfAnIdempotentMethodStartedAgainByARestoreIsSentAgain) {
    for (const std::string method : {"GET", "HEAD", "PUT", "DELETE", "OPTIONS"}) {
        host::ScriptedClock clock;
        Kept transport;
        host::ReferenceHost reference(clock, transport);
        const json again = recordOf(
            reference.restart("sce-host-http-fetch", host::Invocation{"session", "fetch", 1}, exchangeOf(method)));
        EXPECT_EQ(again.value("status", -1), 200) << method;
        EXPECT_EQ(again.value("error", "?"), "") << method;
        EXPECT_EQ(transport.sent, std::vector<std::string>{method});
    }
}
