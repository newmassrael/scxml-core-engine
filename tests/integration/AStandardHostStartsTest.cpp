// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// What the C++ reference host records of a start (docs/adr/0193, D6; docs/adr/0183, D8): each field the
// standard library marks `sce:sensitivity="secret"` in a request (`stdlib/host/*_request.scxml`) as
// `sce-secret`, and every other field as given, through the one table `SECRET_FIELDS`, which is the
// library's marks and no more, as the Rust host's `SECRET_FIELDS` is
// (`each_field_a_request_marks_secret_is_recorded_as_sce_secret`). The scenario of static_host_cose
// holds a derivation's start to it through the host, in a build with the COSE feature.

#include "host/StandardHost.h"

#include <gtest/gtest.h>

#include <filesystem>
#include <fstream>
#include <set>
#include <string>
#include <utility>

namespace {

namespace host = SCE::StandardHost;

using Mark = std::pair<std::string, std::string>;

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
