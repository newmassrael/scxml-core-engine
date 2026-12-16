// SCE-GENERATED — DO NOT EDIT
// source-hash: 852358e194881561d81ace61378bc6c7127c9cd02c1b52003cb858a223a42d81
// source: causal_partner.scxml
// SCE-MAP: causal_partner.scxml:33 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: free function in `namespace SCE::Generated::<Name>`. No
// STL containers, no exceptions. `bytes` lowers to `SCE::Forge::Span<const
// std::uint8_t>` (RFC §synth-5-J-5 emitter table, docs/adr/0059).

#ifndef SCE_FORGE_CAUSAL_PARTNER_H
#define SCE_FORGE_CAUSAL_PARTNER_H

// The digest of the document this unit is generated from (docs/adr/0174): a unit
// that names this header by its path is held to it where the two are compiled.
#define SCE_DOCUMENT_DIGEST_CAUSAL_PARTNER 0x852358e194881561ULL

#include "envelope_id.h"
#include <cstddef>
#include <cstdint>
#include <sce/forge/span.h>
#include <vector>

namespace SCE::Generated::CausalPartner {

inline std::vector<SCE::Generated::EnvelopeId::EnvelopeIdPayload>
causal_partner(SCE::Forge::Span<const SCE::Generated::EnvelopeId::EnvelopeIdPayload> members,
               SCE::Generated::EnvelopeId::EnvelopeIdPayload own, SCE::Generated::EnvelopeId::EnvelopeIdPayload last) {
    bool hasAfter = false;
    uint64_t afterHi = 0U;
    uint64_t afterLo = 0U;
    bool hasLeast = false;
    uint64_t leastHi = 0U;
    uint64_t leastLo = 0U;
    for (SCE::Generated::EnvelopeId::EnvelopeIdPayload member : members) {
        if ((member.hi != own.hi) || (member.lo != own.lo)) {
            if ((!hasLeast || (member.hi < leastHi)) || ((member.hi == leastHi) && (member.lo < leastLo))) {
                leastHi = member.hi;
                leastLo = member.lo;
                hasLeast = true;
            }
            if (((member.hi > last.hi) || ((member.hi == last.hi) && (member.lo > last.lo))) &&
                ((!hasAfter || (member.hi < afterHi)) || ((member.hi == afterHi) && (member.lo < afterLo)))) {
                afterHi = member.hi;
                afterLo = member.lo;
                hasAfter = true;
            }
        }
    }
    std::vector<SCE::Generated::EnvelopeId::EnvelopeIdPayload> out;
    out.reserve(1);
    if (hasAfter) {
        SCE::Generated::EnvelopeId::EnvelopeIdPayload next{/*hi=*/afterHi, /*lo=*/afterLo};
        out.push_back(next);
    } else {
        if (hasLeast) {
            SCE::Generated::EnvelopeId::EnvelopeIdPayload first{/*hi=*/leastHi, /*lo=*/leastLo};
            out.push_back(first);
        }
    }
    return out;
}

}  // namespace SCE::Generated::CausalPartner

#endif  // SCE_FORGE_CAUSAL_PARTNER_H
