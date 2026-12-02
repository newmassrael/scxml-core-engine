// SCE-GENERATED — DO NOT EDIT
// source-hash: 9745185f36d37097be289a089cceed375468aa0d43978b2d17cbeb9ac556d1d8
// source: algorithm_total_arith_u32.scxml
// SCE-MAP: algorithm_total_arith_u32.scxml:16 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `AlgorithmTotalArithU32`, a file of the
// module that calls it: a call is qualified by the enum
// (`AlgorithmTotalArithU32.algorithmTotalArithU32(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_AlgorithmTotalArithU32_9745185f36d37097 {}

public enum AlgorithmTotalArithU32 {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x9745185f36d37097

    public static func algorithmTotalArithU32(_ a: UInt32, _ b: UInt32, _ op: UInt8) -> UInt32 {
        var r: UInt32 = 0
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
