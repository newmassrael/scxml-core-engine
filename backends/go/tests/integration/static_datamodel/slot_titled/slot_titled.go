// SCE-GENERATED — DO NOT EDIT
// source-hash: 8a8d51f66972f20c8b3224f811f7202348cf6401f57604c855442187ac1784ba
// source: algorithm_slot_titled.scxml
// SCE-MAP: algorithm_slot_titled.scxml:9 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `slot_titled`, no instance state. `bytes`
// parameters lower to `[]byte` (RFC §synth-5-J-5 emitter table).

package slot_titled

import (
	sce_text_slot "github.com/newmassrael/sce-go-tests/integration/static_datamodel/text_slot"
)

// SceDocumentDigest is the digest of the document this unit is generated from
// (docs/adr/0174): a unit that names this one by its path is held to it.
const SceDocumentDigest uint64 = 0x8a8d51f66972f20c

func SlotTitled(title string, slots []sce_text_slot.TextSlotPayload) bool {
    var found bool = false
    for _, s := range slots {
        if (s.Text == title) {
            found = true;
        }
    }
    return found
}
