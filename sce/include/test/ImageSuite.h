// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// What a suite image gives the run of its test cases where the generated
// tables give a function (docs/adr/0242, D4): the selection of an execution and
// the reader of a trace's inputs, each over the image's data.

#ifndef SCE_CPP_TEST_IMAGE_SUITE_H
#define SCE_CPP_TEST_IMAGE_SUITE_H

#include <cstddef>
#include <memory>
#include <string>
#include <utility>
#include <vector>

#include "test/ImageMachine.h"
#include "test/Suite.h"
#include "test/Trace.h"

namespace SCE::Test::Image {

namespace detail {

inline bool selectedBy(const SuiteImage &image, const Selection &selection, const ::SCE::Test::Features &world) {
    if (selection.kind == 0) {
        return ::SCE::Test::enabled(world, image.suite->features.at(selection.feature).name);
    }
    // 1 is all of the parts, 2 any of them.
    const bool all = selection.kind == 1;
    for (const Selection &part : selection.parts) {
        if (selectedBy(image, part, world) != all) {
            return !all;
        }
    }
    return all;
}

}  // namespace detail

/// The selection of the execution `execute` of the suite of `image`, none where
/// it states none.
inline ::SCE::Test::Selection selectionOf(std::shared_ptr<const SuiteImage> image, std::size_t execute) {
    const auto &selection = image->suite.value().executes.at(execute).selection;
    if (!selection) {
        return nullptr;
    }
    return [image, chosen = *selection](const ::SCE::Test::Features &world) {
        return detail::selectedBy(*image, chosen, world);
    };
}

/// The reader of the inputs of a trace replayed for the configuration
/// `configuration` of `image` (docs/SCE_TTCN3_LANE.md section 10.2): the message
/// of the record type a system port takes, its value read from the canonical
/// form; TraceRefusal, naming why, otherwise.
inline ::SCE::Test::InputReader inputsOf(std::shared_ptr<const SuiteImage> image, std::size_t configuration) {
    static_cast<void>(image->configurations.at(configuration));
    return [image, configuration](const std::string &systemPort, const std::string &typeName,
                                  const ::SCE::Test::TracePayload &payload) -> ::SCE::Test::Crossing {
        std::vector<std::string> ports;
        for (const SystemPort &port : image->configurations[configuration].systemPorts) {
            ports.push_back(port.id);
            if (port.id != systemPort) {
                continue;
            }
            for (const PortMessage &input : port.inputs) {
                if (input.name == typeName) {
                    Datum value = fromCanonical(image->types, input.record, payload.valueOf(typeName), typeName);
                    return ::SCE::Test::Message{input.event, carried(image, input.record, std::move(value))};
                }
            }
        }
        throw ::SCE::Test::TraceRefusal::notAnInput(systemPort, typeName, ports);
    };
}

}  // namespace SCE::Test::Image

#endif  // SCE_CPP_TEST_IMAGE_SUITE_H
