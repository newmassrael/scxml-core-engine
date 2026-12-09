// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Consumer probe for one C++ target that links SCE::sce_base, which carries
// the Forge C++ runtime, and SCE::forge_runtime_c, the C forge runtime, through
// find_package(SCE COMPONENTS base forge_runtime_c). A C++ unit that includes a
// generated C11 header includes the C runtime's headers beside the C++
// runtime's: the C runtime's are named sce/c/forge/*.h and the C++ runtime's
// sce/forge/*.h, so each include below reads the header of its own runtime
// whatever the order of the include paths (docs/adr/0111, order step 4). The
// program checks the same addition and the same absent value in both.

#include <cstdint>
#include <cstdio>
#include <optional>

#include <sce/forge/algorithm.h>
#include <sce/forge/optional.h>

#include <sce/c/forge/algorithm.h>
#include <sce/c/forge/bytes.h>
#include <sce/c/forge/optional.h>

int main() {
    SCE::Forge::AlgorithmFailure cpp_failure;
    const std::int64_t cpp_sum = SCE::Forge::Checked::add<std::int64_t>(cpp_failure, 40, 2);

    sce_forge_algorithm_failure_t c_failure{};
    const std::int64_t c_sum = sce_forge_checked_add_i64(&c_failure, 40, 2);

    const std::optional<std::int64_t> cpp_absent;
    const sce_optional_int64_t c_absent = sce_optional_int64_none();
    const sce_optional_int64_t c_present = sce_optional_int64_some(c_sum);

    const sce_forge_bytes_view_t empty{nullptr, 0};

    if (cpp_failure.failed() || c_failure.failed || cpp_sum != 42 || c_sum != 42 || cpp_absent.has_value() ||
        c_absent.present || !c_present.present || c_present.value != 42 || empty.len != 0) {
        std::fprintf(stderr, "probe_mixed: the two forge runtimes disagree\n");
        return 1;
    }
    return 0;
}
