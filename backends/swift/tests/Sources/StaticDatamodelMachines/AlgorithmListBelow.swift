// SCE-GENERATED — DO NOT EDIT
// source-hash: 2d2d387422aa6b644caeae8dd2292d848bdc11807c3ccef169974aa061737458
// source: algorithm_list_below.scxml
// SCE-MAP: algorithm_list_below.scxml:15 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `AlgorithmListBelow`, a file of the
// module that calls it: a call is qualified by the enum
// (`AlgorithmListBelow.algorithmListBelow(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_AlgorithmListBelow_2d2d387422aa6b64 {}

public enum AlgorithmListBelow {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x2d2d387422aa6b64

    public static func algorithmListBelow(_ xs: [Int32], _ limit: Int32) throws(AlgorithmError) -> [Int32] {
        if !(limit > -1000) {
            throw AlgorithmError.precondition
        }
        var out: [Int32] = []
        out.reserveCapacity(4)
        for x in xs {
            if x < limit {
                try Checked.append(&out, 4, x)
            }
        }
        return out
    }
}
