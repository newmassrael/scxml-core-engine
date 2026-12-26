// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

#ifndef SCE_CPP_COMMON_FOREACH_VALIDATOR_H
#define SCE_CPP_COMMON_FOREACH_VALIDATOR_H
#include <stdexcept>
#include <string>

namespace SCE::Validation {

/**
 * @brief Validates foreach loop attributes according to §scxml-4.6 specification
 *
 * §scxml-4.6 Requirements:
 * - 'array' attribute is required and must not be empty
 * - 'item' attribute is required and must not be empty
 * - 'index' attribute is optional
 *
 * @param array The array expression to iterate over
 * @param item The variable name for each iteration item
 * @param errorMessage Output parameter for error description if validation fails
 * @return true if validation passes, false otherwise
 *
 * Platform Safety: Returns bool instead of throwing to ensure WASM pthread exception safety
 */
inline bool validateForeachAttributes(const std::string &array, const std::string &item, std::string &errorMessage) {
    // §scxml-4.6: array attribute is required
    if (array.empty()) {
        errorMessage = "Foreach array attribute is missing or empty";
        return false;
    }

    // §scxml-4.6: item attribute is required
    if (item.empty()) {
        errorMessage = "Foreach item attribute is missing or empty";
        return false;
    }

    return true;
}

}  // namespace SCE::Validation

#endif  // SCE_CPP_COMMON_FOREACH_VALIDATOR_H
