// SCE-GENERATED — DO NOT EDIT
// source-hash: 5bde8e8e8074ad7056159ea117badc6e1c3663a0275a473acbf0b12a9059f307
// source: sce:std/merge/orset_live.scxml
// SCE-MAP: orset_live.scxml:31 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `OrsetLive`, a file of the
// module that calls it: a call is qualified by the enum
// (`OrsetLive.orsetLive(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_OrsetLive_5bde8e8e8074ad70 {}

public enum OrsetLive {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x5bde8e8e8074ad70

    public static func orsetLive(_ adds: [OrsetEntryPayload], _ tombstones: [OrsetEntryPayload]) throws(AlgorithmError) -> [OrsetEntryPayload] {
        var out: [OrsetEntryPayload] = []
        out.reserveCapacity(1024)
        for x in adds {
            var removed: Bool = false
            for t in tombstones {
                if t.element == x.element && t.wallTime == x.wallTime && t.counter == x.counter && t.nodeId == x.nodeId {
                    removed = true
                }
            }
            if !removed {
                try Checked.append(&out, 1024, x)
            }
        }
        return out
    }
}
