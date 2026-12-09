// SCE-GENERATED — DO NOT EDIT
// source-hash: 2083f32927ec0aacc0a8924fec2e0f5518c8a3ce47c8429ca3ea542d1b3b1cef
// source: sce:std/text/text_slot_holds.scxml
// SCE-MAP: text_slot_holds.scxml:14 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `TextSlotHolds`, a file of the
// module that calls it: a call is qualified by the enum
// (`TextSlotHolds.textSlotHolds(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_TextSlotHolds_2083f32927ec0aac {}

public enum TextSlotHolds {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x2083f32927ec0aac

    public static func textSlotHolds(_ slots: [TextSlotPayload], _ probe: TextSlotPayload) -> Bool {
        var found: Bool = false
        for s in slots {
            if s.slot == probe.slot && s.text.utf8.elementsEqual(probe.text.utf8) {
                found = true
            }
        }
        return found
    }
}
