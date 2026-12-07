// SCE-MAP: algorithm_cobs_encode:46 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: free function in `namespace SCE::Generated::<Name>`. No
// STL containers, no exceptions. `bytes` lowers to `SCE::Forge::Span<const
// std::uint8_t>` (RFC §synth-5-J-5 emitter table, docs/adr/0059).

#pragma once
#ifndef SCE_FORGE_ALGORITHM_COBS_ENCODE_H
#define SCE_FORGE_ALGORITHM_COBS_ENCODE_H

#include <cstddef>
#include <cstdint>
#include <vector>
#include <sce/forge/span.h>
#include <sce/forge/algorithm.h>
namespace SCE::Generated::AlgorithmCobsEncode {

inline SCE::Forge::AlgorithmResult<std::vector<std::uint8_t>> algorithm_cobs_encode(SCE::Forge::Span<const std::uint8_t> data) {
    // SCE_FORGE.md §3.4.1: each checked operation records a failure here, and
    // the statement around it returns it before the next statement runs.
    SCE::Forge::AlgorithmFailure sce_failure_;
    uint32_t n = data.size();
    if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<std::vector<std::uint8_t>>::failure(sce_failure_.error());
    std::vector<std::uint8_t> out;
    out.reserve(32);
    if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<std::vector<std::uint8_t>>::failure(sce_failure_.error());
    uint32_t p = 0;
    if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<std::vector<std::uint8_t>>::failure(sce_failure_.error());
    bool done = false;
    if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<std::vector<std::uint8_t>>::failure(sce_failure_.error());
    while (true) {
        const bool sce_cond1_ = done == false;
        if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<std::vector<std::uint8_t>>::failure(sce_failure_.error());
        if (!sce_cond1_) break;
        uint32_t q = p;
        if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<std::vector<std::uint8_t>>::failure(sce_failure_.error());
        uint16_t run = 0;
        if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<std::vector<std::uint8_t>>::failure(sce_failure_.error());
        while (true) {
            const bool sce_cond2_ = q < n && run < 254 && SCE::Forge::Checked::at(sce_failure_, data, q) != 0;
            if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<std::vector<std::uint8_t>>::failure(sce_failure_.error());
            if (!sce_cond2_) break;
            q = SCE::Forge::Checked::add<std::uint32_t>(sce_failure_, q, 1);
            if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<std::vector<std::uint8_t>>::failure(sce_failure_.error());
            run = SCE::Forge::Checked::add<std::uint16_t>(sce_failure_, run, 1);
            if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<std::vector<std::uint8_t>>::failure(sce_failure_.error());
        }
        uint8_t code = SCE::Forge::Checked::narrow<std::uint8_t, std::uint16_t>(sce_failure_, SCE::Forge::Checked::add<std::uint16_t>(sce_failure_, run, 1));
        if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<std::vector<std::uint8_t>>::failure(sce_failure_.error());
        out.push_back(static_cast<std::uint8_t>(code));
        if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<std::vector<std::uint8_t>>::failure(sce_failure_.error());
        uint32_t k = p;
        if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<std::vector<std::uint8_t>>::failure(sce_failure_.error());
        while (true) {
            const bool sce_cond2_ = k < q;
            if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<std::vector<std::uint8_t>>::failure(sce_failure_.error());
            if (!sce_cond2_) break;
            out.push_back(static_cast<std::uint8_t>(SCE::Forge::Checked::at(sce_failure_, data, k)));
            if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<std::vector<std::uint8_t>>::failure(sce_failure_.error());
            k = SCE::Forge::Checked::add<std::uint32_t>(sce_failure_, k, 1);
            if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<std::vector<std::uint8_t>>::failure(sce_failure_.error());
        }
        if (const bool sce_cond2_ = q >= n; sce_failure_.failed()) {
            return SCE::Forge::AlgorithmResult<std::vector<std::uint8_t>>::failure(sce_failure_.error());
        } else if (sce_cond2_) {
            done = true;
            if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<std::vector<std::uint8_t>>::failure(sce_failure_.error());
        } else {
            if (const bool sce_cond3_ = run < 254; sce_failure_.failed()) {
                return SCE::Forge::AlgorithmResult<std::vector<std::uint8_t>>::failure(sce_failure_.error());
            } else if (sce_cond3_) {
                p = SCE::Forge::Checked::add<std::uint32_t>(sce_failure_, q, 1);
                if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<std::vector<std::uint8_t>>::failure(sce_failure_.error());
                if (const bool sce_cond4_ = p >= n; sce_failure_.failed()) {
                    return SCE::Forge::AlgorithmResult<std::vector<std::uint8_t>>::failure(sce_failure_.error());
                } else if (sce_cond4_) {
                    uint8_t last = 1;
                    if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<std::vector<std::uint8_t>>::failure(sce_failure_.error());
                    out.push_back(static_cast<std::uint8_t>(last));
                    if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<std::vector<std::uint8_t>>::failure(sce_failure_.error());
                    done = true;
                    if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<std::vector<std::uint8_t>>::failure(sce_failure_.error());
                }
            } else {
                p = q;
                if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<std::vector<std::uint8_t>>::failure(sce_failure_.error());
            }
        }
    }
    {
        const std::vector<std::uint8_t> sce_value_ = out;
        if (sce_failure_.failed()) return SCE::Forge::AlgorithmResult<std::vector<std::uint8_t>>::failure(sce_failure_.error());
        return SCE::Forge::AlgorithmResult<std::vector<std::uint8_t>>::success(sce_value_);
    }
}

}  // namespace SCE::Generated::AlgorithmCobsEncode

#endif  // SCE_FORGE_ALGORITHM_COBS_ENCODE_H
