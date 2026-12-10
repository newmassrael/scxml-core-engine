// SCE-GENERATED — DO NOT EDIT
// source-hash: fcfd9366df67a95ebff7d438ea382061c627f5468a40b5b6e6adcadb38ee64ed
// source: sce:std/merge/mv_value_drop.scxml
// SCE-MAP: mv_value_drop.scxml:16 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `MvValueDrop`, a file of the
// module that calls it: a call is qualified by the enum
// (`MvValueDrop.mvValueDrop(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_MvValueDrop_fcfd9366df67a95e {}

public enum MvValueDrop {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xfcfd9366df67a95e

    public static func mvValueDrop(_ values: [MvValuePayload], _ gone: MvValuePayload) throws(AlgorithmError) -> [MvValuePayload] {
        var out: [MvValuePayload] = []
        out.reserveCapacity(512)
        for v in values {
            if v.id != gone.id || v.field != gone.field || v.wallTime != gone.wallTime || v.counter != gone.counter || v.nodeId != gone.nodeId {
                try Checked.append(&out, 512, v)
            }
        }
        return out
    }
}
