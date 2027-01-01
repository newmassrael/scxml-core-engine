// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A text a generated policy holds only once it has one (docs/adr/0256, amendment
// of 2027-01-01). A policy holds the fields of the event being dealt with and the
// ids its parent gave it, and a machine that has dealt with no event holds none
// of them: building the policy constructs no string. Once held, a text stays
// where it is, so clearing it keeps its capacity for the next one.

#ifndef SCE_CPP_CORE_HELD_TEXT_H
#define SCE_CPP_CORE_HELD_TEXT_H

#include <optional>
#include <string>

namespace SCE::Core {

class HeldText {
public:
    HeldText &operator=(const std::string &value) & {
        held_ = value;
        return *this;
    }

    HeldText &operator=(std::string &&value) & {
        if (!held_.has_value()) {
            held_.emplace();
        }
        held_->swap(value);
        return *this;
    }

    void clear() noexcept {
        if (held_.has_value()) {
            held_->clear();
        }
    }

    [[nodiscard]] bool empty() const noexcept {
        return !held_.has_value() || held_->empty();
    }

    /// The text, empty where none was held yet.
    [[nodiscard]] const std::string &text() const & noexcept {
        return held_.has_value() ? *held_ : held_.emplace();
    }

    const std::string &text() const && = delete;

private:
    // Mutable so that reading a text that was never written can answer a
    // reference to an empty one without a shared object to refer to.
    mutable std::optional<std::string> held_;
};

}  // namespace SCE::Core

#endif  // SCE_CPP_CORE_HELD_TEXT_H
