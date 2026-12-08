// SCE-GENERATED — DO NOT EDIT
// source-hash: e0c69daf65eb90d07e7eaf1615c5f08d3d52cfe0996715b329e1b003ca5d6457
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
public enum SceDocumentDigest_UtcFromLocal_e0c69daf65eb90d0 {}

public enum UtcFromLocal {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xe0c69daf65eb90d0

    public static func utcFromLocal(_ starts: [Int64], _ offsets: [Int32], _ local: Int64) throws(AlgorithmError) -> Int64 {
        if !(starts.count == offsets.count && starts.count > 0) {
            throw AlgorithmError.precondition
        }
        if !((try Checked.sub(local, Int64(offsets[0]))) >= starts[0]) {
            throw AlgorithmError.precondition
        }
        let n: UInt32 = UInt32(truncatingIfNeeded: starts.count)
        var k: UInt32 = 0
        while k < n {
            if k > 0 {
                if !(starts[Int(k)] > starts[Int(k - 1)]) {
                    throw AlgorithmError.precondition
                }
            }
            let u: Int64 = (try Checked.sub(local, Int64(offsets[Int(k)])))
            if u >= starts[Int(k)] && (k + 1 == n || u < starts[Int(k + 1)]) {
                return u
            }
            k = k + 1
        }
        var g: UInt32 = 1
        while g < n {
            let before: Int64 = (try Checked.sub(local, Int64(offsets[Int(g - 1)])))
            if (try Checked.and(before >= starts[Int(g)], { () throws(AlgorithmError) -> Bool in (try Checked.sub(local, Int64(offsets[Int(g)]))) < starts[Int(g)] })) {
                return before
            }
            g = g + 1
        }
        if !(false) {
            throw AlgorithmError.precondition
        }
        return 0
    }
}
