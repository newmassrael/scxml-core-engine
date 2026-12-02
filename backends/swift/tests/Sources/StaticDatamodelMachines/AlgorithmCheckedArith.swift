// SCE-GENERATED — DO NOT EDIT
// source-hash: 04282505f35ed24c6f91a7e3e360752b3d663b8be667debba4f49a235c2fa332
// source: algorithm_checked_arith.scxml
// SCE-MAP: algorithm_checked_arith.scxml:18 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `AlgorithmCheckedArith`, a file of the
// module that calls it: a call is qualified by the enum
// (`AlgorithmCheckedArith.algorithmCheckedArith(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_AlgorithmCheckedArith_04282505f35ed24c {}

public enum AlgorithmCheckedArith {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x04282505f35ed24c

    public static func algorithmCheckedArith(_ a: Int32, _ b: Int32, _ op: UInt8) throws(AlgorithmError) -> Int32 {
        var r: Int32 = 0
        if op == 0 {
            r = (try Checked.add(a, b))
        }
        if op == 1 {
            r = (try Checked.sub(a, b))
        }
        if op == 2 {
            r = (try Checked.mul(a, b))
        }
        if op == 3 {
            r = (try Checked.div(a, b))
        }
        if op == 4 {
            r = (try Checked.rem(a, b))
        }
        if op == 5 {
            r = (try Checked.neg(a))
        }
        if op == 6 {
            r = Int32(try Checked.sub(op, 7))
        }
        return r
    }
}
