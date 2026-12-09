// SCE-GENERATED — DO NOT EDIT
// source-hash: bab1e5ca3a264497b51a6fb8eebfe49549f09980ed2795892857b46b8af27078
// source: sce:std/mesh/ordering_gap_end.scxml
// SCE-MAP: ordering_gap_end.scxml:21 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `OrderingGapEnd`, a file of the
// module that calls it: a call is qualified by the enum
// (`OrderingGapEnd.orderingGapEnd(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_OrderingGapEnd_bab1e5ca3a264497 {}

public enum OrderingGapEnd {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xbab1e5ca3a264497

    public static func orderingGapEnd(_ pending: [OrderingSlotPayload], _ next: UInt64, _ now: Int64, _ timeoutMs: Int64) throws(AlgorithmError) -> UInt64 {
        var resume: UInt64 = next
        var first: Bool = true
        for slot in pending {
            if (try Checked.and(first && slot.seq != next, { () throws(AlgorithmError) -> Bool in (try Checked.sub(now, slot.arrivedAtMs)) >= timeoutMs })) {
                resume = slot.seq
            }
            first = false
        }
        return resume
    }
}
