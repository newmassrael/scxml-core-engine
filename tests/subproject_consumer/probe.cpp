// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The program of a project that builds SCE as a subproject (CMakeLists.txt
// beside it). It links the reference host's COSE operations (SCE::host_cose),
// the Forge C++ runtime (SCE::sce_forge_runtime) and sce_base, and runs a
// machine sce_add_state_machine() generated in the project's own directory, so
// it builds only if SCE configured, generated and compiled as a subproject, and
// it passes only if each of the three answers as it does in SCE's own build.

#include "subproject_probe_sm.h"

#include <cstdint>
#include <cstdio>
#include <string>

#include <sce/forge/algorithm.h>

#include "host/SodiumCoseCrypto.h"

namespace {

bool refuse(const char *why) {
    std::fprintf(stderr, "sce_subproject_probe: %s\n", why);
    return false;
}

// SHA-256 of "abc", the first example of FIPS 180-4 (its appendix B.1).
bool coseAnswers() {
    using SCE::StandardHost::Cose::Bytes;
    SCE::StandardHost::SodiumCoseCrypto crypto;
    if (!crypto.ready()) {
        return refuse("libsodium did not start");
    }
    const Bytes abc{'a', 'b', 'c'};
    const Bytes expected{0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea, 0x41, 0x41, 0x40,
                         0xde, 0x5d, 0xae, 0x22, 0x23, 0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17,
                         0x7a, 0x9c, 0xb4, 0x10, 0xff, 0x61, 0xf2, 0x00, 0x15, 0xad};
    const auto digest = crypto.sha256(abc);
    if (!digest || *digest != expected) {
        return refuse("the SHA-256 of \"abc\" is not the one FIPS 180-4 gives");
    }
    return true;
}

// 250 + 3 fits a uint8; 253 + 3 does not, and the checked addition refuses it.
bool forgeAnswers() {
    SCE::Forge::AlgorithmFailure failure;
    const std::uint8_t sum = SCE::Forge::Checked::add<std::uint8_t>(failure, 250, 3);
    if (failure.failed() || sum != 253) {
        return refuse("the checked addition did not make 253 of 250 + 3");
    }
    static_cast<void>(SCE::Forge::Checked::add<std::uint8_t>(failure, sum, 3));
    if (!failure.failed() || failure.error() != SCE::Forge::AlgorithmError::Overflow) {
        return refuse("the checked addition did not refuse 253 + 3 as an overflow");
    }
    return true;
}

// The generated machine reaches `done` only when `up` made `level` 253.
bool machineAnswers() {
    using Machine = SCE::Generated::subproject_probe::subproject_probe;
    Machine machine;
    static_cast<void>(machine.initialize());
    machine.step();
    machine.raiseExternal(std::string("up"));
    machine.step();
    machine.raiseExternal(std::string("check"));
    machine.step();
    if (!machine.isInFinalState()) {
        return refuse("the generated machine did not reach `done`");
    }
    return true;
}

}  // namespace

int main() {
    bool answered = coseAnswers();
    answered = forgeAnswers() && answered;
    answered = machineAnswers() && answered;
    if (!answered) {
        return 1;
    }
    std::puts("sce_subproject_probe: SCE configured, built and ran as a subproject");
    return 0;
}
