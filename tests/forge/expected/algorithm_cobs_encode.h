// SCE-MAP: algorithm_cobs_encode:46 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: free function in `namespace SCE::Generated::<Name>`. No
// STL containers, no exceptions. `bytes` lowers to `SCE::Forge::Span<const
// std::uint8_t>` (RFC §synth-5-J-5 emitter table, docs/adr/0059).

#ifndef SCE_FORGE_ALGORITHM_COBS_ENCODE_H
#define SCE_FORGE_ALGORITHM_COBS_ENCODE_H

#include <cstddef>
#include <cstdint>
#include <sce/forge/span.h>
#include <sce/forge/algorithm.h>
#include <sce/forge/bounded.h>
namespace SCE::Generated::AlgorithmCobsEncode {

inline SCE::Forge::AlgorithmResult<::SCE::Forge::OwnedBytes<32, ::SCE::Forge::Inline>> algorithm_cobs_encode(SCE::Forge::Span<const std::uint8_t> data) {
    // SCE_FORGE.md §3.4.1: each checked operation records a failure here, and
    // the statement around it returns it before the next statement runs.
    SCE::Forge::AlgorithmFailure sce_failure_;
    uint32_t n = static_cast<std::uint32_t>(data.size());
    if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<::SCE::Forge::OwnedBytes<32, ::SCE::Forge::Inline>>::failure(sce_failure_.error());
    ::SCE::Forge::OwnedBytes<32, ::SCE::Forge::Inline> out{};
    if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<::SCE::Forge::OwnedBytes<32, ::SCE::Forge::Inline>>::failure(sce_failure_.error());
    uint32_t p = 0U;
    if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<::SCE::Forge::OwnedBytes<32, ::SCE::Forge::Inline>>::failure(sce_failure_.error());
    bool done = false;
    if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<::SCE::Forge::OwnedBytes<32, ::SCE::Forge::Inline>>::failure(sce_failure_.error());
    while (true) {
        const bool sce_cond1_ = done == false;
        if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<::SCE::Forge::OwnedBytes<32, ::SCE::Forge::Inline>>::failure(sce_failure_.error());
        if (!sce_cond1_) break;
        uint32_t q = p;
        if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<::SCE::Forge::OwnedBytes<32, ::SCE::Forge::Inline>>::failure(sce_failure_.error());
        uint16_t run = 0U;
        if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<::SCE::Forge::OwnedBytes<32, ::SCE::Forge::Inline>>::failure(sce_failure_.error());
        while (true) {
            const bool sce_cond2_ = ((q < n) && (static_cast<std::uint32_t>(run) < 254U)) && (static_cast<std::uint32_t>(data[q]) != 0U);
            if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<::SCE::Forge::OwnedBytes<32, ::SCE::Forge::Inline>>::failure(sce_failure_.error());
            if (!sce_cond2_) break;
            q = q + 1U;
            if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<::SCE::Forge::OwnedBytes<32, ::SCE::Forge::Inline>>::failure(sce_failure_.error());
            run = static_cast<std::uint16_t>(static_cast<std::uint32_t>(run) + 1U);
            if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<::SCE::Forge::OwnedBytes<32, ::SCE::Forge::Inline>>::failure(sce_failure_.error());
        }
        uint8_t code = static_cast<std::uint8_t>(static_cast<std::uint16_t>(static_cast<std::uint32_t>(run) + 1U));
        if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<::SCE::Forge::OwnedBytes<32, ::SCE::Forge::Inline>>::failure(sce_failure_.error());
        SCE::Forge::Checked::append(sce_failure_, out, static_cast<std::uint8_t>(code));
        if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<::SCE::Forge::OwnedBytes<32, ::SCE::Forge::Inline>>::failure(sce_failure_.error());
        uint32_t k = p;
        if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<::SCE::Forge::OwnedBytes<32, ::SCE::Forge::Inline>>::failure(sce_failure_.error());
        while (true) {
            const bool sce_cond2_ = k < q;
            if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<::SCE::Forge::OwnedBytes<32, ::SCE::Forge::Inline>>::failure(sce_failure_.error());
            if (!sce_cond2_) break;
            SCE::Forge::Checked::append(sce_failure_, out, static_cast<std::uint8_t>(data[k]));
            if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<::SCE::Forge::OwnedBytes<32, ::SCE::Forge::Inline>>::failure(sce_failure_.error());
            k = k + 1U;
            if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<::SCE::Forge::OwnedBytes<32, ::SCE::Forge::Inline>>::failure(sce_failure_.error());
        }
        {
            const bool sce_cond2_ = q >= n;
            if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<::SCE::Forge::OwnedBytes<32, ::SCE::Forge::Inline>>::failure(sce_failure_.error());
            if (sce_cond2_) {
                done = true;
                if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<::SCE::Forge::OwnedBytes<32, ::SCE::Forge::Inline>>::failure(sce_failure_.error());
            } else {
                {
                    const bool sce_cond4_ = static_cast<std::uint32_t>(run) < 254U;
                    if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<::SCE::Forge::OwnedBytes<32, ::SCE::Forge::Inline>>::failure(sce_failure_.error());
                    if (sce_cond4_) {
                        p = q + 1U;
                        if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<::SCE::Forge::OwnedBytes<32, ::SCE::Forge::Inline>>::failure(sce_failure_.error());
                        {
                            const bool sce_cond6_ = p >= n;
                            if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<::SCE::Forge::OwnedBytes<32, ::SCE::Forge::Inline>>::failure(sce_failure_.error());
                            if (sce_cond6_) {
                                uint8_t last = 1U;
                                if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<::SCE::Forge::OwnedBytes<32, ::SCE::Forge::Inline>>::failure(sce_failure_.error());
                                SCE::Forge::Checked::append(sce_failure_, out, static_cast<std::uint8_t>(last));
                                if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<::SCE::Forge::OwnedBytes<32, ::SCE::Forge::Inline>>::failure(sce_failure_.error());
                                done = true;
                                if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<::SCE::Forge::OwnedBytes<32, ::SCE::Forge::Inline>>::failure(sce_failure_.error());
                            }
                        }
                    } else {
                        p = q;
                        if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<::SCE::Forge::OwnedBytes<32, ::SCE::Forge::Inline>>::failure(sce_failure_.error());
                    }
                }
            }
        }
    }
    return SCE::Forge::AlgorithmResult<::SCE::Forge::OwnedBytes<32, ::SCE::Forge::Inline>>::success(out);
}

}  // namespace SCE::Generated::AlgorithmCobsEncode

#endif  // SCE_FORGE_ALGORITHM_COBS_ENCODE_H
