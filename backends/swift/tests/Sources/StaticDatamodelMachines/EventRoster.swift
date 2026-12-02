// SCE-GENERATED — DO NOT EDIT
// source-hash: 3cddce7af437606ca21e2ae633d8f99b588c204b8215299750b257f6b94f5dd1
// source: event_roster.scxml
// SCE-MAP: event_roster.scxml:10 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `EventRoster`, a file of the
// module that calls it: a call is qualified by the enum
// (`EventRoster.eventRoster(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_EventRoster_3cddce7af437606c {}

public enum EventRoster {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x3cddce7af437606c

    public static func eventRoster(_ roster: [EventMemberPayload], _ node: UInt64, _ role: UInt8) throws(AlgorithmError) -> [EventMemberPayload] {
        var out: [EventMemberPayload] = []
        out.reserveCapacity(64)
        for m in roster {
            if m.node != node {
                out.append(m)
            }
        }
        if role != 0 {
            let made: EventMemberPayload = EventMemberPayload(node: node, role: role)
            out.append(made)
        }
        return out
    }
}
