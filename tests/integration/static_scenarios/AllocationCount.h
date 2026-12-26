// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// How many allocations a machine makes once it is built (docs/adr/0236, D6 item 4): the
// calls of the global `operator new` made inside the calls the replay makes into the
// machine it drives. What the replay and a machine's host do is theirs and not counted, so
// a host that writes down what it was asked for says so where the machine calls it.
//
// The operators are replaced only in a build configured with SCE_COUNT_ALLOCATIONS, which
// the gate `cpp-rule-set` configures. In any other the counts stand at zero and are written
// nowhere.

#pragma once

#include <string>

namespace SCE::Tests::StaticScenario {

/// Whose work the allocations of this thread are.
enum class Side { Machine, Host };

/// The allocations of this thread are `side`'s while one stands, and whose they were before
/// once it is gone.
class AllocationsOf {
public:
    explicit AllocationsOf(Side side) noexcept;
    ~AllocationsOf();

    AllocationsOf(const AllocationsOf &) = delete;
    AllocationsOf(AllocationsOf &&) = delete;
    AllocationsOf &operator=(const AllocationsOf &) = delete;
    AllocationsOf &operator=(AllocationsOf &&) = delete;

private:
    Side before_;
};

/// Write how many allocations the machine made since this was last called, as the step `step`
/// of `scenario`, to the file the environment names (SCE_ALLOCATION_REPORT): a line of the
/// scenario, the step and the count, separated by tabs. Where it names none, the count is
/// dropped. A run that asks for the report of a build that counts nothing fails, since every
/// count it wrote would be zero.
void reportAllocations(const std::string &scenario, const std::string &step);

}  // namespace SCE::Tests::StaticScenario
