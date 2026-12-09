// SCE-GENERATED — DO NOT EDIT
// source-hash: 51df8b36b905dbf287e54bd63d6fd36d378d4039eada503e63188d5eefa0c1ac
// source: algorithm_goal_undated.scxml
// SCE-MAP: algorithm_goal_undated.scxml:6 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `GoalUndated`, a file of the
// module that calls it: a call is qualified by the enum
// (`GoalUndated.goalUndated(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_GoalUndated_51df8b36b905dbf2 {}

public enum GoalUndated {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x51df8b36b905dbf2

    public static func goalUndated(_ goals: [SchemaGoalPayload]) throws(AlgorithmError) -> UInt32 {
        var count: UInt32 = 0
        for g in goals {
            if g.day == nil {
                count = (try Checked.add(count, 1))
            }
        }
        return count
    }
}
