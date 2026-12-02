// SCE-GENERATED — DO NOT EDIT
// source-hash: 9cd05c4ff1bc721d243e8db6c4a2dc3d3152d02ae04710b3754fe882a5c2313f
// source: sce:std/rate/gcra_admit.scxml
// SCE-MAP: gcra_admit.scxml:35 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `GcraAdmit`, a file of the
// module that calls it: a call is qualified by the enum
// (`GcraAdmit.gcraAdmit(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_GcraAdmit_9cd05c4ff1bc721d {}

public enum GcraAdmit {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x9cd05c4ff1bc721d

    public static func gcraAdmit(_ tat: Int64, _ now: Int64, _ cost: UInt32, _ interval: Int64, _ burst: UInt32) throws(AlgorithmError) -> GcraDecisionPayload {
        if !(cost >= 1 && interval >= 1 && burst >= 1 && cost <= burst) {
            throw AlgorithmError.precondition
        }
        let start: Int64 = tat > now ? tat : now
        let arrival: Int64 = (try Checked.add(start, try Checked.mul(Int64(cost), interval)))
        let limit: Int64 = (try Checked.add(now, try Checked.mul(Int64(burst), interval)))
        let decision: GcraDecisionPayload = GcraDecisionPayload(admitted: arrival <= limit, tat: arrival <= limit ? arrival : tat, retryAfter: arrival <= limit ? 0 : (try Checked.sub(arrival, limit)))
        return decision
    }
}
