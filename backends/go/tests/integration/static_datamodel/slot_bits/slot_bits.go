// SCE-GENERATED — DO NOT EDIT
// source-hash: b3cd9f9d846e74a0e62fd5aa7cee12096f6c81385cec58b6391f247da5f93f86
// source: algorithm_slot_bits.scxml
// SCE-MAP: algorithm_slot_bits.scxml:9 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `slot_bits`, no instance state. `bytes`
// parameters lower to `[]byte` (RFC §synth-5-J-5 emitter table).

package slot_bits

import (
	scealgorithm "github.com/newmassrael/sce-forge-runtime/algorithm"
)

// SceDocumentDigest is the digest of the document this unit is generated from
// (docs/adr/0174): a unit that names this one by its path is held to it.
const SceDocumentDigest uint64 = 0xb3cd9f9d846e74a0

func SlotBits(first uint32, second uint32) (sceValue []uint32, sceErr error) {
    // SCE_FORGE.md §3.4.1: each checked operation records a failure here, and
    // the statement around it returns it before the next statement runs.
    var sceFailure scealgorithm.Failure
    if sceCond1 := !(first < 64 && second < 64); sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    } else if sceCond1 {
        return sceValue, scealgorithm.Precondition
    }
    var one uint32 = 1
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    var low uint32 = 0
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    var high uint32 = 0
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    if sceCond1 := first < 32; sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    } else if sceCond1 {
        low = low | one << (first % 32);
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
    } else {
        high = high | one << (first % 32);
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
    }
    if sceCond1 := second < 32; sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    } else if sceCond1 {
        low = low | one << (second % 32);
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
    } else {
        high = high | one << (second % 32);
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
    }
    out := make([]uint32, 0, 2)
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    out = scealgorithm.Append(&sceFailure, out, 2, uint32(low))
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    out = scealgorithm.Append(&sceFailure, out, 2, uint32(high))
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    {
        var sceReturned []uint32 = out
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        return sceReturned, nil
    }
}
