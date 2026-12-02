// SCE-GENERATED — DO NOT EDIT
// source-hash: e9563be1f4ee546d4c297c7a7ec5edf4e29405d683e3cd5b59753f2aa2749da9
// source: algorithm_total_arith_u64.scxml
// SCE-MAP: algorithm_total_arith_u64.scxml:16 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `AlgorithmTotalArithU64`, a file of the
// module that calls it: a call is qualified by the enum
// (`AlgorithmTotalArithU64.algorithmTotalArithU64(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_AlgorithmTotalArithU64_e9563be1f4ee546d {}

public enum AlgorithmTotalArithU64 {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xe9563be1f4ee546d

    public static func algorithmTotalArithU64(_ a: UInt64, _ b: UInt64, _ op: UInt8) -> UInt64 {
        var r: UInt64 = 0
        if op == 0 {
            r = Wrapping.add(a, b)
        }
        if op == 1 {
            r = Wrapping.sub(a, b)
        }
        if op == 2 {
            r = Wrapping.mul(a, b)
        }
        if op == 3 {
            r = Wrapping.neg(a)
        }
        if op == 4 {
            r = Saturating.add(a, b)
        }
        if op == 5 {
            r = Saturating.sub(a, b)
        }
        if op == 6 {
            r = Saturating.mul(a, b)
        }
        return r
    }
}
