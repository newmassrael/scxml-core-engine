// SCE-GENERATED — DO NOT EDIT
// source-hash: bb7857d7d1f4365f9de874dc2d97c18e0acca1306f8df158493db4e923478c62
// source: sce:std/sync/mailbox_assign.scxml
// SCE-MAP: mailbox_assign.scxml:29 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `MailboxAssign`, a file of the
// module that calls it: a call is qualified by the enum
// (`MailboxAssign.mailboxAssign(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_MailboxAssign_bb7857d7d1f4365f {}

public enum MailboxAssign {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xbb7857d7d1f4365f

    public static func mailboxAssign(_ queue: [MailboxSlotPayload], _ counter: Int64, _ hi: UInt64, _ lo: UInt64) throws(AlgorithmError) -> Int64 {
        if !(counter >= 0 && counter < 9223372036854775807) {
            throw AlgorithmError.precondition
        }
        var id: Int64 = (try Checked.add(counter, 1))
        for s in queue {
            if !(s.id >= 1 && s.id <= counter) {
                throw AlgorithmError.precondition
            }
            if s.hi == hi && s.lo == lo {
                id = s.id
            }
        }
        return id
    }
}
