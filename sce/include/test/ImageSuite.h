// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// What the run of a suite image's test cases reads, which the generated tables
// otherwise give (docs/adr/0242, D4): the suite, its test cases and their
// configurations, the selection of an execution and the reader of a trace's
// inputs, each over the image's data. A host that names the C++ type of a
// record (ImageHost.h) has its messages as it has them from a generated unit.

#ifndef SCE_CPP_TEST_IMAGE_SUITE_H
#define SCE_CPP_TEST_IMAGE_SUITE_H

#include <cstddef>
#include <cstdint>
#include <map>
#include <memory>
#include <optional>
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

/// The type `number` of a module parameter as the run judges a value of it.
inline ::SCE::Test::ModuleParameterType parameterTypeOf(const std::vector<Type> &types, std::uint32_t number) {
    namespace Parameter = ::SCE::Test::ParameterType;
    const Type &held = types.at(number);
    switch (held.kind) {
    case TypeKind::Bool:
        return Parameter::Bool{};
    case TypeKind::Int:
        switch (held.integer.bits) {
        case 8U:
            return held.integer.isSigned ? Parameter::Integer::Int8 : Parameter::Integer::Uint8;
        case 16U:
            return held.integer.isSigned ? Parameter::Integer::Int16 : Parameter::Integer::Uint16;
        case 32U:
            return held.integer.isSigned ? Parameter::Integer::Int32 : Parameter::Integer::Uint32;
        case 64U:
            return held.integer.isSigned ? Parameter::Integer::Int64 : Parameter::Integer::Uint64;
        default:
            break;
        }
        break;
    case TypeKind::Text:
        return Parameter::Text{held.max};
    case TypeKind::Bytes:
        return Parameter::Bytes{held.max};
    case TypeKind::Enum: {
        Parameter::Enum out{held.name, {}};
        for (const Variant &variant : held.variants) {
            out.variants.push_back(variant.name);
        }
        return out;
    }
    case TypeKind::Float:
    case TypeKind::Record:
    case TypeKind::Union:
    case TypeKind::Optional:
    case TypeKind::List:
        break;
    }
    throw ImageError("a module or map parameter of a type that has none");
}

/// Refuses a value a document writes that is not of the form its type takes.
inline void expectValue(const Value &value, ValueKind kind) {
    if (value.kind != kind) {
        throw ImageError("a value that is not of its parameter's type");
    }
}

/// A value a document writes, in the canonical form of its type
/// (docs/SCE_TEST_PROFILE.md §12.5), as a default is held.
inline SCE::Saved::JsonValue canonicalOf(const std::vector<Type> &types, std::uint32_t number, const Value &value) {
    const Type &held = types.at(number);
    switch (held.kind) {
    case TypeKind::Bool:
        expectValue(value, ValueKind::Bool);
        return ::SCE::Test::Canonical::boolean(value.flag);
    case TypeKind::Int:
        expectValue(value, ValueKind::Integer);
        return integerText(value.number.low, held.integer.isSigned);
    case TypeKind::Text:
        expectValue(value, ValueKind::Text);
        return ::SCE::Test::Canonical::text(value.text);
    case TypeKind::Bytes:
        expectValue(value, ValueKind::Bytes);
        return ::SCE::Test::Canonical::bytes(value.octets);
    case TypeKind::Enum:
        expectValue(value, ValueKind::Variant);
        return ::SCE::Test::Canonical::text(value.text);
    case TypeKind::Float:
    case TypeKind::Record:
    case TypeKind::Union:
    case TypeKind::Optional:
    case TypeKind::List:
        break;
    }
    throw ImageError("a module or map parameter of a type that has none");
}

/// A value a document writes, as a run holds a module parameter's (the saved
/// form): what a map hands the system adapter.
inline SCE::Saved::JsonValue savedOf(const std::vector<Type> &types, std::uint32_t number, const Value &value) {
    namespace Saved = SCE::Saved;
    const Type &held = types.at(number);
    const std::uint64_t bits = value.number.low;
    switch (held.kind) {
    case TypeKind::Bool:
        expectValue(value, ValueKind::Bool);
        return Saved::savedWriteBool(value.flag);
    case TypeKind::Int: {
        expectValue(value, ValueKind::Integer);
        const bool isSigned = held.integer.isSigned;
        switch (held.integer.bits) {
        case 8U:
            return isSigned ? Saved::savedWriteInt8(static_cast<std::int8_t>(bits))
                            : Saved::savedWriteUint8(static_cast<std::uint8_t>(bits));
        case 16U:
            return isSigned ? Saved::savedWriteInt16(static_cast<std::int16_t>(bits))
                            : Saved::savedWriteUint16(static_cast<std::uint16_t>(bits));
        case 32U:
            return isSigned ? Saved::savedWriteInt32(static_cast<std::int32_t>(bits))
                            : Saved::savedWriteUint32(static_cast<std::uint32_t>(bits));
        case 64U:
            return isSigned ? Saved::savedWriteInt64(static_cast<std::int64_t>(bits)) : Saved::savedWriteUint64(bits);
        default:
            break;
        }
        break;
    }
    case TypeKind::Text:
        expectValue(value, ValueKind::Text);
        return Saved::savedWriteString(value.text);
    case TypeKind::Bytes:
        expectValue(value, ValueKind::Bytes);
        return Saved::savedWriteBytes(value.octets);
    case TypeKind::Enum:
        expectValue(value, ValueKind::Variant);
        return Saved::JsonValue(value.text);
    case TypeKind::Float:
    case TypeKind::Record:
    case TypeKind::Union:
    case TypeKind::Optional:
    case TypeKind::List:
        break;
    }
    throw ImageError("a module or map parameter of a type that has none");
}

/// A value a message of a record no host names crosses as.
inline bool holdsCarried(const ::SCE::Test::MessageValue &held) {
    return held.as<Carried>() != nullptr;
}

/// The message types of one list of a system port, each with the C++ type its
/// values are of.
inline std::vector<::SCE::Test::PortMessage> portMessages(const std::vector<PortMessage> &messages,
                                                          const HostRecords &hosts) {
    std::vector<::SCE::Test::PortMessage> out;
    for (const PortMessage &message : messages) {
        const auto host = hosts.find(message.name);
        out.push_back(
            ::SCE::Test::PortMessage{message.name, false, host == hosts.end() ? &holdsCarried : host->second.holds});
    }
    return out;
}

}  // namespace detail

/// The configuration `configuration` of `image` as the run reads it, the system
/// ports of a record a host names said with its C++ type.
inline ::SCE::Test::Configuration configurationOf(const SuiteImage &image, std::size_t configuration,
                                                  const HostRecords &hosts = {}) {
    const Configuration &from = image.configurations.at(configuration);
    const auto typeName = [&image, &from](std::uint32_t type) -> const std::string & {
        return image.components.at(from.componentTypes.at(type).component).name;
    };
    ::SCE::Test::Configuration out;
    out.mtcType = typeName(from.mtc);
    for (const auto &ptc : from.ptcs) {
        out.ptcTypes.emplace(ptc.first, typeName(ptc.second));
    }
    for (std::size_t i = 0U; i < from.componentTypes.size(); ++i) {
        const ComponentType &type = from.componentTypes[i];
        const std::string &name = typeName(static_cast<std::uint32_t>(i));
        if (!type.ports.empty()) {
            out.portsOfType.emplace(name, type.ports);
        }
        if (!type.timers.empty()) {
            out.timersOfType.emplace(name, type.timers);
        }
        if (!type.capacities.empty()) {
            out.capacitiesOfType.emplace(
                name, std::map<std::string, std::uint32_t>(type.capacities.begin(), type.capacities.end()));
        }
    }
    for (const auto &[a, b] : from.connections) {
        out.connections.push_back({{a.component, a.port}, {b.component, b.port}});
    }
    for (const auto &[port, systemPort] : from.mappings) {
        out.mappings.push_back({{port.component, port.port}, systemPort});
    }
    for (const SystemPort &port : from.systemPorts) {
        // A codec type is generated for no C++ suite, so no image read here
        // says its messages cross as octets.
        if (port.octetsIn.has_value() || port.octetsOut.has_value()) {
            throw ImageError("a system port of a codec type, which this runtime does not run");
        }
        std::vector<::SCE::Test::MapParam> params;
        for (const MapParameter &parameter : port.parameters) {
            if (parameter.moduleParameter) {
                params.push_back({parameter.name, ::SCE::Test::FromModuleParameter{*parameter.moduleParameter}});
            } else if (parameter.value) {
                params.push_back({parameter.name, ::SCE::Test::FixedValue{
                                                      detail::savedOf(image.types, parameter.type, *parameter.value)}});
            } else {
                throw ImageError("a map parameter given no value");
            }
        }
        out.systemPorts.push_back(::SCE::Test::SystemPort{port.id, detail::portMessages(port.inputs, hosts),
                                                          detail::portMessages(port.outputs, hosts),
                                                          std::move(params)});
    }
    return out;
}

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
/// form, the host's where `bound` names the record; TraceRefusal, naming why,
/// otherwise.
inline ::SCE::Test::InputReader inputsOf(std::shared_ptr<const SuiteImage> image, std::size_t configuration,
                                         std::shared_ptr<const BoundRecords> bound = nullptr) {
    static_cast<void>(image->configurations.at(configuration));
    return [image, configuration, bound](const std::string &systemPort, const std::string &typeName,
                                         const ::SCE::Test::TracePayload &payload) -> ::SCE::Test::Crossing {
        std::vector<std::string> ports;
        for (const SystemPort &port : image->configurations[configuration].systemPorts) {
            ports.push_back(port.id);
            if (port.id != systemPort) {
                continue;
            }
            for (const PortMessage &input : port.inputs) {
                if (input.name == typeName) {
                    if (bound != nullptr) {
                        const auto host = bound->find(typeName);
                        if (host != bound->end()) {
                            return ::SCE::Test::Message{input.event, host->second.host.make(payload.valueOf(typeName))};
                        }
                    }
                    Datum value = fromCanonical(image->types, input.record, payload.valueOf(typeName), typeName);
                    return ::SCE::Test::Message{input.event, carried(image, input.record, std::move(value))};
                }
            }
        }
        throw ::SCE::Test::TraceRefusal::notAnInput(systemPort, typeName, ports);
    };
}

/// The test case `testCase` of `image` as the runner reads it, with the records
/// a host names for its configuration.
inline ::SCE::Test::TestCase testCaseOf(std::shared_ptr<const SuiteImage> image, std::size_t testCase,
                                        const HostRecords &hosts = {}) {
    const TestCase &from = image->testCases.at(testCase);
    const std::size_t configuration = from.configuration;
    const std::shared_ptr<const BoundRecords> bound = bindRecords(*image, configuration, hosts);
    return ::SCE::Test::TestCase{from.name,
                                 configurationOf(*image, configuration, hosts),
                                 machines(image, bound),
                                 image->configurations.at(configuration).moduleParameters,
                                 inputsOf(image, configuration, bound),
                                 from.description};
}

/// The suite of `image` as the runner reads it (SCE::Test::runSuite), with the
/// records a host names for each configuration, by the configuration's name.
inline ::SCE::Test::Suite suiteOf(std::shared_ptr<const SuiteImage> image,
                                  const std::map<std::string, HostRecords> &hosts = {}) {
    if (!image->suite) {
        throw ImageError("it holds no suite");
    }
    const Suite &from = *image->suite;
    ::SCE::Test::Suite out;
    out.name = from.name;
    out.version = from.version;
    if (!image->documents.empty()) {
        out.sourceHash = image->documents;
    }
    for (const Feature &feature : from.features) {
        out.features.push_back({feature.name, feature.requiredFeatures});
    }
    for (const ModuleParameter &parameter : from.parameters) {
        std::optional<SCE::Saved::JsonValue> defaultValue;
        if (parameter.defaultValue) {
            defaultValue = detail::canonicalOf(image->types, parameter.type, *parameter.defaultValue);
        }
        out.moduleParameters.push_back(
            ::SCE::Test::ModuleParameter{parameter.id, detail::parameterTypeOf(image->types, parameter.type),
                                         std::move(defaultValue), parameter.description, parameter.secret});
    }
    for (std::size_t i = 0U; i < from.executes.size(); ++i) {
        const Execute &execute = from.executes[i];
        const TestCase &testCase = image->testCases.at(execute.testCase);
        const auto named = hosts.find(image->configurations.at(testCase.configuration).name);
        out.executes.push_back(::SCE::Test::Execute{
            testCaseOf(image, execute.testCase, named == hosts.end() ? HostRecords{} : named->second), execute.guard,
            selectionOf(image, i), execute.maxRounds});
    }
    return out;
}

}  // namespace SCE::Test::Image

#endif  // SCE_CPP_TEST_IMAGE_SUITE_H
