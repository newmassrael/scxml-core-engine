// SCE-GENERATED — DO NOT EDIT
// source-hash: 69565dfa792854ac0485d0d2af691cd4d4b00f6cd4f6794f73c7dbe408001168
// source: algorithm_id_before.scxml
// SCE-MAP: algorithm_id_before.scxml:12 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `IdBefore`, a file of the
// module that calls it: a call is qualified by the enum
// (`IdBefore.idBefore(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_IdBefore_69565dfa792854ac {}

public enum IdBefore {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x69565dfa792854ac

    public static func idBefore(_ a: UInt32, _ b: UInt32) -> Bool {
        return a < b
    }
}
