// SCE-GENERATED — DO NOT EDIT
// source-hash: 3c5be86fd87f1922f960d3f0c12d990efac6572f0c54099edeca529f2094faa1
// source: sce:std/sync/changes_since.scxml
// SCE-MAP: changes_since.scxml:37 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `ChangesSince`, a file of the
// module that calls it: a call is qualified by the enum
// (`ChangesSince.changesSince(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_ChangesSince_3c5be86fd87f1922 {}

public enum ChangesSince {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x3c5be86fd87f1922

    public static func changesSince(_ log: [ChangeEntryPayload], _ since: UInt64, _ current: UInt64, _ lowWater: UInt64, _ limit: UInt32) throws(AlgorithmError) -> [ChangeEntryPayload] {
        if !(since >= lowWater && since <= current) {
            throw AlgorithmError.precondition
        }
        if !(limit >= 1 && limit <= 256) {
            throw AlgorithmError.precondition
        }
        var out: [ChangeEntryPayload] = []
        out.reserveCapacity(256)
        var taken: UInt32 = 0
        var prevToken: UInt64 = 0
        var i: UInt32 = 0
        for e in log {
            if !(e.token >= prevToken && e.op >= 1 && e.op <= 3) {
                throw AlgorithmError.precondition
            }
            prevToken = e.token
            if e.token >= since && taken < limit {
                var superseded: Bool = false
                var j: UInt32 = 0
                for f in log {
                    if j > i && f.item == e.item {
                        superseded = true
                    }
                    j = (try Checked.add(j, 1))
                }
                if !superseded {
                    try Checked.append(&out, 256, e)
                    taken = taken + 1
                }
            }
            i = (try Checked.add(i, 1))
        }
        return out
    }
}
