// SCE-GENERATED — DO NOT EDIT
// source-hash: e23c7d04d65b9949d345f67d5caf2a736051ec23e30ac28859085ee3594b6926
// source: algorithm_item_status_count.scxml
// SCE-MAP: algorithm_item_status_count.scxml:8 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `ItemStatusCount`, a file of the
// module that calls it: a call is qualified by the enum
// (`ItemStatusCount.itemStatusCount(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_ItemStatusCount_e23c7d04d65b9949 {}

public enum ItemStatusCount {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xe23c7d04d65b9949

    public static func itemStatusCount(_ items: [SchemaItemPayload], _ status: EnumItemStatus) throws(AlgorithmError) -> UInt32 {
        var count: UInt32 = 0
        for e in items {
            if e.status == status {
                count = (try Checked.add(count, 1))
            }
        }
        return count
    }
}
