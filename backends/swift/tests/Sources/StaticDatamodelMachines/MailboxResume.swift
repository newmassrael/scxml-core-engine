// SCE-GENERATED — DO NOT EDIT
// source-hash: bf1c371ead5890a8df34a929a01b31b28f71d4f975fb940b41501bcea66e7739
// source: sce:std/sync/mailbox_resume.scxml
// SCE-MAP: mailbox_resume.scxml:35 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `MailboxResume`, a file of the
// module that calls it: a call is qualified by the enum
// (`MailboxResume.mailboxResume(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_MailboxResume_bf1c371ead5890a8 {}

public enum MailboxResume {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xbf1c371ead5890a8

    public static func mailboxResume(_ restored: Int64, _ held: [Int64], _ cursors: [Int64]) throws(AlgorithmError) -> Int64 {
        if !(restored >= 0) {
            throw AlgorithmError.precondition
        }
        var next: Int64 = restored
        for heldId in held {
            if !(heldId >= 0) {
                throw AlgorithmError.precondition
            }
            if heldId > next {
                next = heldId
            }
        }
        for cursor in cursors {
            if !(cursor >= 0) {
                throw AlgorithmError.precondition
            }
            if cursor > next {
                next = cursor
            }
        }
        if !(next < 9223372036854775807) {
            throw AlgorithmError.precondition
        }
        return next
    }
}
