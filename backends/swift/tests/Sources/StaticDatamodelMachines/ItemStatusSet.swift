// SCE-GENERATED — DO NOT EDIT
// source-hash: 3e282d33b6936c37d86e56a698ca6ef109801a8127015dbbe26964c760b1ccf8
// source: algorithm_item_status_set.scxml
// SCE-MAP: algorithm_item_status_set.scxml:9 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `ItemStatusSet`, a file of the
// module that calls it: a call is qualified by the enum
// (`ItemStatusSet.itemStatusSet(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_ItemStatusSet_3e282d33b6936c37 {}

public enum ItemStatusSet {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x3e282d33b6936c37

    public static func itemStatusSet(_ items: [SchemaItemPayload], _ id: UInt32, _ status: EnumItemStatus) throws(AlgorithmError) -> [SchemaItemPayload] {
        let moved: SchemaItemPayload = SchemaItemPayload(id: id, status: status)
        var out: [SchemaItemPayload] = []
        out.reserveCapacity(4)
        for e in items {
            if e.id == id {
                out.append(moved)
            } else {
                out.append(e)
            }
        }
        return out
    }
}
