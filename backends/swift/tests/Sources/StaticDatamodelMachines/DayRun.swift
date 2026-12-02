// SCE-GENERATED — DO NOT EDIT
// source-hash: d071385f85089df3b6ffd3849cf2839568b5be41fbea564ef8710153fa2a0053
// source: algorithm_day_run.scxml
// SCE-MAP: algorithm_day_run.scxml:9 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `DayRun`, a file of the
// module that calls it: a call is qualified by the enum
// (`DayRun.dayRun(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_DayRun_d071385f85089df3 {}

public enum DayRun {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xd071385f85089df3

    public static func dayRun(_ first: UInt8, _ count: UInt8) throws(AlgorithmError) -> [UInt8] {
        var out: [UInt8] = []
        out.reserveCapacity(8)
        var i: UInt8 = 0
        while i < count {
            out.append((try Checked.add(first, i)))
            i = (try Checked.add(i, 1))
        }
        return out
    }
}
