// SCE-GENERATED — DO NOT EDIT
// source-hash: ea491829ffcf2a978ef1507d8c664de06cd257d3bbc4d3016813d5a550b91b14
// source: algorithm_lattice_i8.scxml
// SCE-MAP: algorithm_lattice_i8.scxml:15 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `AlgorithmLatticeI8`, a file of the
// module that calls it: a call is qualified by the enum
// (`AlgorithmLatticeI8.algorithmLatticeI8(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_AlgorithmLatticeI8_ea491829ffcf2a97 {}

public enum AlgorithmLatticeI8 {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xea491829ffcf2a97

    public static func algorithmLatticeI8(_ a: Int32, _ b: Int32, _ op: UInt8) -> Int32 {
        var r: Int8 = 0
        if a >= -128 && a <= 127 && b >= -128 && b <= 127 {
            let x: Int8 = Int8(truncatingIfNeeded: a)
            let y: Int8 = Int8(truncatingIfNeeded: b)
            if op == 0 {
                r = Swift.max(x, y)
            }
            if op == 1 {
                r = Swift.min(x, y)
            }
        }
        return Int32(r)
    }
}
