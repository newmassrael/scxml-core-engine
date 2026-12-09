// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// One C++ translation unit that includes the C11 lane's headers beside the C++
// forge runtime's and the C++ the generator writes (docs/adr/0111, order step 4;
// docs/adr/0170, the amendment of 2026-12-09). A C++ program that calls a C
// library generated in the C11 lane includes its headers, and each of them
// includes the C forge runtime. What the two lanes once met on, each held apart
// here by the compiler:
//
// - Include paths. The C forge runtime's headers are sce/c/forge/*.h and the C++
//   runtime's sce/forge/*.h; ten names were the same in both (algorithm, cbor,
//   codec, content_line, optional, queue, queue_segmented, text_template and the
//   two broadcast logs), so the order of the include paths chose the header.
// - Include guards. The C runtime's are SCE_C_FORGE_<NAME>_H and a generated C11
//   header's SCE_C_GENERATED_<NAME>_H; the C++ runtime's are #pragma once or
//   SCE_FORGE_<NAME>_H, and so is a generated C++ header's. One document
//   generated in both lanes (error_reason.h) gave both headers one guard, and
//   the second included was read as empty.
// - Macros both lanes define. SCE_QUEUE_SCQ_SPINS, SCE_TRACE_PORT and
//   SCE_INBOX_PORT are each defined under #ifndef with one default, one knob for
//   both; SCE_DOCUMENT_DIGEST_<NAME> has one value for one document.
// - Names. The C++ runtime is in SCE::Forge and generated C++ in
//   SCE::Generated::<Name>; the C lane's names are global and prefixed.
//
// It is compiled as C++20: a seam's initial state is a designated initializer,
// which C++ reads from C++20. The Bazel consumer smoke compiles and runs the
// same unit (//seam:both_forge_runtimes_probe of tests/bazel_consumer/seam).

#include <sce/forge/algorithm.h>
#include <sce/forge/broadcast_log.h>
#include <sce/forge/broadcast_log_narrow.h>
#include <sce/forge/cbor.h>
#include <sce/forge/codec.h>
#include <sce/forge/content_line.h>
#include <sce/forge/optional.h>
#include <sce/forge/queue.h>
#include <sce/forge/queue_segmented.h>
#include <sce/forge/text_template.h>

#include "generated/error_reason.h"

#include <sce/c/forge/algorithm.h>
#include <sce/c/forge/broadcast_log.h>
#include <sce/c/forge/broadcast_log_narrow.h>
#include <sce/c/forge/bytes.h>
#include <sce/c/forge/cbor.h>
#include <sce/c/forge/codec.h>
#include <sce/c/forge/content_line.h>
#include <sce/c/forge/limits.h>
#include <sce/c/forge/list_view.h>
#include <sce/c/forge/map.h>
#include <sce/c/forge/optional.h>
#include <sce/c/forge/queue.h>
#include <sce/c/forge/queue_segmented.h>
#include <sce/c/forge/text_template.h>
#include <sce/c/forge/wire.h>
#include <sce/generated/error_reason.h>
#include <sce/number_text.h>
#include <sce/payload_reading.h>
#include <sce/types.h>

#include <seams/generated/link_tx.h>
#include <seams/generated/tx_outcome.h>

#include <cstdint>
#include <cstdio>
#include <cstring>
#include <optional>

// The enumeration one document generates in both lanes: each header gives its
// own type, and both give its values the numbers the document states.
static_assert(static_cast<int>(SCE::Generated::ErrorReason::ErrorReason::ExpressionFailed) ==
                  static_cast<int>(ERROR_REASON_EXPRESSION_FAILED),
              "the two lanes number one document's enumeration alike");

int main() {
    int failures = 0;
    const auto check = [&failures](bool held, const char *what) {
        if (!held) {
            std::fprintf(stderr, "FAIL: %s\n", what);
            ++failures;
        }
    };

    // One overflow, refused by each runtime's checked addition.
    SCE::Forge::AlgorithmFailure cpp_failure;
    (void)SCE::Forge::Checked::add<std::int64_t>(cpp_failure, INT64_MAX, 1);
    sce_forge_algorithm_failure_t c_failure{};
    (void)sce_forge_checked_add_i64(&c_failure, INT64_MAX, 1);
    check(cpp_failure.failed(), "the C++ runtime refuses an overflow");
    check(c_failure.failed, "the C runtime refuses an overflow");

    // An absent value of each runtime's optional type.
    const std::optional<std::int64_t> cpp_absent;
    const sce_optional_int64_t c_absent = sce_optional_int64_none();
    check(!cpp_absent.has_value() && !c_absent.present, "an absent value is absent in both");

    // One value of the enumeration, named alike by both lanes' headers.
    const ErrorReason_t c_reason = ERROR_REASON_EXPRESSION_FAILED;
    check(std::strcmp(error_reason_declared_name(c_reason),
                      SCE::Generated::ErrorReason::declared_name(
                          SCE::Generated::ErrorReason::ErrorReason::ExpressionFailed)) == 0,
          "both lanes name one value of one enumeration alike");

    // A seam's C11 header, whose byte strings are the C forge runtime's.
    check(link_tx_initial_state().open, "a seam's initial state is the one its document states");
    const TxOutcome_t outcome = TX_OUTCOME_OK;
    check(outcome == TX_OUTCOME_OK, "a seam's enumeration reads in C++");

    if (failures == 0) {
        std::printf("c11 headers beside the C++ forge runtime: ok\n");
    }
    return failures == 0 ? 0 : 1;
}
