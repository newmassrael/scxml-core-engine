// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// What a host that names the C++ type of a record gives the run of a suite image
// (docs/adr/0247, D6): the messages of its system ports cross its adapter as
// values of that type, as a generated unit gives them, and the components of the
// image hold them in the image's form. A record no host names crosses as the
// image's own value.

#ifndef SCE_CPP_TEST_IMAGE_HOST_H
#define SCE_CPP_TEST_IMAGE_HOST_H

#include <cstddef>
#include <cstdint>
#include <functional>
#include <map>
#include <memory>
#include <string>
#include <utility>

#include "saved/SavedJson.h"
#include "test/Image.h"
#include "test/Port.h"

namespace SCE::Test::Image {

/// How the messages of one record cross a host's system adapter.
struct HostRecord {
    /// The message whose value is what the canonical form writes
    /// (docs/SCE_TEST_PROFILE.md §12.5); TraceRefusal, naming why, where it is
    /// none.
    std::function<::SCE::Test::MessageValue(const SCE::Saved::JsonValue &)> make;
    /// Whether a value is of the record's C++ type.
    bool (*holds)(const ::SCE::Test::MessageValue &) = nullptr;
};

/// The records a host names for the system ports of one configuration, by their
/// names in the test log.
using HostRecords = std::map<std::string, HostRecord>;

/// The record `typeName` of the C++ type `V`, read from its canonical form by
/// `read` and written in it by `write`.
template <typename V>
HostRecord hostRecord(std::string typeName, V (*read)(const SCE::Saved::JsonValue &),
                      typename ::SCE::Test::detail::Undeduced<::SCE::Test::CanonicalWriter<V>>::type write) {
    return HostRecord{[typeName = std::move(typeName), read, write](const SCE::Saved::JsonValue &value) {
                          return ::SCE::Test::messageValue(read(value), typeName, write);
                      },
                      [](const ::SCE::Test::MessageValue &held) { return held.as<V>() != nullptr; }};
}

/// A host's record resolved to the image's type of it.
struct BoundRecord {
    /// The number of the record's type in the image.
    std::uint32_t record = 0;
    HostRecord host;
};

/// The records a host names, resolved against one configuration of an image.
using BoundRecords = std::map<std::string, BoundRecord>;

/// The records of `hosts` that the system ports of the configuration
/// `configuration` of `image` carry, each with the image's type of it. A name
/// no system port carries binds nothing; ImageError where two records its
/// system ports carry have one name.
inline std::shared_ptr<const BoundRecords> bindRecords(const SuiteImage &image, std::size_t configuration,
                                                       const HostRecords &hosts) {
    auto bound = std::make_shared<BoundRecords>();
    for (const SystemPort &port : image.configurations.at(configuration).systemPorts) {
        for (const auto *messages : {&port.inputs, &port.outputs}) {
            for (const PortMessage &message : *messages) {
                const auto host = hosts.find(message.name);
                if (host == hosts.end()) {
                    continue;
                }
                const auto [at, added] = bound->emplace(message.name, BoundRecord{message.record, host->second});
                if (!added && (at->second.record != message.record)) {
                    throw ImageError("two records its system ports carry have the name '" + message.name + "'");
                }
            }
        }
    }
    return bound;
}

}  // namespace SCE::Test::Image

#endif  // SCE_CPP_TEST_IMAGE_HOST_H
