// SCE-GENERATED — DO NOT EDIT
// source-hash: b1c6a783e5ca66039dfcc8e38bb3da69695d5e16795b100efb61c39d9d06dfa3
// source: algorithm_text_filled.scxml
// SCE-MAP: algorithm_text_filled.scxml:7 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `text_filled`, no instance state. `bytes`
// parameters lower to `[]byte` (RFC §synth-5-J-5 emitter table).

package text_filled

// SceDocumentDigest is the digest of the document this unit is generated from
// (docs/adr/0174): a unit that names this one by its path is held to it.
const SceDocumentDigest uint64 = 0xb1c6a783e5ca6603

func TextFilled(text string) bool {
    return text != ""
}
