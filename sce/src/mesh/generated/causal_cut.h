// SCE-GENERATED — DO NOT EDIT
// source-hash: 07efdaec87010b32b964601ab49123dbe1bd0cc360a9d526376067b508d0ea16
// source: causal_cut.scxml
// SCE-MAP: causal_cut.scxml:39 :: _forge_body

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
#define SCE_DOCUMENT_DIGEST_CAUSAL_CUT 0x07efdaec87010b32ULL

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
    std::vector<SCE::Generated::EnvelopeId::EnvelopeIdPayload> named;
    named.reserve(64);
    uint64_t firstHi = 0;
    uint64_t firstLo = 0;
    bool found = false;
    for (SCE::Generated::CausalKnown::CausalKnownPayload mark : known) {
        found = false;
        for (SCE::Generated::EnvelopeId::EnvelopeIdPayload holder : holders) {
            if (holder.hi == mark.holderHi && holder.lo == mark.holderLo) {
                found = true;
            }
        }
        if (!found) {
            if (holders.size() == 0) {
                firstHi = mark.holderHi;
                firstLo = mark.holderLo;
            }
            SCE::Generated::EnvelopeId::EnvelopeIdPayload member{/*hi=*/mark.holderHi, /*lo=*/mark.holderLo};
            holders.push_back(member);
        }
        if (mark.holderHi == firstHi && mark.holderLo == firstLo) {
            found = false;
            for (SCE::Generated::EnvelopeId::EnvelopeIdPayload told : named) {
                if (told.hi == mark.hi && told.lo == mark.lo) {
                    found = true;
                }
            }
            if (!found) {
                SCE::Generated::EnvelopeId::EnvelopeIdPayload column{/*hi=*/mark.hi, /*lo=*/mark.lo};
                named.push_back(column);
            }
        }
    }
    std::vector<SCE::Generated::CausalEntry::CausalEntryPayload> out;
    out.reserve(64);
    if (holders.size() >= members) {
        std::vector<SCE::Generated::EnvelopeId::EnvelopeIdPayload> listed;
        listed.reserve(64);
        bool fresh = false;
        uint64_t low = 0;
        for (SCE::Generated::CausalKnown::CausalKnownPayload author : known) {
            fresh = false;
            for (SCE::Generated::EnvelopeId::EnvelopeIdPayload candidate : named) {
                if (candidate.hi == author.hi && candidate.lo == author.lo) {
                    fresh = true;
                }
            }
            if (fresh) {
                for (SCE::Generated::EnvelopeId::EnvelopeIdPayload seen : listed) {
                    if (seen.hi == author.hi && seen.lo == author.lo) {
                        fresh = false;
                    }
                }
            }
            if (fresh) {
                SCE::Generated::EnvelopeId::EnvelopeIdPayload judged{/*hi=*/author.hi, /*lo=*/author.lo};
                listed.push_back(judged);
                low = author.seq;
                std::vector<SCE::Generated::EnvelopeId::EnvelopeIdPayload> naming;
                naming.reserve(64);
                for (SCE::Generated::CausalKnown::CausalKnownPayload entry : known) {
                    if (entry.hi == author.hi && entry.lo == author.lo) {
                        if (entry.seq < low) {
                            low = entry.seq;
                        }
                        found = false;
                        for (SCE::Generated::EnvelopeId::EnvelopeIdPayload namer : naming) {
                            if (namer.hi == entry.holderHi && namer.lo == entry.holderLo) {
                                found = true;
                            }
                        }
                        if (!found) {
                            SCE::Generated::EnvelopeId::EnvelopeIdPayload signer{/*hi=*/entry.holderHi,
                                                                                 /*lo=*/entry.holderLo};
                            naming.push_back(signer);
                        }
                    }
                }
                if (naming.size() == holders.size() && low > 0) {
                    SCE::Generated::CausalEntry::CausalEntryPayload stable{/*hi=*/author.hi, /*lo=*/author.lo,
                                                                           /*seq=*/low};
                    out.push_back(stable);
                }
            }
        }
    }
    return out;
}

}  // namespace SCE::Generated::CausalCut

#endif  // SCE_FORGE_CAUSAL_CUT_H
