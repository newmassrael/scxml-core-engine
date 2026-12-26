// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The data a delivery carried, as a step of a run trace says it (docs/adr/0156, D17): the
// one part of the trace port that reads and writes JSON. A generated machine includes it
// under its own `<NAME>_TRACE_PORT`, where its policy answers `traceEventData`
// (core/TracePort.h), so a machine whose trace port is off includes no JSON model
// (docs/adr/0236, D3).

#ifndef SCE_CPP_CORE_TRACE_DATA_H
#define SCE_CPP_CORE_TRACE_DATA_H

#include "saved/SavedJson.h"

#include <optional>
#include <string>

namespace SCE::Core {

/// The data a delivery carried, `data`, as a step says it (docs/adr/0156, D17):
/// the JSON value its text is, written again as one compact value with each
/// number in the spelling it came in, or none for a delivery that carried
/// nothing. A text that is no JSON is said as the string it is, a text, which the
/// judge holds to the type the model gives the event's data, one value
/// (docs/adr/0156, the amendment of 2026-12-09): the step says what came, and
/// does not guess at what was meant.
inline std::optional<std::string> saidData(const std::string &data) {
    if (data.empty()) {
        return std::nullopt;
    }
    try {
        return ::SCE::Saved::writeJson(::SCE::Saved::parseJson(data));
    } catch (const ::SCE::Saved::JsonError &) {
        return ::SCE::Saved::writeJson(::SCE::Saved::JsonValue(data));
    }
}

}  // namespace SCE::Core

#endif  // SCE_CPP_CORE_TRACE_DATA_H
