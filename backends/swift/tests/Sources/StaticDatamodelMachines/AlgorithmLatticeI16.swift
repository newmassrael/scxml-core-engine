// SCE-GENERATED — DO NOT EDIT
// source-hash: e4aa9ce2415e5704359982c0c984326e8e85042c8d6dddfe5ad5542809bfdd36
// source: algorithm_lattice_i16.scxml
// SCE-MAP: algorithm_lattice_i16.scxml:15 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `AlgorithmLatticeI16`, a file of the
// module that calls it: a call is qualified by the enum
// (`AlgorithmLatticeI16.algorithmLatticeI16(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_AlgorithmLatticeI16_e4aa9ce2415e5704 {}

public enum AlgorithmLatticeI16 {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xe4aa9ce2415e5704

    public static func algorithmLatticeI16(_ a: Int32, _ b: Int32, _ op: UInt8) -> Int32 {
        var r: Int16 = 0
        if a >= -32768 && a <= 32767 && b >= -32768 && b <= 32767 {
            let x: Int16 = Int16(truncatingIfNeeded: a)
            let y: Int16 = Int16(truncatingIfNeeded: b)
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
