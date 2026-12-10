// SCE-GENERATED — DO NOT EDIT
// source-hash: 7876a4340b8b0b4833e170b0f8af45c29d73533398897063183dcc5fc7579991
// source: sce:std/shared/record_roster.scxml
// SCE-MAP: record_roster.scxml:14 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `record_roster`, no instance state. `bytes`
// parameters lower to `[]byte` (RFC §synth-5-J-5 emitter table).

package record_roster

import (
	scealgorithm "github.com/newmassrael/sce-forge-runtime/algorithm"
	sce_record_member "github.com/newmassrael/sce-go-tests/integration/static_datamodel/record_member"
)

// SceDocumentDigest is the digest of the document this unit is generated from
// (docs/adr/0174): a unit that names this one by its path is held to it.
const SceDocumentDigest uint64 = 0x7876a4340b8b0b48

func RecordRoster(roster []sce_record_member.RecordMemberPayload, node uint64, role uint8) (sceValue []sce_record_member.RecordMemberPayload, sceErr error) {
    // SCE_FORGE.md §3.4.1: each checked operation records a failure here, and
    // the statement around it returns it before the next statement runs.
    var sceFailure scealgorithm.Failure
    out := make([]sce_record_member.RecordMemberPayload, 0, 64)
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    for _, m := range roster {
        if sceCond2 := m.Node != node; sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        } else if sceCond2 {
            out = scealgorithm.Append(&sceFailure, out, 64, m)
            if sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            }
        }
    }
    if sceCond1 := role != 0; sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    } else if sceCond1 {
        made := sce_record_member.RecordMemberPayload{Node: node, Role: role}
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        out = scealgorithm.Append(&sceFailure, out, 64, made)
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
    }
    {
        var sceReturned []sce_record_member.RecordMemberPayload = out
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        return sceReturned, nil
    }
}
