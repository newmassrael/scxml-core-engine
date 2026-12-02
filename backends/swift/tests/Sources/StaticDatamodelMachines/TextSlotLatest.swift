// SCE-GENERATED — DO NOT EDIT
// source-hash: ffaa190a07e30df25d3080cb0ae2b255b15e12109f4d095a6651dc58c3ed152a
// source: sce:std/text/text_slot_latest.scxml
// SCE-MAP: text_slot_latest.scxml:18 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `TextSlotLatest`, a file of the
// module that calls it: a call is qualified by the enum
// (`TextSlotLatest.textSlotLatest(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_TextSlotLatest_ffaa190a07e30df2 {}

public enum TextSlotLatest {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xffaa190a07e30df2

    public static func textSlotLatest(_ a: TextSlotPayload, _ b: TextSlotPayload) -> TextSlotPayload {
        var out: TextSlotPayload = TextSlotPayload(slot: a.slot, version: a.version, text: a.text)
        if b.version > a.version {
            out.version = b.version
            if !b.text.utf8.elementsEqual(a.text.utf8) {
                out.text = b.text
            }
        }
        return out
    }
}
