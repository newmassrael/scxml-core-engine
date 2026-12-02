// SCE-GENERATED — DO NOT EDIT
// source-hash: 69a664b7012055e961d1d99a9e74b9fe39d37d3600f896f2774ec7b8a02640eb
// source: algorithm_lattice_u32.scxml
// SCE-MAP: algorithm_lattice_u32.scxml:13 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `AlgorithmLatticeU32`, a file of the
// module that calls it: a call is qualified by the enum
// (`AlgorithmLatticeU32.algorithmLatticeU32(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_AlgorithmLatticeU32_69a664b7012055e9 {}

public enum AlgorithmLatticeU32 {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x69a664b7012055e9

    public static func algorithmLatticeU32(_ a: UInt32, _ b: UInt32, _ op: UInt8) -> UInt32 {
        var r: UInt32 = 0
        if op == 0 {
            r = Swift.max(a, b)
        }
        if op == 1 {
            r = Swift.min(a, b)
        }
        return r
    }
}
