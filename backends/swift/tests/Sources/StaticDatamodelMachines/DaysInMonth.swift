// SCE-GENERATED — DO NOT EDIT
// source-hash: 1d284add9c56dfcfd1ba82887bb50a667789bc808f1514188ec3064cd27bcc6c
// source: sce:std/time/days_in_month.scxml
// SCE-MAP: days_in_month.scxml:16 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `DaysInMonth`, a file of the
// module that calls it: a call is qualified by the enum
// (`DaysInMonth.daysInMonth(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_DaysInMonth_1d284add9c56dfcf {}

public enum DaysInMonth {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x1d284add9c56dfcf

    public static func daysInMonth(_ year: Int32, _ month: UInt8) throws(AlgorithmError) -> UInt8 {
        if !(month >= 1 && month <= 12) {
            throw AlgorithmError.precondition
        }
        if month == 2 {
            if IsLeapYear.isLeapYear(year) {
                return 29
            }
            return 28
        }
        if month == 4 || month == 6 || month == 9 || month == 11 {
            return 30
        }
        return 31
    }
}
