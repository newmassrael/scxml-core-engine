// SCE-GENERATED — DO NOT EDIT
// source-hash: 57bc7fadb8250cf57b5ecd0bf8a0d076f8f3ddefafccacb56e2a126a1efd76de
// source: event_latest.scxml
// SCE-MAP: event_latest.scxml:10 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `EventLatest`, a file of the
// module that calls it: a call is qualified by the enum
// (`EventLatest.eventLatest(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_EventLatest_57bc7fadb8250cf5 {}

public enum EventLatest {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x57bc7fadb8250cf5

    public static func eventLatest(_ values: [MvValuePayload], _ id: UInt64, _ field: UInt64, _ none: Int64) -> Int64 {
        var found: Bool = false
        var bestWall: Int64 = 0
        var bestCounter: UInt32 = 0
        var bestNode: UInt64 = 0
        var best: Int64 = none
        for v in values {
            if v.id == id && v.field == field && (!found || EventLater.eventLater(v.wallTime, v.counter, v.nodeId, bestWall, bestCounter, bestNode)) {
                found = true
                bestWall = v.wallTime
                bestCounter = v.counter
                bestNode = v.nodeId
                best = v.value
            }
        }
        return best
    }
}
