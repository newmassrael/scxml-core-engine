// SCE-GENERATED — DO NOT EDIT
// source-hash: 6fbf22b3bb44f16d56a0e5885397bf9a1b9ccd29316cc5f3018e351ba20f85ef
// source: sce:std/sync/sync_retry_at.scxml
// SCE-MAP: sync_retry_at.scxml:28 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `SyncRetryAt`, a file of the
// module that calls it: a call is qualified by the enum
// (`SyncRetryAt.syncRetryAt(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_SyncRetryAt_6fbf22b3bb44f16d {}

public enum SyncRetryAt {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x6fbf22b3bb44f16d

    public static func syncRetryAt(_ previous: Int64, _ kind: UInt8, _ status: Int32, _ now: Int64, _ retryAfter: Int64) throws(AlgorithmError) -> Int64 {
        if !(kind >= 1 && kind <= 9) {
            throw AlgorithmError.precondition
        }
        if !(kind == 4 ? status >= 300 && status <= 599 : status == 0) {
            throw AlgorithmError.precondition
        }
        if !(previous >= 0 && now >= 0 && retryAfter >= 0) {
            throw AlgorithmError.precondition
        }
        var asked: Int64 = 0
        if kind == 4 && status == 503 && retryAfter > 0 {
            asked = (try Checked.add(now, retryAfter))
        }
        if kind == 4 && status == 502 {
            asked = (try Checked.add(now, 900))
        }
        return asked > previous ? asked : previous
    }
}
