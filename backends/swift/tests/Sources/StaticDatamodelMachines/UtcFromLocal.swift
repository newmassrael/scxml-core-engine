// SCE-GENERATED — DO NOT EDIT
// source-hash: 581134fd2ffef078241f039314004756317886354f614e98ca03fb826253a68d
// source: sce:std/time/utc_from_local.scxml
// SCE-MAP: utc_from_local.scxml:30 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `UtcFromLocal`, a file of the
// module that calls it: a call is qualified by the enum
// (`UtcFromLocal.utcFromLocal(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_UtcFromLocal_581134fd2ffef078 {}

public enum UtcFromLocal {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x581134fd2ffef078

    public static func utcFromLocal(_ starts: [Int64], _ offsets: [Int32], _ local: Int64) throws(AlgorithmError) -> Int64 {
        if !(starts.count == offsets.count && starts.count > 0) {
            throw AlgorithmError.precondition
        }
        if !((try Checked.sub(local, Int64(offsets[0]))) >= starts[0]) {
            throw AlgorithmError.precondition
        }
        let n: UInt32 = UInt32(truncatingIfNeeded: starts.count)
        var k: UInt32 = 0
        var before: Int64 = 0
        for start in starts {
            if k > 0 {
                if !(start > before) {
                    throw AlgorithmError.precondition
                }
            }
            let u: Int64 = (try Checked.sub(local, Int64(try Checked.at(offsets, k))))
            if (try Checked.and(u >= start, { () throws(AlgorithmError) -> Bool in try Checked.or((try Checked.add(k, 1)) == n, { () throws(AlgorithmError) -> Bool in u < (try Checked.at(starts, try Checked.add(k, 1))) }) })) {
                return u
            }
            before = start
            k = (try Checked.add(k, 1))
        }
        var g: UInt32 = 0
        for gapStart in starts {
            if g > 0 {
                let early: Int64 = (try Checked.sub(local, Int64(try Checked.at(offsets, g - 1))))
                if (try Checked.and(early >= gapStart, { () throws(AlgorithmError) -> Bool in (try Checked.sub(local, Int64(try Checked.at(offsets, g)))) < gapStart })) {
                    return early
                }
            }
            g = (try Checked.add(g, 1))
        }
        if !(false) {
            throw AlgorithmError.precondition
        }
        return 0
    }
}
