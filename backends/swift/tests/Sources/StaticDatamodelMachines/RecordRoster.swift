// SCE-GENERATED — DO NOT EDIT
// source-hash: 7876a4340b8b0b4833e170b0f8af45c29d73533398897063183dcc5fc7579991
// source: sce:std/shared/record_roster.scxml
// SCE-MAP: record_roster.scxml:14 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `RecordRoster`, a file of the
// module that calls it: a call is qualified by the enum
// (`RecordRoster.recordRoster(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_RecordRoster_7876a4340b8b0b48 {}

public enum RecordRoster {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x7876a4340b8b0b48

    public static func recordRoster(_ roster: [RecordMemberPayload], _ node: UInt64, _ role: UInt8) throws(AlgorithmError) -> [RecordMemberPayload] {
        var out: [RecordMemberPayload] = []
        out.reserveCapacity(64)
        for m in roster {
            if m.node != node {
                try Checked.append(&out, 64, m)
            }
        }
        if role != 0 {
            let made: RecordMemberPayload = RecordMemberPayload(node: node, role: role)
            try Checked.append(&out, 64, made)
        }
        return out
    }
}
