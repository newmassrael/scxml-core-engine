// SCE-GENERATED — DO NOT EDIT
// source-hash: 46ca250549481c17f047a4f5fc2c2ac615a0cf604a8558000b6a517e70e3cf57
// source: causal_cut.scxml
// SCE-MAP: causal_cut.scxml:54 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: free function in `namespace SCE::Generated::<Name>`. No
// STL containers, no exceptions. `bytes` lowers to `SCE::Forge::Span<const
// std::uint8_t>` (RFC §synth-5-J-5 emitter table, docs/adr/0059).

#ifndef SCE_FORGE_CAUSAL_CUT_H
#define SCE_FORGE_CAUSAL_CUT_H

// The digest of the document this unit is generated from (docs/adr/0174): a unit
// that names this header by its path is held to it where the two are compiled.
#define SCE_DOCUMENT_DIGEST_CAUSAL_CUT 0x46ca250549481c17ULL

#include "causal_entry.h"
#include "causal_known.h"
#include "envelope_id.h"
#include <cstddef>
#include <cstdint>
#include <sce/forge/algorithm.h>
#include <sce/forge/span.h>
#include <vector>

namespace SCE::Generated::CausalCut {

inline SCE::Forge::AlgorithmResult<std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>
causal_cut(uint32_t members, SCE::Forge::Span<const SCE::Generated::CausalKnown::CausalKnownPayload> known) {
    // SCE_FORGE.md §3.4.1: each checked operation records a failure here, and
    // the statement around it returns it before the next statement runs.
    SCE::Forge::AlgorithmFailure sce_failure_;
    std::vector<SCE::Generated::EnvelopeId::EnvelopeIdPayload> holders;
    holders.reserve(64);
    if (sce_failure_.failed()) {
        return SCE::Forge::AlgorithmResult<std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(
            sce_failure_.error());
    }
    std::vector<uint64_t> bitOf;
    bitOf.reserve(4096);
    if (sce_failure_.failed()) {
        return SCE::Forge::AlgorithmResult<std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(
            sce_failure_.error());
    }
    std::vector<SCE::Generated::EnvelopeId::EnvelopeIdPayload> named;
    named.reserve(64);
    if (sce_failure_.failed()) {
        return SCE::Forge::AlgorithmResult<std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(
            sce_failure_.error());
    }
    uint64_t everyone = 0U;
    if (sce_failure_.failed()) {
        return SCE::Forge::AlgorithmResult<std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(
            sce_failure_.error());
    }
    uint64_t firstHi = 0U;
    if (sce_failure_.failed()) {
        return SCE::Forge::AlgorithmResult<std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(
            sce_failure_.error());
    }
    uint64_t firstLo = 0U;
    if (sce_failure_.failed()) {
        return SCE::Forge::AlgorithmResult<std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(
            sce_failure_.error());
    }
    for (SCE::Generated::CausalKnown::CausalKnownPayload mark : known) {
        uint64_t whoHi = mark.holderHi;
        if (sce_failure_.failed()) {
            return SCE::Forge::AlgorithmResult<std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(
                sce_failure_.error());
        }
        uint64_t whoLo = mark.holderLo;
        if (sce_failure_.failed()) {
            return SCE::Forge::AlgorithmResult<std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(
                sce_failure_.error());
        }
        uint64_t bit = 0U;
        if (sce_failure_.failed()) {
            return SCE::Forge::AlgorithmResult<std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(
                sce_failure_.error());
        }
        uint64_t probe = 1U;
        if (sce_failure_.failed()) {
            return SCE::Forge::AlgorithmResult<std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(
                sce_failure_.error());
        }
        for (SCE::Generated::EnvelopeId::EnvelopeIdPayload holder : holders) {
            {
                const bool sce_cond3_ = (holder.hi == whoHi) && (holder.lo == whoLo);
                if (sce_failure_.failed()) {
                    return SCE::Forge::AlgorithmResult<
                        std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
                }
                if (sce_cond3_) {
                    bit = probe;
                    if (sce_failure_.failed()) {
                        return SCE::Forge::AlgorithmResult<
                            std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_
                                                                                                       .error());
                    }
                }
            }
            probe = probe << 1U;
            if (sce_failure_.failed()) {
                return SCE::Forge::AlgorithmResult<
                    std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
            }
        }
        {
            const bool sce_cond2_ = bit == 0U;
            if (sce_failure_.failed()) {
                return SCE::Forge::AlgorithmResult<
                    std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
            }
            if (sce_cond2_) {
                {
                    const bool sce_cond4_ = holders.size() == 0U;
                    if (sce_failure_.failed()) {
                        return SCE::Forge::AlgorithmResult<
                            std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_
                                                                                                       .error());
                    }
                    if (sce_cond4_) {
                        firstHi = whoHi;
                        if (sce_failure_.failed()) {
                            return SCE::Forge::AlgorithmResult<
                                std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_
                                                                                                           .error());
                        }
                        firstLo = whoLo;
                        if (sce_failure_.failed()) {
                            return SCE::Forge::AlgorithmResult<
                                std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_
                                                                                                           .error());
                        }
                    }
                }
                bit = probe;
                if (sce_failure_.failed()) {
                    return SCE::Forge::AlgorithmResult<
                        std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
                }
                everyone = everyone | bit;
                if (sce_failure_.failed()) {
                    return SCE::Forge::AlgorithmResult<
                        std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
                }
                SCE::Generated::EnvelopeId::EnvelopeIdPayload member{/*hi=*/whoHi, /*lo=*/whoLo};
                if (sce_failure_.failed()) {
                    return SCE::Forge::AlgorithmResult<
                        std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
                }
                SCE::Forge::Checked::append(sce_failure_, holders, 64u, member);
                if (sce_failure_.failed()) {
                    return SCE::Forge::AlgorithmResult<
                        std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
                }
            }
        }
        SCE::Forge::Checked::append(sce_failure_, bitOf, 4096u, static_cast<uint64_t>(bit));
        if (sce_failure_.failed()) {
            return SCE::Forge::AlgorithmResult<std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(
                sce_failure_.error());
        }
        {
            const bool sce_cond2_ = (whoHi == firstHi) && (whoLo == firstLo);
            if (sce_failure_.failed()) {
                return SCE::Forge::AlgorithmResult<
                    std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
            }
            if (sce_cond2_) {
                SCE::Generated::EnvelopeId::EnvelopeIdPayload column{/*hi=*/mark.hi, /*lo=*/mark.lo};
                if (sce_failure_.failed()) {
                    return SCE::Forge::AlgorithmResult<
                        std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
                }
                SCE::Forge::Checked::append(sce_failure_, named, 64u, column);
                if (sce_failure_.failed()) {
                    return SCE::Forge::AlgorithmResult<
                        std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
                }
            }
        }
    }
    std::vector<SCE::Generated::CausalEntry::CausalEntryPayload> out;
    out.reserve(64);
    if (sce_failure_.failed()) {
        return SCE::Forge::AlgorithmResult<std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(
            sce_failure_.error());
    }
    {
        const bool sce_cond1_ = static_cast<std::uint32_t>(holders.size()) >= members;
        if (sce_failure_.failed()) {
            return SCE::Forge::AlgorithmResult<std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(
                sce_failure_.error());
        }
        if (sce_cond1_) {
            std::vector<SCE::Generated::CausalEntry::CausalEntryPayload> stable;
            stable.reserve(64);
            if (sce_failure_.failed()) {
                return SCE::Forge::AlgorithmResult<
                    std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
            }
            std::vector<uint32_t> firstAt;
            firstAt.reserve(64);
            if (sce_failure_.failed()) {
                return SCE::Forge::AlgorithmResult<
                    std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
            }
            for (SCE::Generated::EnvelopeId::EnvelopeIdPayload author : named) {
                uint64_t aHi = author.hi;
                if (sce_failure_.failed()) {
                    return SCE::Forge::AlgorithmResult<
                        std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
                }
                uint64_t aLo = author.lo;
                if (sce_failure_.failed()) {
                    return SCE::Forge::AlgorithmResult<
                        std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
                }
                uint64_t low = 0U;
                if (sce_failure_.failed()) {
                    return SCE::Forge::AlgorithmResult<
                        std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
                }
                uint32_t first = 0U;
                if (sce_failure_.failed()) {
                    return SCE::Forge::AlgorithmResult<
                        std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
                }
                bool seen = false;
                if (sce_failure_.failed()) {
                    return SCE::Forge::AlgorithmResult<
                        std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
                }
                uint64_t naming = 0U;
                if (sce_failure_.failed()) {
                    return SCE::Forge::AlgorithmResult<
                        std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
                }
                uint32_t t = 0U;
                if (sce_failure_.failed()) {
                    return SCE::Forge::AlgorithmResult<
                        std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
                }
                for (SCE::Generated::CausalKnown::CausalKnownPayload entry : known) {
                    {
                        const bool sce_cond5_ = t < static_cast<std::uint32_t>(bitOf.size());
                        if (sce_failure_.failed()) {
                            return SCE::Forge::AlgorithmResult<
                                std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_
                                                                                                           .error());
                        }
                        if (sce_cond5_) {
                            {
                                const bool sce_cond7_ = (entry.hi == aHi) && (entry.lo == aLo);
                                if (sce_failure_.failed()) {
                                    return SCE::Forge::AlgorithmResult<std::vector<
                                        SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_
                                                                                                       .error());
                                }
                                if (sce_cond7_) {
                                    {
                                        const bool sce_cond9_ = !seen;
                                        if (sce_failure_.failed()) {
                                            return SCE::Forge::AlgorithmResult<
                                                std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::
                                                failure(sce_failure_.error());
                                        }
                                        if (sce_cond9_) {
                                            low = entry.seq;
                                            if (sce_failure_.failed()) {
                                                return SCE::Forge::AlgorithmResult<
                                                    std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::
                                                    failure(sce_failure_.error());
                                            }
                                            first = t;
                                            if (sce_failure_.failed()) {
                                                return SCE::Forge::AlgorithmResult<
                                                    std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::
                                                    failure(sce_failure_.error());
                                            }
                                            seen = true;
                                            if (sce_failure_.failed()) {
                                                return SCE::Forge::AlgorithmResult<
                                                    std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::
                                                    failure(sce_failure_.error());
                                            }
                                        } else {
                                            {
                                                const bool sce_cond11_ = entry.seq < low;
                                                if (sce_failure_.failed()) {
                                                    return SCE::Forge::AlgorithmResult<
                                                        std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::
                                                        failure(sce_failure_.error());
                                                }
                                                if (sce_cond11_) {
                                                    low = entry.seq;
                                                    if (sce_failure_.failed()) {
                                                        return SCE::Forge::AlgorithmResult<std::vector<
                                                            SCE::Generated::CausalEntry::CausalEntryPayload>>::
                                                            failure(sce_failure_.error());
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    naming = naming | bitOf[t];
                                    if (sce_failure_.failed()) {
                                        return SCE::Forge::AlgorithmResult<std::vector<
                                            SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_
                                                                                                           .error());
                                    }
                                }
                            }
                            t = t + 1U;
                            if (sce_failure_.failed()) {
                                return SCE::Forge::AlgorithmResult<std::vector<
                                    SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
                            }
                        }
                    }
                }
                {
                    const bool sce_cond4_ = (naming == everyone) && (low > 0U);
                    if (sce_failure_.failed()) {
                        return SCE::Forge::AlgorithmResult<
                            std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_
                                                                                                       .error());
                    }
                    if (sce_cond4_) {
                        SCE::Generated::CausalEntry::CausalEntryPayload judged{/*hi=*/aHi, /*lo=*/aLo, /*seq=*/low};
                        if (sce_failure_.failed()) {
                            return SCE::Forge::AlgorithmResult<
                                std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_
                                                                                                           .error());
                        }
                        SCE::Forge::Checked::append(sce_failure_, stable, 64u, judged);
                        if (sce_failure_.failed()) {
                            return SCE::Forge::AlgorithmResult<
                                std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_
                                                                                                           .error());
                        }
                        SCE::Forge::Checked::append(sce_failure_, firstAt, 64u, static_cast<uint32_t>(first));
                        if (sce_failure_.failed()) {
                            return SCE::Forge::AlgorithmResult<
                                std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_
                                                                                                           .error());
                        }
                    }
                }
            }
            uint32_t after = 0U;
            if (sce_failure_.failed()) {
                return SCE::Forge::AlgorithmResult<
                    std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
            }
            bool started = false;
            if (sce_failure_.failed()) {
                return SCE::Forge::AlgorithmResult<
                    std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
            }
            bool more = stable.size() > 0U;
            if (sce_failure_.failed()) {
                return SCE::Forge::AlgorithmResult<
                    std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
            }
            while (true) {
                const bool sce_cond3_ = more;
                if (sce_failure_.failed()) {
                    return SCE::Forge::AlgorithmResult<
                        std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
                }
                if (!sce_cond3_) {
                    break;
                }
                uint32_t best = 0U;
                if (sce_failure_.failed()) {
                    return SCE::Forge::AlgorithmResult<
                        std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
                }
                bool chosen = false;
                if (sce_failure_.failed()) {
                    return SCE::Forge::AlgorithmResult<
                        std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
                }
                uint64_t bestHi = 0U;
                if (sce_failure_.failed()) {
                    return SCE::Forge::AlgorithmResult<
                        std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
                }
                uint64_t bestLo = 0U;
                if (sce_failure_.failed()) {
                    return SCE::Forge::AlgorithmResult<
                        std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
                }
                uint64_t bestSeq = 0U;
                if (sce_failure_.failed()) {
                    return SCE::Forge::AlgorithmResult<
                        std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
                }
                uint32_t k = 0U;
                if (sce_failure_.failed()) {
                    return SCE::Forge::AlgorithmResult<
                        std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
                }
                for (SCE::Generated::CausalEntry::CausalEntryPayload candidate : stable) {
                    {
                        const bool sce_cond5_ = k < static_cast<std::uint32_t>(firstAt.size());
                        if (sce_failure_.failed()) {
                            return SCE::Forge::AlgorithmResult<
                                std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_
                                                                                                           .error());
                        }
                        if (sce_cond5_) {
                            uint32_t place = firstAt[k];
                            if (sce_failure_.failed()) {
                                return SCE::Forge::AlgorithmResult<std::vector<
                                    SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
                            }
                            {
                                const bool sce_cond7_ = (!started || (place > after)) && (!chosen || (place < best));
                                if (sce_failure_.failed()) {
                                    return SCE::Forge::AlgorithmResult<std::vector<
                                        SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_
                                                                                                       .error());
                                }
                                if (sce_cond7_) {
                                    best = place;
                                    if (sce_failure_.failed()) {
                                        return SCE::Forge::AlgorithmResult<std::vector<
                                            SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_
                                                                                                           .error());
                                    }
                                    chosen = true;
                                    if (sce_failure_.failed()) {
                                        return SCE::Forge::AlgorithmResult<std::vector<
                                            SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_
                                                                                                           .error());
                                    }
                                    bestHi = candidate.hi;
                                    if (sce_failure_.failed()) {
                                        return SCE::Forge::AlgorithmResult<std::vector<
                                            SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_
                                                                                                           .error());
                                    }
                                    bestLo = candidate.lo;
                                    if (sce_failure_.failed()) {
                                        return SCE::Forge::AlgorithmResult<std::vector<
                                            SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_
                                                                                                           .error());
                                    }
                                    bestSeq = candidate.seq;
                                    if (sce_failure_.failed()) {
                                        return SCE::Forge::AlgorithmResult<std::vector<
                                            SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_
                                                                                                           .error());
                                    }
                                }
                            }
                            k = k + 1U;
                            if (sce_failure_.failed()) {
                                return SCE::Forge::AlgorithmResult<std::vector<
                                    SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_.error());
                            }
                        }
                    }
                }
                {
                    const bool sce_cond4_ = chosen;
                    if (sce_failure_.failed()) {
                        return SCE::Forge::AlgorithmResult<
                            std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_
                                                                                                       .error());
                    }
                    if (sce_cond4_) {
                        SCE::Generated::CausalEntry::CausalEntryPayload taken{/*hi=*/bestHi, /*lo=*/bestLo,
                                                                              /*seq=*/bestSeq};
                        if (sce_failure_.failed()) {
                            return SCE::Forge::AlgorithmResult<
                                std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_
                                                                                                           .error());
                        }
                        SCE::Forge::Checked::append(sce_failure_, out, 64u, taken);
                        if (sce_failure_.failed()) {
                            return SCE::Forge::AlgorithmResult<
                                std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_
                                                                                                           .error());
                        }
                        after = best;
                        if (sce_failure_.failed()) {
                            return SCE::Forge::AlgorithmResult<
                                std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_
                                                                                                           .error());
                        }
                        started = true;
                        if (sce_failure_.failed()) {
                            return SCE::Forge::AlgorithmResult<
                                std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>>::failure(sce_failure_
                                                                                                           .error());
                        }
                    }
                }
                more = chosen && (out.size() < stable.size());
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

}  // namespace SCE::Generated::CausalCut

#endif  // SCE_FORGE_CAUSAL_CUT_H
