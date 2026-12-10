// SCE-GENERATED — DO NOT EDIT
// source-hash: 149d29e5a6fb9b699a3c8bed9a59b7d09d416ce7dd7049dfb2811f577c5b6105
// source: sce:std/merge/mv_value_keep.scxml
// SCE-MAP: mv_value_keep.scxml:22 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `MvValueKeep`, a file of the
// module that calls it: a call is qualified by the enum
// (`MvValueKeep.mvValueKeep(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_MvValueKeep_149d29e5a6fb9b69 {}

public enum MvValueKeep {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x149d29e5a6fb9b69

    public static func mvValueKeep(_ values: [MvValuePayload], _ held: MvValuePayload) throws(AlgorithmError) -> [MvValuePayload] {
        var out: [MvValuePayload] = []
        out.reserveCapacity(512)
        var there: Bool = false
        for v in values {
            if v.id == held.id && v.field == held.field && v.wallTime == held.wallTime && v.counter == held.counter && v.nodeId == held.nodeId {
                there = true
            }
            try Checked.append(&out, 512, v)
        }
        if !there {
            try Checked.append(&out, 512, held)
        }
        return out
    }
}
