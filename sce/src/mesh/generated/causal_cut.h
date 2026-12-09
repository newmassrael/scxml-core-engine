// SCE-GENERATED — DO NOT EDIT
// source-hash: 108c9353c9700491463156349987e6708c3dcba433193264bc7c9478eadb1c07
// source: causal_cut.scxml
// SCE-MAP: causal_cut.scxml:51 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: free function in `namespace SCE::Generated::<Name>`. No
// STL containers, no exceptions. `bytes` lowers to `SCE::Forge::Span<const
// std::uint8_t>` (RFC §synth-5-J-5 emitter table, docs/adr/0059).

#pragma once
#ifndef SCE_FORGE_CAUSAL_CUT_H
#define SCE_FORGE_CAUSAL_CUT_H

// The digest of the document this unit is generated from (docs/adr/0174): a unit
// that names this header by its path is held to it where the two are compiled.
#define SCE_DOCUMENT_DIGEST_CAUSAL_CUT 0x108c9353c9700491ULL

#include "causal_entry.h"
#include "causal_known.h"
#include "envelope_id.h"
#include <cstddef>
#include <cstdint>
#include <sce/forge/span.h>
#include <vector>

namespace SCE::Generated::CausalCut {

inline std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>
causal_cut(uint32_t members, SCE::Forge::Span<const SCE::Generated::CausalKnown::CausalKnownPayload> known) {
    std::vector<SCE::Generated::EnvelopeId::EnvelopeIdPayload> holders;
    holders.reserve(64);
    std::vector<uint64_t> bitOf;
    bitOf.reserve(4096);
    std::vector<SCE::Generated::EnvelopeId::EnvelopeIdPayload> named;
    named.reserve(64);
    uint64_t everyone = 0;
    uint64_t firstHi = 0;
    uint64_t firstLo = 0;
    for (SCE::Generated::CausalKnown::CausalKnownPayload mark : known) {
        uint64_t whoHi = mark.holderHi;
        uint64_t whoLo = mark.holderLo;
        uint64_t bit = 0;
        uint64_t probe = 1;
        for (SCE::Generated::EnvelopeId::EnvelopeIdPayload holder : holders) {
            if (holder.hi == whoHi && holder.lo == whoLo) {
                bit = probe;
            }
            probe = probe << 1;
        }
        if (bit == 0) {
            if (holders.size() == 0) {
                firstHi = whoHi;
                firstLo = whoLo;
            }
            bit = probe;
            everyone = everyone | bit;
            SCE::Generated::EnvelopeId::EnvelopeIdPayload member{/*hi=*/whoHi, /*lo=*/whoLo};
            holders.push_back(member);
        }
        bitOf.push_back(static_cast<uint64_t>(bit));
        if (whoHi == firstHi && whoLo == firstLo) {
            SCE::Generated::EnvelopeId::EnvelopeIdPayload column{/*hi=*/mark.hi, /*lo=*/mark.lo};
            named.push_back(column);
        }
    }
    std::vector<SCE::Generated::CausalEntry::CausalEntryPayload> out;
    out.reserve(64);
    if (holders.size() >= members) {
        std::vector<SCE::Generated::CausalEntry::CausalEntryPayload> stable;
        stable.reserve(64);
        std::vector<uint32_t> firstAt;
        firstAt.reserve(64);
        for (SCE::Generated::EnvelopeId::EnvelopeIdPayload author : named) {
            uint64_t aHi = author.hi;
            uint64_t aLo = author.lo;
            uint64_t low = 0;
            uint32_t first = 0;
            bool seen = false;
            uint64_t naming = 0;
            uint32_t t = 0;
            for (SCE::Generated::CausalKnown::CausalKnownPayload entry : known) {
                if (t < bitOf.size()) {
                    if (entry.hi == aHi && entry.lo == aLo) {
                        if (!seen) {
                            low = entry.seq;
                            first = t;
                            seen = true;
                        } else {
                            if (entry.seq < low) {
                                low = entry.seq;
                            }
                        }
                        naming = naming | bitOf[t];
                    }
                    t = t + 1;
                }
            }
            if (naming == everyone && low > 0) {
                SCE::Generated::CausalEntry::CausalEntryPayload judged{/*hi=*/aHi, /*lo=*/aLo, /*seq=*/low};
                stable.push_back(judged);
                firstAt.push_back(static_cast<uint32_t>(first));
            }
        }
        uint32_t after = 0;
        bool started = false;
        bool more = stable.size() > 0;
        while (more) {
            uint32_t best = 0;
            bool chosen = false;
            uint64_t bestHi = 0;
            uint64_t bestLo = 0;
            uint64_t bestSeq = 0;
            uint32_t k = 0;
            for (SCE::Generated::CausalEntry::CausalEntryPayload candidate : stable) {
                if (k < firstAt.size()) {
                    uint32_t place = firstAt[k];
                    if ((!started || place > after) && (!chosen || place < best)) {
                        best = place;
                        chosen = true;
                        bestHi = candidate.hi;
                        bestLo = candidate.lo;
                        bestSeq = candidate.seq;
                    }
                    k = k + 1;
                }
            }
            if (chosen) {
                SCE::Generated::CausalEntry::CausalEntryPayload taken{/*hi=*/bestHi, /*lo=*/bestLo, /*seq=*/bestSeq};
                out.push_back(taken);
                after = best;
                started = true;
            }
            more = chosen && out.size() < stable.size();
        }
    }
    return out;
}

}  // namespace SCE::Generated::CausalCut

#endif  // SCE_FORGE_CAUSAL_CUT_H
