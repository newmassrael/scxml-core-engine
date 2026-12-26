// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// W3C SCXML 3.10: what a `<history>` could have recorded, which a saved state
// read back is held to before a machine is stood on it.
//
// A deep history records atomic states. Whether a state has child states is
// asked of what a policy answers of ONE state (`isCompoundState`,
// `isParallelState`, and a `<parallel>`'s regions), since no policy is asked
// for a list of a state's children (docs/adr/0086, section 16.12).

#include "core/ConfigurationHelper.h"
#include "core/StatePolicyConcepts.h"
#include "gtest/gtest.h"

#include <cstdint>
#include <optional>
#include <vector>

namespace SCE {
namespace {

// run (compound)
//   idle
//   work > { near, far }
//   board (parallel)
//     left  > { leftOn, leftOff }
//     right > { rightOn }
//   bare (a <parallel> that declares no region)
enum class S : std::uint8_t { Run, Idle, Work, Near, Far, Board, Left, LeftOn, LeftOff, Right, RightOn, Bare };

/// What a policy written by hand answers, and not a list more.
struct Policy {
    using State = S;

    static constexpr bool HAS_PARALLEL_STATES = true;

    static std::optional<State> getParent(State s) {
        switch (s) {
        case S::Run:
            return std::nullopt;
        case S::Idle:
        case S::Work:
        case S::Board:
        case S::Bare:
            return S::Run;
        case S::Near:
        case S::Far:
            return S::Work;
        case S::Left:
        case S::Right:
            return S::Board;
        case S::LeftOn:
        case S::LeftOff:
            return S::Left;
        case S::RightOn:
            return S::Right;
        }
        return std::nullopt;
    }

    static bool isCompoundState(State s) {
        return s == S::Run || s == S::Work || s == S::Left || s == S::Right;
    }

    static bool isParallelState(State s) {
        return s == S::Board || s == S::Bare;
    }

    static bool isFinalState(State) {
        return false;
    }

    static int getDocumentOrder(State s) {
        return static_cast<int>(s);
    }

    static std::vector<State> getParallelRegions(State s) {
        if (s == S::Board) {
            return {S::Left, S::Right};
        }
        return {};
    }
};

static_assert(Core::ParallelStatePolicyTrait<Policy>::value,
              "a policy that answers its regions as a vector, and no list besides, is a parallel state policy");

using Core::ConfigurationRejection;
using Core::HistoryRejectionKind;

Core::HistoryRejection<S> deep(const std::vector<S> &recorded) {
    return Core::validateHistory<Policy>(S::Run, true, recorded);
}

Core::HistoryRejection<S> shallow(const std::vector<S> &recorded) {
    return Core::validateHistory<Policy>(S::Run, false, recorded);
}

}  // namespace

TEST(ValidateHistory, ADeepHistoryRecordsAtomicStates) {
    EXPECT_EQ(deep({S::Idle}).kind, HistoryRejectionKind::Accepted);
    EXPECT_EQ(deep({S::Near}).kind, HistoryRejectionKind::Accepted);
    EXPECT_EQ(deep({S::LeftOff, S::RightOn}).kind, HistoryRejectionKind::Accepted) << "one atomic state of each region";
}

TEST(ValidateHistory, AStateWithChildStatesIsNoneADeepHistoryRecords) {
    const Core::HistoryRejection<S> compound = deep({S::Work});
    EXPECT_EQ(compound.kind, HistoryRejectionKind::NotAtomic) << "a compound state has child states";
    EXPECT_EQ(compound.state, std::optional<S>(S::Work));

    const Core::HistoryRejection<S> parallel = deep({S::Board});
    EXPECT_EQ(parallel.kind, HistoryRejectionKind::NotAtomic) << "a <parallel>'s regions are its child states";
    EXPECT_EQ(parallel.state, std::optional<S>(S::Board));
}

TEST(ValidateHistory, AParallelWithNoRegionHasNoChildStates) {
    EXPECT_EQ(deep({S::Bare}).kind, HistoryRejectionKind::Accepted);
}

TEST(ValidateHistory, WhatItRecordedIsPartOfAConfiguration) {
    const Core::HistoryRejection<S> missing = deep({S::LeftOn});
    EXPECT_EQ(missing.kind, HistoryRejectionKind::Arity);
    EXPECT_EQ(missing.arity, ConfigurationRejection::ParallelRegionMissing);

    const Core::HistoryRejection<S> two = deep({S::Near, S::Far});
    EXPECT_EQ(two.kind, HistoryRejectionKind::Arity);
    EXPECT_EQ(two.arity, ConfigurationRejection::CompoundChildCount);
}

TEST(ValidateHistory, AShallowHistoryRecordsAChildOfItsParent) {
    EXPECT_EQ(shallow({S::Work}).kind, HistoryRejectionKind::Accepted);
    EXPECT_EQ(shallow({S::Near}).kind, HistoryRejectionKind::NotAChild);
}

}  // namespace SCE
