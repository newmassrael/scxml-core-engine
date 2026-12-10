// SCE-GENERATED — DO NOT EDIT
// source-hash: 6c4473e3fb08095d17bb38e5e8e814c6099b38fb0b0daceef01d1bb70966e6c3
// source: sce:std/merge/lww_write.scxml
// SCE-MAP: lww_write.scxml:23 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `LwwWrite`, a file of the
// module that calls it: a call is qualified by the enum
// (`LwwWrite.lwwWrite(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_LwwWrite_6c4473e3fb08095d {}

public enum LwwWrite {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x6c4473e3fb08095d

    public static func lwwWrite(_ cells: [LwwCellPayload], _ write: LwwCellPayload) throws(AlgorithmError) -> [LwwCellPayload] {
        var out: [LwwCellPayload] = []
        out.reserveCapacity(256)
        var held: Bool = false
        let incoming: HlcTimestampPayload = HlcTimestampPayload(wallTime: write.wallTime, counter: write.counter, nodeId: write.nodeId)
        for c in cells {
            if c.row == write.row && c.col == write.col {
                held = true
                let stored: HlcTimestampPayload = HlcTimestampPayload(wallTime: c.wallTime, counter: c.counter, nodeId: c.nodeId)
                if HlcCompare.hlcCompare(incoming, stored) > 0 {
                    try Checked.append(&out, 256, write)
                } else {
                    try Checked.append(&out, 256, c)
                }
            } else {
                try Checked.append(&out, 256, c)
            }
        }
        if !held {
            try Checked.append(&out, 256, write)
        }
        return out
    }
}
