// SCE-GENERATED — DO NOT EDIT
// source-hash: 6100ee202dd150e3023add2108fbc53698e27c26e1c79779acd4b9abed44fe02
// source: sce:std/time/second_of_day.scxml
// SCE-MAP: second_of_day.scxml:18 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `SecondOfDay`, a file of the
// module that calls it: a call is qualified by the enum
// (`SecondOfDay.secondOfDay(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_SecondOfDay_6100ee202dd150e3 {}

public enum SecondOfDay {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x6100ee202dd150e3

    public static func secondOfDay(_ seconds: Int64) -> Int32 {
        let r: Int64 = seconds % 86400
        let s: Int64 = r < 0 ? r + 86400 : r
        return Int32(truncatingIfNeeded: s)
    }
}
