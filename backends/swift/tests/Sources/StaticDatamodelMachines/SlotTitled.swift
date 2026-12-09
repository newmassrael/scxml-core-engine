// SCE-GENERATED — DO NOT EDIT
// source-hash: 8a8d51f66972f20c8b3224f811f7202348cf6401f57604c855442187ac1784ba
// source: algorithm_slot_titled.scxml
// SCE-MAP: algorithm_slot_titled.scxml:9 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `SlotTitled`, a file of the
// module that calls it: a call is qualified by the enum
// (`SlotTitled.slotTitled(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_SlotTitled_8a8d51f66972f20c {}

public enum SlotTitled {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x8a8d51f66972f20c

    public static func slotTitled(_ title: String, _ slots: [TextSlotPayload]) -> Bool {
        var found: Bool = false
        for s in slots {
            if s.text.utf8.elementsEqual(title.utf8) {
                found = true
            }
        }
        return found
    }
}
