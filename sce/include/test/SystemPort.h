// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The system ports of a test configuration as a generated unit says them
// (docs/SCE_TEST_PROFILE.md §11.3, §11.6; docs/adr/0247, D6 and D12): the
// message types that cross each, and what the `<sce:map>` of it hands the system
// adapter. The runner makes a TestBedPort of each, for what makes the adapter
// (sce/include/test/SystemAdapter.h).

#ifndef SCE_CPP_TEST_SYSTEM_PORT_H
#define SCE_CPP_TEST_SYSTEM_PORT_H

#include <string>
#include <utility>
#include <variant>
#include <vector>

#include "test/ModuleParameters.h"
#include "test/Port.h"

namespace SCE::Test {

/**
 * @brief A message type on a list of a system port
 *
 * The configuration's unit names the C++ type of the values of each message type
 * that crosses as its value, `<Type>Value`, and makes the message of one an
 * adapter hands over, `message<Type>()`. A value of another C++ type under the
 * type's name would match no template and be no message of the test case; the
 * run refuses it, naming the type, by holds.
 */
struct PortMessage {
    /// The name of the type, as a Crossing, the test log and a trace give it.
    std::string typeName;
    /// Whether a message of it crosses the system adapter as its octets, as one
    /// of a codec type does, or as its value, as one of an event schema does
    /// (docs/adr/0102, section 2.2).
    bool asOctets = false;
    /// Whether a value is of the C++ type the components read a message of the
    /// type as; none of a type whose messages cross as their octets.
    bool (*holds)(const MessageValue &) = nullptr;

    /// The type @p typeName, whose messages cross as their values, each a `V`.
    template <typename V> static PortMessage value(std::string typeName) {
        return PortMessage{std::move(typeName), false,
                           [](const MessageValue &held) { return held.as<V>() != nullptr; }};
    }
};

/// What the document fixes a map parameter at: the saved form of a value of the
/// parameter's type, as a module parameter's is held.
struct FixedValue {
    ModuleParameterValue value;
};

/// The module parameter of the suite a map parameter has its value from.
struct FromModuleParameter {
    std::string id;
};

/// One `<sce:map-param>` (§11.6): what a map gives one parameter the type of its
/// system port declares.
struct MapParam {
    /// The parameter's name, the port type's.
    std::string name;
    /// Where its value is from.
    std::variant<FixedValue, FromModuleParameter> given;
};

/**
 * @brief A `<sce:system-port>` of a configuration (§11.6), with what its adapter
 *        is told of it
 *
 * The component port it is mapped to is the one Configuration::mappings holds.
 */
struct SystemPort {
    /// The port's id.
    std::string id;
    /// The message types an input on it may have: the `in` list of its type.
    std::vector<PortMessage> inputs;
    /// The message types the test case may send on it: the `out` list.
    std::vector<PortMessage> outputs;
    /// What its map gives each parameter its type declares.
    std::vector<MapParam> mapParams;

    /// The module parameters its map reads, by id, in the map's order.
    std::vector<std::string> moduleParameters() const {
        std::vector<std::string> ids;
        for (const MapParam &param : mapParams) {
            if (const auto *from = std::get_if<FromModuleParameter>(&param.given)) {
                ids.push_back(from->id);
            }
        }
        return ids;
    }

    /// What its map hands over, by the names the port type declares, a value of a
    /// module parameter the one @p parameters holds. A module parameter with none
    /// there is left out, which is none of a run that was judged
    /// (Suite::judged()).
    ModuleParameters values(const ModuleParameters &parameters) const {
        ModuleParameters handed;
        for (const MapParam &param : mapParams) {
            if (const auto *fixed = std::get_if<FixedValue>(&param.given)) {
                handed.set(param.name, fixed->value);
            } else if (const auto *from = std::get_if<FromModuleParameter>(&param.given);
                       from != nullptr && parameters.has(from->id)) {
                handed.set(param.name, parameters.of(from->id));
            }
        }
        return handed;
    }
};

}  // namespace SCE::Test

#endif  // SCE_CPP_TEST_SYSTEM_PORT_H
