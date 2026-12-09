// SCE-GENERATED — DO NOT EDIT
// source-hash: 6233c32af3a9f0c7f1b63a5f1820beb53457efd61082e6be65e8c1541346ef0c
// source: sce:std/merge/mv_value_holds.scxml
// SCE-MAP: mv_value_holds.scxml:13 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `mv_value_holds`, no instance state. `bytes`
// parameters lower to `[]byte` (RFC §synth-5-J-5 emitter table).

package mv_value_holds

import (
	sce_mv_value "github.com/newmassrael/sce-go-tests/integration/static_datamodel/mv_value"
)

// SceDocumentDigest is the digest of the document this unit is generated from
// (docs/adr/0174): a unit that names this one by its path is held to it.
const SceDocumentDigest uint64 = 0x6233c32af3a9f0c7

func MvValueHolds(values []sce_mv_value.MvValuePayload, probe sce_mv_value.MvValuePayload) bool {
    var found bool = false
    for _, v := range values {
        if (v.Id == probe.Id && v.Field == probe.Field && v.WallTime == probe.WallTime && v.Counter == probe.Counter && v.NodeId == probe.NodeId) {
            found = true;
        }
    }
    return found
}
