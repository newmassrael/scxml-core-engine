// SCE-GENERATED — DO NOT EDIT
// source-hash: c524f4240313c74a3c9aef6a3effcc8b90cf3b80d6b5a932ece528a4a15e1a8a
// source: causal_raise.scxml
// SCE-MAP: causal_raise.scxml:21 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: free function in `namespace SCE::Generated::<Name>`. No
// STL containers, no exceptions. `bytes` lowers to `SCE::Forge::Span<const
// std::uint8_t>` (RFC §synth-5-J-5 emitter table, docs/adr/0059).

#pragma once
#ifndef SCE_FORGE_CAUSAL_RAISE_H
#define SCE_FORGE_CAUSAL_RAISE_H

// The digest of the document this unit is generated from (docs/adr/0174): a unit
// that names this header by its path is held to it where the two are compiled.
#define SCE_DOCUMENT_DIGEST_CAUSAL_RAISE 0xc524f4240313c74aULL

#include "causal_entry.h"
#include <cstddef>
#include <cstdint>
#include <sce/forge/span.h>
#include <vector>

namespace SCE::Generated::CausalRaise {

inline std::vector<SCE::Generated::CausalEntry::CausalEntryPayload>
causal_raise(SCE::Forge::Span<const SCE::Generated::CausalEntry::CausalEntryPayload> vector,
             SCE::Forge::Span<const SCE::Generated::CausalEntry::CausalEntryPayload> other) {
    std::vector<SCE::Generated::CausalEntry::CausalEntryPayload> out;
    out.reserve(64);
    uint64_t top = 0;
    for (SCE::Generated::CausalEntry::CausalEntryPayload mine : vector) {
        top = mine.seq;
        for (SCE::Generated::CausalEntry::CausalEntryPayload theirs : other) {
            if (theirs.hi == mine.hi && theirs.lo == mine.lo && theirs.seq > top) {
                top = theirs.seq;
            }
        }
        SCE::Generated::CausalEntry::CausalEntryPayload raised{/*hi=*/mine.hi, /*lo=*/mine.lo, /*seq=*/top};
        out.push_back(raised);
    }
    bool named = false;
    for (SCE::Generated::CausalEntry::CausalEntryPayload added : other) {
        named = false;
        for (SCE::Generated::CausalEntry::CausalEntryPayload known : vector) {
            if (known.hi == added.hi && known.lo == added.lo) {
                named = true;
            }
        }
        if (!named) {
            out.push_back(added);
        }
    }
    return out;
}

}  // namespace SCE::Generated::CausalRaise

#endif  // SCE_FORGE_CAUSAL_RAISE_H
