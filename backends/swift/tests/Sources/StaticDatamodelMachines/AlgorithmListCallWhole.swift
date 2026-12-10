// SCE-GENERATED — DO NOT EDIT
// source-hash: e01ba2dbb588caaa6e0a1de77cbf30548fde43aa97afe79c228250ce81e0d6d4
// source: algorithm_list_call_whole.scxml
// SCE-MAP: algorithm_list_call_whole.scxml:19 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `AlgorithmListCallWhole`, a file of the
// module that calls it: a call is qualified by the enum
// (`AlgorithmListCallWhole.algorithmListCallWhole(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_AlgorithmListCallWhole_e01ba2dbb588caaa {}

public enum AlgorithmListCallWhole {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xe01ba2dbb588caaa

    public static func algorithmListCallWhole(_ xs: [Int32], _ limit: Int32) throws(AlgorithmError) -> [Int32] {
        var out: [Int32] = []
        out.reserveCapacity(4)
        var kept: [Int32] = []
        kept.reserveCapacity(4)
        kept = (try AlgorithmListBelow.algorithmListBelow(xs, limit))
        out = (try AlgorithmListBelow.algorithmListBelow(kept, 0))
        if (try Checked.and(out.count < 4, { () throws(AlgorithmError) -> Bool in (try AlgorithmListParamSum.algorithmListParamSum(kept)) > 10 })) {
            try Checked.append(&out, 4, 99)
        }
        return out
    }
}
