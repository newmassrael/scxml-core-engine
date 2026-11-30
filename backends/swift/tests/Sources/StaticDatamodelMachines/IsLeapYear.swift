// SCE-GENERATED — DO NOT EDIT
// source-hash: 54497e2f3acb2ee46795827aa0fdd300fd47f3e52997f5334cac38983dc64a7a
// source: sce:std/time/is_leap_year.scxml
// SCE-MAP: is_leap_year.scxml:15 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `IsLeapYear`, a file of the
// module that calls it: a call is qualified by the enum
// (`IsLeapYear.isLeapYear(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

public enum IsLeapYear {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x54497e2f3acb2ee4

    public static func isLeapYear(_ year: Int32) -> Bool {
        return year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
    }
}
