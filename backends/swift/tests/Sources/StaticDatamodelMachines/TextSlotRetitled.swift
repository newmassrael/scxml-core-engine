// SCE-GENERATED — DO NOT EDIT
// source-hash: 8efa6e5bdb979d7a72d99505a1b8e8df1cfdca1e9dcbc9650c45b201c9ec78ec
// source: sce:std/text/text_slot_retitled.scxml
// SCE-MAP: text_slot_retitled.scxml:16 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `TextSlotRetitled`, a file of the
// module that calls it: a call is qualified by the enum
// (`TextSlotRetitled.textSlotRetitled(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_TextSlotRetitled_8efa6e5bdb979d7a {}

public enum TextSlotRetitled {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x8efa6e5bdb979d7a

    public static func textSlotRetitled(_ slots: [TextSlotPayload]) throws(AlgorithmError) -> [TextSlotPayload] {
        var out: [TextSlotPayload] = []
        out.reserveCapacity(16)
        for s in slots {
            var shown: TextSlotPayload = TextSlotPayload(slot: s.slot, version: s.version, text: s.text)
            if s.text.utf8.elementsEqual("".utf8) {
                shown.text = "untitled"
            }
            out.append(shown)
        }
        return out
    }
}
