// SCE-GENERATED — DO NOT EDIT
// source-hash: 05ba5d6948f2bec7ce57565d4b26b7a7c02c94799906494d859e5d8235c364b4
// source: sce:std/sync/sync_upload_outcome.scxml
// SCE-MAP: sync_upload_outcome.scxml:24 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `SyncUploadOutcome`, a file of the
// module that calls it: a call is qualified by the enum
// (`SyncUploadOutcome.syncUploadOutcome(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_SyncUploadOutcome_05ba5d6948f2bec7 {}

public enum SyncUploadOutcome {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x05ba5d6948f2bec7

    public static func syncUploadOutcome(_ create: Bool, _ status: Int32, _ davError: Bool) throws(AlgorithmError) -> UInt8 {
        if !(status >= 200 && status <= 599) {
            throw AlgorithmError.precondition
        }
        var outcome: UInt8 = 2
        if status < 300 {
            outcome = 0
        }
        if status == 403 || status == 412 || status == 409 && davError {
            outcome = 1
        }
        if !create && (status == 404 || status == 410 || status == 409) {
            outcome = 1
        }
        return outcome
    }
}
