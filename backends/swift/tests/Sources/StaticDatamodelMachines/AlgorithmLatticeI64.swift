// SCE-GENERATED — DO NOT EDIT
// source-hash: 40adb567b05c33b1b1280ef1b6b15f9b986536b415eb3367acb07d8f5fc1fbc7
// source: algorithm_lattice_i64.scxml
// SCE-MAP: algorithm_lattice_i64.scxml:13 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `AlgorithmLatticeI64`, a file of the
// module that calls it: a call is qualified by the enum
// (`AlgorithmLatticeI64.algorithmLatticeI64(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_AlgorithmLatticeI64_40adb567b05c33b1 {}

public enum AlgorithmLatticeI64 {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x40adb567b05c33b1

    public static func algorithmLatticeI64(_ a: Int64, _ b: Int64, _ op: UInt8) -> Int64 {
        var r: Int64 = 0
        if op == 0 {
            r = Swift.max(a, b)
        }
        if op == 1 {
            r = Swift.min(a, b)
        }
        return r
    }
}
