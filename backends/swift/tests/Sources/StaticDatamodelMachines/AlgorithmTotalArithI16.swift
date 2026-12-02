// SCE-GENERATED — DO NOT EDIT
// source-hash: b94f06a5a9dadde68e13f558fa376638005e4133ca18403ab5d956cbb14e2a52
// source: algorithm_total_arith_i16.scxml
// SCE-MAP: algorithm_total_arith_i16.scxml:17 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `AlgorithmTotalArithI16`, a file of the
// module that calls it: a call is qualified by the enum
// (`AlgorithmTotalArithI16.algorithmTotalArithI16(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_AlgorithmTotalArithI16_b94f06a5a9dadde6 {}

public enum AlgorithmTotalArithI16 {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xb94f06a5a9dadde6

    public static func algorithmTotalArithI16(_ a: Int32, _ b: Int32, _ op: UInt8) -> Int32 {
        var r: Int16 = 0
        if a >= -32768 && a <= 32767 && b >= -32768 && b <= 32767 {
            let x: Int16 = Int16(truncatingIfNeeded: a)
            let y: Int16 = Int16(truncatingIfNeeded: b)
            if op == 0 {
                r = Wrapping.add(x, y)
            }
            if op == 1 {
                r = Wrapping.sub(x, y)
            }
            if op == 2 {
                r = Wrapping.mul(x, y)
            }
            if op == 3 {
                r = Wrapping.neg(x)
            }
            if op == 4 {
                r = Saturating.add(x, y)
            }
            if op == 5 {
                r = Saturating.sub(x, y)
            }
            if op == 6 {
                r = Saturating.mul(x, y)
            }
            if op == 7 {
                r = Saturating.neg(x)
            }
        }
        return Int32(r)
    }
}
