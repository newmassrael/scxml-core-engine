// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The recorded runs of the C++ lane under docs/formal/traces, which
// `sce-codegen formal traces` judges a behaviour of the document's model
// (docs/adr/0115, D4 and D8; docs/adr/0156, D17): what holds a run the lane's
// trace port was told to the recorded one, byte for byte, or records it again.
// The runs of the W3C documents (RunTraceRecording.h) and of the sce-static
// scenarios (tests/integration/ARunOfAScenarioIsABehaviourOfItsModelTest.cpp)
// are held by it alike.

#pragma once

#include "core/TracePort.h"

#include <cstdlib>
#include <fstream>
#include <gtest/gtest.h>
#include <iterator>
#include <string>

#ifndef SCE_FORMAL_TRACES_DIR
#error "SCE_FORMAL_TRACES_DIR names docs/formal/traces; the build defines it"
#endif

namespace SCE::Tests::RunTraceRecording {

/// Hold `trace` to the recorded run of `model` by this lane
/// (`docs/formal/traces/<model>.cpp.json`), or record it again when
/// `UPDATE_EXPECT` is set. `recordWith` is the `ctest -R` pattern of the
/// programs that record it, named when the recorded run cannot be read.
inline void holdsToTheRecordedRun(const std::string &model, const ::SCE::Core::RunTrace &trace,
                                  const std::string &recordWith) {
    const std::string text = trace.toJson();
    const std::string path = std::string(SCE_FORMAL_TRACES_DIR) + "/" + model + ".cpp.json";
    if (std::getenv("UPDATE_EXPECT") != nullptr) {
        std::ofstream out(path, std::ios::binary | std::ios::trunc);
        out << text;
        out.close();
        ASSERT_TRUE(out.good()) << path << " was not written whole";
        return;
    }
    std::ifstream in(path, std::ios::binary);
    ASSERT_TRUE(in.is_open()) << path << " cannot be read: record it with 'UPDATE_EXPECT=1 ctest -R " << recordWith
                              << "'";
    const std::string recorded((std::istreambuf_iterator<char>(in)), std::istreambuf_iterator<char>());
    EXPECT_EQ(recorded, text) << "the run of " << model
                              << " is not the recorded one that 'sce-codegen formal traces' judges";
}

}  // namespace SCE::Tests::RunTraceRecording
