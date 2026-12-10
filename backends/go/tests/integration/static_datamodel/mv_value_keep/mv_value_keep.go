// SCE-GENERATED — DO NOT EDIT
// source-hash: 149d29e5a6fb9b699a3c8bed9a59b7d09d416ce7dd7049dfb2811f577c5b6105
// source: sce:std/merge/mv_value_keep.scxml
// SCE-MAP: mv_value_keep.scxml:22 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `mv_value_keep`, no instance state. `bytes`
// parameters lower to `[]byte` (RFC §synth-5-J-5 emitter table).

package mv_value_keep

import (
	scealgorithm "github.com/newmassrael/sce-forge-runtime/algorithm"
	sce_mv_value "github.com/newmassrael/sce-go-tests/integration/static_datamodel/mv_value"
)

// SceDocumentDigest is the digest of the document this unit is generated from
// (docs/adr/0174): a unit that names this one by its path is held to it.
const SceDocumentDigest uint64 = 0x149d29e5a6fb9b69

func MvValueKeep(values []sce_mv_value.MvValuePayload, held sce_mv_value.MvValuePayload) (sceValue []sce_mv_value.MvValuePayload, sceErr error) {
    // SCE_FORGE.md §3.4.1: each checked operation records a failure here, and
    // the statement around it returns it before the next statement runs.
    var sceFailure scealgorithm.Failure
    out := make([]sce_mv_value.MvValuePayload, 0, 512)
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    var there bool = false
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    for _, v := range values {
        if sceCond2 := v.Id == held.Id && v.Field == held.Field && v.WallTime == held.WallTime && v.Counter == held.Counter && v.NodeId == held.NodeId; sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        } else if sceCond2 {
            there = true;
            if sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            }
        }
        out = scealgorithm.Append(&sceFailure, out, 512, v)
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
    }
    if sceCond1 := !there; sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    } else if sceCond1 {
        out = scealgorithm.Append(&sceFailure, out, 512, held)
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
    }
    {
        var sceReturned []sce_mv_value.MvValuePayload = out
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        return sceReturned, nil
    }
}
