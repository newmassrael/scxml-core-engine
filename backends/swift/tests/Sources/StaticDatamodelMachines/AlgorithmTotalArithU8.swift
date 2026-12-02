// SCE-GENERATED — DO NOT EDIT
// source-hash: 1de6a474b1e34d46ac8a03bec96f8f7404ef9c25eccc65228c6c1d35cea974f0
// source: algorithm_total_arith_u8.scxml
// SCE-MAP: algorithm_total_arith_u8.scxml:15 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `AlgorithmTotalArithU8`, a file of the
// module that calls it: a call is qualified by the enum
// (`AlgorithmTotalArithU8.algorithmTotalArithU8(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_AlgorithmTotalArithU8_1de6a474b1e34d46 {}

public enum AlgorithmTotalArithU8 {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x1de6a474b1e34d46

    public static func algorithmTotalArithU8(_ a: UInt8, _ b: UInt8, _ op: UInt8) -> UInt8 {
        var r: UInt8 = 0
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
