// SCE-GENERATED — DO NOT EDIT
// source-hash: ff56427c09e31cc24c05f307ce003d139da1a8bd26eda4454bc64ed0510d78ff
// source: sce:std/shared/register_values.scxml
// SCE-MAP: register_values.scxml:22 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `RegisterValues`, a file of the
// module that calls it: a call is qualified by the enum
// (`RegisterValues.registerValues(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_RegisterValues_ff56427c09e31cc2 {}

public enum RegisterValues {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xff56427c09e31cc2

    public static func registerValues(_ values: [MvValuePayload], _ id: UInt64, _ field: UInt64) throws(AlgorithmError) -> [MvValuePayload] {
        var out: [MvValuePayload] = []
        out.reserveCapacity(512)
        var started: Bool = false
        var lastWall: Int64 = 0
        var lastCounter: UInt32 = 0
        var lastNode: UInt64 = 0
        var remaining: UInt32 = 0
        for counted in values {
            if counted.id == id && counted.field == field {
                remaining = (try Checked.add(remaining, 1))
            }
        }
        while remaining > 0 {
            remaining = remaining - 1
            var chosen: Bool = false
            var bestWall: Int64 = 0
            var bestCounter: UInt32 = 0
            var bestNode: UInt64 = 0
            for v in values {
                if v.id == id && v.field == field && (!started || v.wallTime > lastWall || v.wallTime == lastWall && (v.counter > lastCounter || v.counter == lastCounter && v.nodeId > lastNode)) && (!chosen || v.wallTime < bestWall || v.wallTime == bestWall && (v.counter < bestCounter || v.counter == bestCounter && v.nodeId < bestNode)) {
                    chosen = true
                    bestWall = v.wallTime
                    bestCounter = v.counter
                    bestNode = v.nodeId
                }
            }
            if chosen {
                for w in values {
                    if w.id == id && w.field == field && w.wallTime == bestWall && w.counter == bestCounter && w.nodeId == bestNode {
                        try Checked.append(&out, 512, w)
                    }
                }
                started = true
                lastWall = bestWall
                lastCounter = bestCounter
                lastNode = bestNode
            } else {
                remaining = 0
            }
        }
        return out
    }
}
