// SCE-GENERATED — DO NOT EDIT
// source-hash: 24dcea9de13c4f3bbe7ea15cff8a22925693c0d82841f930c9da9dae1f7b5825
// source: sce:std/merge/orset_union.scxml
// SCE-MAP: orset_union.scxml:23 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `OrsetUnion`, a file of the
// module that calls it: a call is qualified by the enum
// (`OrsetUnion.orsetUnion(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_OrsetUnion_24dcea9de13c4f3b {}

public enum OrsetUnion {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x24dcea9de13c4f3b

    public static func orsetUnion(_ a: [OrsetEntryPayload], _ b: [OrsetEntryPayload]) throws(AlgorithmError) -> [OrsetEntryPayload] {
        var out: [OrsetEntryPayload] = []
        out.reserveCapacity(1024)
        for x in a {
            out.append(x)
        }
        for y in b {
            var held: Bool = false
            for z in a {
                if z.element == y.element && z.wallTime == y.wallTime && z.counter == y.counter && z.nodeId == y.nodeId {
                    held = true
                }
            }
            if !held {
                out.append(y)
            }
        }
        return out
    }
}
