// SCE-GENERATED — DO NOT EDIT
// source-hash: d139efb45351acfb5bdcfc11b51988976c69dea447aeeb3f94896d79c1ce8a34
// source: sce:std/merge/mv_value_holds.scxml
// SCE-MAP: mv_value_holds.scxml:13 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `MvValueHolds`, a file of the
// module that calls it: a call is qualified by the enum
// (`MvValueHolds.mvValueHolds(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_MvValueHolds_d139efb45351acfb {}

public enum MvValueHolds {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xd139efb45351acfb

    public static func mvValueHolds(_ values: [MvValuePayload], _ probe: MvValuePayload) -> Bool {
        var found: Bool = false
        for v in values {
            if v.id == probe.id && v.field == probe.field && v.wallTime == probe.wallTime && v.counter == probe.counter && v.nodeId == probe.nodeId {
                found = true
            }
        }
        return found
    }
}
