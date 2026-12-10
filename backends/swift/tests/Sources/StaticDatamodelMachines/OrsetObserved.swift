// SCE-GENERATED — DO NOT EDIT
// source-hash: a2ddf03518526ae07d01ae2c6638be5e0d5f30c51c84f945804f55a39d9a4f58
// source: sce:std/merge/orset_observed.scxml
// SCE-MAP: orset_observed.scxml:15 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `OrsetObserved`, a file of the
// module that calls it: a call is qualified by the enum
// (`OrsetObserved.orsetObserved(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_OrsetObserved_a2ddf03518526ae0 {}

public enum OrsetObserved {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xa2ddf03518526ae0

    public static func orsetObserved(_ live: [OrsetEntryPayload], _ element: UInt64) throws(AlgorithmError) -> [OrsetEntryPayload] {
        var out: [OrsetEntryPayload] = []
        out.reserveCapacity(1024)
        for x in live {
            if x.element == element {
                try Checked.append(&out, 1024, x)
            }
        }
        return out
    }
}
