// SCE-MAP: algorithm_remaining_wait:12 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `algorithm_remaining_wait`, no instance state. `bytes`
// parameters lower to `[]byte` (RFC §synth-5-J-5 emitter table).

package algorithm_remaining_wait

import (
	scealgorithm "github.com/newmassrael/sce-forge-runtime/algorithm"
)

func AlgorithmRemainingWait(timeout uint32, spent uint32) uint32 {
    return max(scealgorithm.SaturatingSubUint32(timeout, spent), 1)
}
