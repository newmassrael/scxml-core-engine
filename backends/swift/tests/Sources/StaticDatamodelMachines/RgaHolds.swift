// SCE-GENERATED — DO NOT EDIT
// source-hash: 995aa9af16119aad2413608ffca7e4c3a15245ed15530d1557b2e45d41afce9d
// source: sce:std/merge/rga_holds.scxml
// SCE-MAP: rga_holds.scxml:15 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `RgaHolds`, a file of the
// module that calls it: a call is qualified by the enum
// (`RgaHolds.rgaHolds(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_RgaHolds_995aa9af16119aad {}

public enum RgaHolds {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x995aa9af16119aad

    public static func rgaHolds(_ nodes: [RgaNodePayload], _ key: UInt64) -> Bool {
        var found: Bool = false
        for n in nodes {
            if n.key == key {
                found = true
            }
        }
        return found
    }
}
