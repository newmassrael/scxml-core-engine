// SCE-GENERATED — DO NOT EDIT
// source-hash: f61617a315e438c49220c11a6c596297f6695074af4d8ac5e58d883cf32c521d
// source: algorithm_list_param_sum.scxml
// SCE-MAP: algorithm_list_param_sum.scxml:11 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `AlgorithmListParamSum`, a file of the
// module that calls it: a call is qualified by the enum
// (`AlgorithmListParamSum.algorithmListParamSum(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_AlgorithmListParamSum_f61617a315e438c4 {}

public enum AlgorithmListParamSum {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xf61617a315e438c4

    public static func algorithmListParamSum(_ xs: [Int32]) throws(AlgorithmError) -> Int64 {
        var s: Int64 = 0
        for x in xs {
            s = (try Checked.add(s, Int64(x)))
        }
        let n: UInt32 = UInt32(truncatingIfNeeded: xs.count)
        if n > 0 {
            s = (try Checked.add(s, Int64(try Checked.at(xs, try Checked.sub(n, 1)))))
        }
        return s
    }
}
