// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// What crosses the system adapter (docs/adr/0102, section 2.2;
// docs/SCE_TEST_PROFILE.md §12.2).
//
// As TRI places it (ES 201 873-5, `triSend` and `triEnqueueMsg`), a message of a
// codec type crosses the system adapter encoded, in both directions. A message
// of an event schema has no codec of SCE's and crosses as its value.

#ifndef SCE_CPP_TEST_CROSSING_H
#define SCE_CPP_TEST_CROSSING_H

#include <cstdint>
#include <string>
#include <variant>
#include <vector>

#include "test/Port.h"

namespace SCE::Test {

/// A message as the octets it is on the wire, named by its type.
struct EncodedMessage {
    /// The name of the codec type, as the test log names it.
    std::string typeName;
    /// The octets.
    std::vector<std::uint8_t> octets;
};

/// One message across the system adapter: the value of a message of an event
/// schema, or the octets of a message of a codec type.
///
/// An adapter reads a value by the C++ type the configuration's unit names for
/// the message type, and hands one over by the unit's maker (see
/// PortMessage).
using Crossing = std::variant<Message, EncodedMessage>;

/// The name of the type of the message @p crossing carries, as the test log
/// names it.
inline const std::string &typeNameOf(const Crossing &crossing) {
    struct Name {
        const std::string &operator()(const Message &message) const {
            return message.value.typeName();
        }

        const std::string &operator()(const EncodedMessage &message) const {
            return message.typeName;
        }
    };

    return std::visit(Name{}, crossing);
}

}  // namespace SCE::Test

#endif  // SCE_CPP_TEST_CROSSING_H
