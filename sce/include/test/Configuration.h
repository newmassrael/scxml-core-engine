// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A `test-configuration` as the runtime reads it (docs/SCE_TEST_PROFILE.md
// §11.6): the component types, the connections and the system ports of the
// test cases that run in it.

#ifndef SCE_CPP_TEST_CONFIGURATION_H
#define SCE_CPP_TEST_CONFIGURATION_H

#include <cstdint>
#include <map>
#include <string>
#include <tuple>
#include <utility>
#include <vector>

#include "test/SystemPort.h"

namespace SCE::Test {

/// The name of the MTC in a configuration; no PTC takes it (§11.6).
inline constexpr const char *MTC_NAME = "mtc";

/// A component port named in a configuration: the component's name (`mtc` or a
/// PTC's id) and the port's id.
struct Endpoint {
    std::string component;
    std::string port;

    friend bool operator<(const Endpoint &a, const Endpoint &b) {
        return std::tie(a.component, a.port) < std::tie(b.component, b.port);
    }

    friend bool operator==(const Endpoint &a, const Endpoint &b) {
        return a.component == b.component && a.port == b.port;
    }
};

/**
 * @brief A `test-configuration` as the run reads it (§11.6)
 *
 * Generated from the configuration document. Each port takes part in one
 * connection or one mapping (§2.2), which the build has checked.
 */
struct Configuration {
    /// The MTC's component type.
    std::string mtcType;
    /// Each PTC's name and its component type.
    std::map<std::string, std::string> ptcTypes;
    /// The port ids each component type declares.
    std::map<std::string, std::vector<std::string>> portsOfType;
    /// The timer ids each component type declares.
    std::map<std::string, std::vector<std::string>> timersOfType;
    /// The queue capacity of each port of a component type that states one;
    /// every other port holds DEFAULT_PORT_CAPACITY (docs/adr/0242, D8).
    std::map<std::string, std::map<std::string, std::uint32_t>> capacitiesOfType;
    /// The `<sce:connect>` pairs (-4 §9.10).
    std::vector<std::pair<Endpoint, Endpoint>> connections;
    /// The `<sce:map>` entries: a component port and its system port (-4 §9.32).
    std::vector<std::pair<Endpoint, std::string>> mappings;
    /// The system ports, in the order the document declares them, as what makes a
    /// system adapter is told of them (TestBed::ports).
    std::vector<SystemPort> systemPorts;
};

}  // namespace SCE::Test

#endif  // SCE_CPP_TEST_CONFIGURATION_H
