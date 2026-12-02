// SCE-GENERATED — DO NOT EDIT
// source-hash: 08b6e0b9422b77354c4292c4e53fbcdd34e212914df04ecdfc8f4dbf30aa9835
// source: sce:std/merge/orset_contains.scxml
// SCE-MAP: orset_contains.scxml:10 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `OrsetContains`, a file of the
// module that calls it: a call is qualified by the enum
// (`OrsetContains.orsetContains(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_OrsetContains_08b6e0b9422b7735 {}

public enum OrsetContains {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x08b6e0b9422b7735

    public static func orsetContains(_ live: [OrsetEntryPayload], _ element: UInt64) -> Bool {
        var found: Bool = false
        for x in live {
            if x.element == element {
                found = true
            }
        }
        return found
    }
}
