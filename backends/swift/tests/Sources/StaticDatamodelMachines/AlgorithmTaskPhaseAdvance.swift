// SCE-GENERATED — DO NOT EDIT
// source-hash: ef9b63475e0023ca754050d42b7ae1c66c7b47a6ec1518363a0b5f9729341b3e
// source: algorithm_task_phase_advance.scxml
// SCE-MAP: algorithm_task_phase_advance.scxml:12 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `AlgorithmTaskPhaseAdvance`, a file of the
// module that calls it: a call is qualified by the enum
// (`AlgorithmTaskPhaseAdvance.algorithmTaskPhaseAdvance(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_AlgorithmTaskPhaseAdvance_ef9b63475e0023ca {}

public enum AlgorithmTaskPhaseAdvance {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xef9b63475e0023ca

    public static func algorithmTaskPhaseAdvance(_ tasks: [EventSchemaTaskPayload]) throws(AlgorithmError) -> [EventSchemaTaskPayload] {
        var out: [EventSchemaTaskPayload] = []
        out.reserveCapacity(4)
        for t in tasks {
            var next: EventSchemaTaskPayload = EventSchemaTaskPayload(taskId: t.taskId, phase: t.phase)
            if t.phase == EnumTaskPhase.todo {
                next.phase = EnumTaskPhase.inReview
            } else {
                if t.phase != EnumTaskPhase.shipped {
                    next.phase = EnumTaskPhase.shipped
                }
            }
            out.append(next)
        }
        return out
    }
}
