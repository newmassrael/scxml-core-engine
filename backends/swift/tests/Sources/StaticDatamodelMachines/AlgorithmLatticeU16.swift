// SCE-GENERATED — DO NOT EDIT
// source-hash: a47dc38c69e24e8c035e954b2e782d859862a1f1a7db6a12957f559a8f4e0ee1
// source: algorithm_lattice_u16.scxml
// SCE-MAP: algorithm_lattice_u16.scxml:13 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `AlgorithmLatticeU16`, a file of the
// module that calls it: a call is qualified by the enum
// (`AlgorithmLatticeU16.algorithmLatticeU16(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_AlgorithmLatticeU16_a47dc38c69e24e8c {}

public enum AlgorithmLatticeU16 {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xa47dc38c69e24e8c

    public static func algorithmLatticeU16(_ a: UInt16, _ b: UInt16, _ op: UInt8) -> UInt16 {
        var r: UInt16 = 0
        if op == 0 {
            r = Swift.max(a, b)
        }
        if op == 1 {
            r = Swift.min(a, b)
        }
        return r
    }
}
