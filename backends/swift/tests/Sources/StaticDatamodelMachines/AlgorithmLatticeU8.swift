// SCE-GENERATED — DO NOT EDIT
// source-hash: 3c6bd565cc78b6b495c7a057a0cf7f225da22a868e5c873c7f6e27d7d8fc6404
// source: algorithm_lattice_u8.scxml
// SCE-MAP: algorithm_lattice_u8.scxml:13 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `AlgorithmLatticeU8`, a file of the
// module that calls it: a call is qualified by the enum
// (`AlgorithmLatticeU8.algorithmLatticeU8(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_AlgorithmLatticeU8_3c6bd565cc78b6b4 {}

public enum AlgorithmLatticeU8 {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x3c6bd565cc78b6b4

    public static func algorithmLatticeU8(_ a: UInt8, _ b: UInt8, _ op: UInt8) -> UInt8 {
        var r: UInt8 = 0
        if op == 0 {
            r = Swift.max(a, b)
        }
        if op == 1 {
            r = Swift.min(a, b)
        }
        return r
    }
}
