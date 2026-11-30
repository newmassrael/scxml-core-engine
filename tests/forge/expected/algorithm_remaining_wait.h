// SCE-MAP: algorithm_remaining_wait:12 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: free function in `namespace SCE::Generated::<Name>`. No
// STL containers, no exceptions. `bytes` lowers to `SCE::Forge::Span<const
// std::uint8_t>` (RFC §synth-5-J-5 emitter table, docs/adr/0059).

#pragma once
#ifndef SCE_FORGE_ALGORITHM_REMAINING_WAIT_H
#define SCE_FORGE_ALGORITHM_REMAINING_WAIT_H

#include <cstddef>
#include <cstdint>
#include <sce/forge/algorithm.h>
namespace SCE::Generated::AlgorithmRemainingWait {

inline uint32_t algorithm_remaining_wait(uint32_t timeout, uint32_t spent) {
    return SCE::Forge::Lattice::max<std::uint32_t>(SCE::Forge::Saturating::sub<std::uint32_t>(timeout, spent), 1);
}

}  // namespace SCE::Generated::AlgorithmRemainingWait

#endif  // SCE_FORGE_ALGORITHM_REMAINING_WAIT_H
