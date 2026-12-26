// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// This file is part of SCE (SCXML Core Engine).
//
// Dual Licensed:
// 1. AGPL-3.0 + Linking Exception: Free for unmodified use (see LICENSE-EXCEPTION.md)
// 2. Commercial: For modifications (contact newmassrael@gmail.com)
//
// Commercial License:
//   Pricing: contact newmassrael@gmail.com
//   Contact: https://github.com/newmassrael
//
// Full terms: https://github.com/newmassrael/scxml-core-engine/blob/main/LICENSE

#ifndef SCE_CPP_COMMON_ASSIGN_HELPER_H
#define SCE_CPP_COMMON_ASSIGN_HELPER_H

#include <string>

namespace SCE {

/**
 * @brief Single Source of Truth for assignment location validation (§scxml-5.3, 5.4)
 *
 * Read by the Interpreter engine, which meets a location when the machine runs.
 * The code generator decides the same question when the machine is built, from
 * the location literal (`read_only_location`, sce-build filters::READ_ONLY_LOCATIONS,
 * which keeps the same four system variables), so generated code calls neither
 * function.
 *
 * §scxml-5.3: "If the location expression does not denote a valid location in the
 * data model... the processor must place the error 'error.execution' in the internal
 * event queue."
 *
 * §scxml-5.4: "If the location expression does not denote a valid location in the
 * data model... the SCXML Processor must place the error 'error.execution' on the
 * internal event queue."
 */
class AssignHelper {
public:
    /**
     * @brief Validates assignment location per §scxml-5.3 / §scxml-5.4 and B.2
     *
     * @param location The location attribute value from <assign> element
     * @return true if location is valid and writable, false if invalid or read-only
     *
     * §scxml-B-2: System variables (_sessionid, _event, _name, _ioprocessors)
     * are read-only and cannot be assigned to. Attempting to assign triggers error.execution.
     *
     * Usage:
     * ```cpp
     * // Interpreter engine (ActionExecutorImpl.cpp)
     * if (!AssignHelper::isValidLocation(location)) {
     *     eventRaiser_->raiseEvent("error.execution", "Invalid or read-only location");
     *     return false;
     * }
     * ```
     */
    static bool isValidLocation(const std::string &location) {
        // §scxml-5.3 / §scxml-5.4: Empty location is invalid
        if (location.empty()) {
            return false;
        }

        // §scxml-B-2: System variables are read-only (cannot be assigned)
        if (location == "_sessionid" || location == "_event" || location == "_name" || location == "_ioprocessors") {
            return false;
        }

        return true;
    }

    /**
     * @brief Returns error message for invalid location (§scxml-5.3 / §scxml-5.4, B.2)
     *
     * @param location The location attribute value from <assign> element
     * @return Descriptive error message for empty location or system variable violation
     */
    static std::string getInvalidLocationErrorMessage(const std::string &location) {
        if (location.empty()) {
            return "Assignment location cannot be empty";
        }
        if (location == "_sessionid" || location == "_event" || location == "_name" || location == "_ioprocessors") {
            return "Cannot assign to read-only system variable: " + location;
        }
        return "Invalid assignment location: " + location;
    }
};

}  // namespace SCE

#endif  // SCE_CPP_COMMON_ASSIGN_HELPER_H
