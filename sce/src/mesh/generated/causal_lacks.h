// SCE-GENERATED — DO NOT EDIT
// source-hash: 2f8e76553166e2f9d168af377639615c11c33034e2d2f79ad6641ec870227504
// source: causal_lacks.scxml
// SCE-MAP: causal_lacks.scxml:16 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: free function in `namespace SCE::Generated::<Name>`. No
// STL containers, no exceptions. `bytes` lowers to `SCE::Forge::Span<const
// std::uint8_t>` (RFC §synth-5-J-5 emitter table, docs/adr/0059).

#pragma once
#ifndef SCE_FORGE_CAUSAL_LACKS_H
#define SCE_FORGE_CAUSAL_LACKS_H

// The digest of the document this unit is generated from (docs/adr/0174): a unit
// that names this header by its path is held to it where the two are compiled.
#define SCE_DOCUMENT_DIGEST_CAUSAL_LACKS 0x2f8e76553166e2f9ULL

#include "causal_entry.h"
#include <cstddef>
#include <cstdint>
#include <sce/forge/span.h>

namespace SCE::Generated::CausalLacks {

inline bool causal_lacks(SCE::Forge::Span<const SCE::Generated::CausalEntry::CausalEntryPayload> vector,
                         SCE::Generated::CausalEntry::CausalEntryPayload dot) {
    uint64_t seen = 0;
    for (SCE::Generated::CausalEntry::CausalEntryPayload entry : vector) {
        if (entry.hi == dot.hi && entry.lo == dot.lo) {
            seen = entry.seq;
        }
    }
    return dot.seq > seen;
}

}  // namespace SCE::Generated::CausalLacks

#endif  // SCE_FORGE_CAUSAL_LACKS_H
