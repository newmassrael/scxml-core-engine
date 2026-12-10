// SCE-GENERATED — DO NOT EDIT
// source-hash: 956dcb289066b7ddd60295cad3ffef33a13b88bc8b46cd3bc002e55c40110032
// source: orset_union.scxml
// SCE-MAP: orset_union.scxml:23 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `OrsetUnionT1En6Uint32B13MergeEntries4`, a file of the
// module that calls it: a call is qualified by the enum
// (`OrsetUnionT1En6Uint32B13MergeEntries4.orsetUnionT1En6Uint32B13MergeEntries4(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_OrsetUnionT1En6Uint32B13MergeEntries4_956dcb289066b7dd {}

public enum OrsetUnionT1En6Uint32B13MergeEntries4 {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x956dcb289066b7dd

    public static func orsetUnionT1En6Uint32B13MergeEntries4(_ a: [OrsetEntryT1En6Uint32Payload], _ b: [OrsetEntryT1En6Uint32Payload]) throws(AlgorithmError) -> [OrsetEntryT1En6Uint32Payload] {
        var out: [OrsetEntryT1En6Uint32Payload] = []
        out.reserveCapacity(4)
        for x in a {
            try Checked.append(&out, 4, x)
        }
        for y in b {
            var held: Bool = false
            for z in a {
                if z.element == y.element && z.wallTime == y.wallTime && z.counter == y.counter && z.nodeId == y.nodeId {
                    held = true
                }
            }
            if !held {
                try Checked.append(&out, 4, y)
            }
        }
        return out
    }
}
