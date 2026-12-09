// SCE-GENERATED — DO NOT EDIT
// source-hash: 7f5bed14f277c3181be39e3314a85f28e1516688c80a0462edf0fa89d060a5fb
// source: sce:std/merge/rga_remove.scxml
// SCE-MAP: rga_remove.scxml:20 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `RgaRemove`, a file of the
// module that calls it: a call is qualified by the enum
// (`RgaRemove.rgaRemove(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_RgaRemove_7f5bed14f277c318 {}

public enum RgaRemove {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x7f5bed14f277c318

    public static func rgaRemove(_ gone: [RgaGonePayload], _ removal: RgaGonePayload) throws(AlgorithmError) -> [RgaGonePayload] {
        var out: [RgaGonePayload] = []
        out.reserveCapacity(256)
        var held: Bool = false
        for g in gone {
            out.append(g)
            if g.key == removal.key {
                held = true
            }
        }
        if !held {
            out.append(removal)
        }
        return out
    }
}
