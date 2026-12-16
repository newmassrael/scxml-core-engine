// SCE-GENERATED — DO NOT EDIT
// source-hash: f1de03840c5c71e28e5e564ccf6ba07558a10634c06cd0173ed7f73d0180660a
// source: causal_raise.scxml
// SCE-MAP: causal_raise.scxml:23 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: free function in `namespace SCE::Generated::<Name>`. No
// STL containers, no exceptions. `bytes` lowers to `SCE::Forge::Span<const
// std::uint8_t>` (RFC §synth-5-J-5 emitter table, docs/adr/0059).

#ifndef SCE_FORGE_CAUSAL_RAISE_H
#define SCE_FORGE_CAUSAL_RAISE_H

// The digest of the document this unit is generated from (docs/adr/0174): a unit
// that names this header by its path is held to it where the two are compiled.
#define SCE_DOCUMENT_DIGEST_CAUSAL_RAISE 0xf1de03840c5c71e2ULL

#include "causal_entry.h"
#include <cstddef>
#include <cstdint>
#include <sce/forge/algorithm.h>
#include <sce/forge/span.h>
#include <vector>

namespace SCE::Generated::CausalRaise {

inline SCE::Forge::AlgorithmResult<std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>
causal_raise(SCE::Forge::Span<const SCE::Generated::CausalEntry::CausalEntryPayload> vector,
             SCE::Forge::Span<const SCE::Generated::CausalEntry::CausalEntryPayload> other) {
    // SCE_FORGE.md §3.4.1: each checked operation records a failure here, and
    // the statement around it returns it before the next statement runs.
    SCE::Forge::AlgorithmFailure sce_failure_;
    std::vector<SCE::Generated::CausalEntry::CausalEntryPayload> out;
    out.reserve(64);
    if (sce_failure_.failed()) {
        return SCE::Forge::AlgorithmResult<std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(
            sce_failure_.error());
    }
    uint64_t top = 0U;
    if (sce_failure_.failed()) {
        return SCE::Forge::AlgorithmResult<std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(
            sce_failure_.error());
    }
    for (SCE::Generated::CausalEntry::CausalEntryPayload mine : vector) {
        top = mine.seq;
        if (sce_failure_.failed()) {
            return SCE::Forge::AlgorithmResult<std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(
                sce_failure_.error());
        }
        for (SCE::Generated::CausalEntry::CausalEntryPayload theirs : other) {
            {
                const bool sce_cond3_ = ((theirs.hi == mine.hi) && (theirs.lo == mine.lo)) && (theirs.seq > top);
                if (sce_failure_.failed()) {
                    return SCE::Forge::AlgorithmResult<
                        std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
                }
                if (sce_cond3_) {
                    top = theirs.seq;
                    if (sce_failure_.failed()) {
                        return SCE::Forge::AlgorithmResult<
                            std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_
                                                                                                       .error());
                    }
                }
            }
        }
        SCE::Generated::CausalEntry::CausalEntryPayload raised{/*hi=*/mine.hi, /*lo=*/mine.lo, /*seq=*/top};
        if (sce_failure_.failed()) {
            return SCE::Forge::AlgorithmResult<std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(
                sce_failure_.error());
        }
        SCE::Forge::Checked::append(sce_failure_, out, 64u, raised);
        if (sce_failure_.failed()) {
            return SCE::Forge::AlgorithmResult<std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(
                sce_failure_.error());
        }
    }
    bool named = false;
    if (sce_failure_.failed()) {
        return SCE::Forge::AlgorithmResult<std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(
            sce_failure_.error());
    }
    for (SCE::Generated::CausalEntry::CausalEntryPayload added : other) {
        named = false;
        if (sce_failure_.failed()) {
            return SCE::Forge::AlgorithmResult<std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(
                sce_failure_.error());
        }
        for (SCE::Generated::CausalEntry::CausalEntryPayload known : vector) {
            {
                const bool sce_cond3_ = (known.hi == added.hi) && (known.lo == added.lo);
                if (sce_failure_.failed()) {
                    return SCE::Forge::AlgorithmResult<
                        std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
                }
                if (sce_cond3_) {
                    named = true;
                    if (sce_failure_.failed()) {
                        return SCE::Forge::AlgorithmResult<
                            std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_
                                                                                                       .error());
                    }
                }
            }
        }
        {
            const bool sce_cond2_ = !named;
            if (sce_failure_.failed()) {
                return SCE::Forge::AlgorithmResult<
                    std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
            }
            if (sce_cond2_) {
                SCE::Forge::Checked::append(sce_failure_, out, 64u, added);
                if (sce_failure_.failed()) {
                    return SCE::Forge::AlgorithmResult<
                        std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
                }
            }
        }
    }
    {
        const std::vector<SCE::Generated::CausalEntry::CausalEntryPayload> sce_value_ = out;
        if (sce_failure_.failed()) {
            return SCE::Forge::AlgorithmResult<std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(
                sce_failure_.error());
        }
        return SCE::Forge::AlgorithmResult<std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::success(
            sce_value_);
    }
}

}  // namespace SCE::Generated::CausalRaise

#endif  // SCE_FORGE_CAUSAL_RAISE_H
