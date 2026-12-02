// SCE-GENERATED — DO NOT EDIT
// source-hash: b16744d0912b7100dc6711c5146cef046c18a63781489e59626a440916ec336d
// source: algorithm_goal_day_sum.scxml
// SCE-MAP: algorithm_goal_day_sum.scxml:8 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `GoalDaySum`, a file of the
// module that calls it: a call is qualified by the enum
// (`GoalDaySum.goalDaySum(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_GoalDaySum_b16744d0912b7100 {}

public enum GoalDaySum {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xb16744d0912b7100

    public static func goalDaySum(_ goals: [SchemaGoalPayload], _ instead: Int64) throws(AlgorithmError) -> Int64 {
        var sum: Int64 = 0
        for g in goals {
            sum = (try Checked.add(sum, g.day ?? instead))
        }
        return sum
    }
}
