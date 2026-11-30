// SCE-GENERATED — DO NOT EDIT
// source-hash: 05ba5d6948f2bec7ce57565d4b26b7a7c02c94799906494d859e5d8235c364b4
// source: sce:std/sync/sync_upload_outcome.scxml
// SCE-MAP: sync_upload_outcome.scxml:24 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `sync_upload_outcome`, no instance state. `bytes`
// parameters lower to `[]byte` (RFC §synth-5-J-5 emitter table).

package sync_upload_outcome

import (
	scealgorithm "github.com/newmassrael/sce-forge-runtime/algorithm"
)

// SceDocumentDigest is the digest of the document this unit is generated from
// (docs/adr/0174): a unit that names this one by its path is held to it.
const SceDocumentDigest uint64 = 0x05ba5d6948f2bec7

func SyncUploadOutcome(create bool, status int32, davError bool) (sceValue uint8, sceErr error) {
    // SCE_FORGE.md §3.4.1: each checked operation records a failure here, and
    // the statement around it returns it before the next statement runs.
    var sceFailure scealgorithm.Failure
    if sceCond1 := !(status >= 200 && status <= 599); sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    } else if sceCond1 {
        return sceValue, scealgorithm.Precondition
    }
    var outcome uint8 = 2
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    if sceCond1 := status < 300; sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    } else if sceCond1 {
        outcome = 0;
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
    }
    if sceCond1 := status == 403 || status == 412 || status == 409 && davError; sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    } else if sceCond1 {
        outcome = 1;
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
    }
    if sceCond1 := !create && (status == 404 || status == 410 || status == 409); sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    } else if sceCond1 {
        outcome = 1;
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
    }
    {
        var sceReturned uint8 = outcome
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        return sceReturned, nil
    }
}
