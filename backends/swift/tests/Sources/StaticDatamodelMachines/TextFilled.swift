// SCE-GENERATED — DO NOT EDIT
// source-hash: b1c6a783e5ca66039dfcc8e38bb3da69695d5e16795b100efb61c39d9d06dfa3
// source: algorithm_text_filled.scxml
// SCE-MAP: algorithm_text_filled.scxml:7 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `TextFilled`, a file of the
// module that calls it: a call is qualified by the enum
// (`TextFilled.textFilled(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_TextFilled_b1c6a783e5ca6603 {}

public enum TextFilled {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xb1c6a783e5ca6603

    public static func textFilled(_ text: String) -> Bool {
        return !text.utf8.elementsEqual("".utf8)
    }
}
