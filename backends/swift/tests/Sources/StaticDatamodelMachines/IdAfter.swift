// SCE-GENERATED — DO NOT EDIT
// source-hash: 4f8d6744f8e7a907927af93eec397e4b6b46ac5955c29ef9e282a5228fbeba0f
// source: algorithm_id_after.scxml
// SCE-MAP: algorithm_id_after.scxml:12 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `IdAfter`, a file of the
// module that calls it: a call is qualified by the enum
// (`IdAfter.idAfter(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_IdAfter_4f8d6744f8e7a907 {}

public enum IdAfter {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x4f8d6744f8e7a907

    public static func idAfter(_ a: UInt32, _ b: UInt32) -> Bool {
        return a > b
    }
}
