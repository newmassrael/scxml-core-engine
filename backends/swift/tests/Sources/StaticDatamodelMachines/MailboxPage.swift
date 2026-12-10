// SCE-GENERATED — DO NOT EDIT
// source-hash: c3560fafc683f82caf634488e1f788f21c85f0e3907639e8b9fea20768769241
// source: sce:std/sync/mailbox_page.scxml
// SCE-MAP: mailbox_page.scxml:23 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `MailboxPage`, a file of the
// module that calls it: a call is qualified by the enum
// (`MailboxPage.mailboxPage(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_MailboxPage_c3560fafc683f82c {}

public enum MailboxPage {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xc3560fafc683f82c

    public static func mailboxPage(_ queue: [MailboxSlotPayload], _ after: Int64, _ limit: UInt32) throws(AlgorithmError) -> [MailboxSlotPayload] {
        if !(limit >= 1 && limit <= 256) {
            throw AlgorithmError.precondition
        }
        var out: [MailboxSlotPayload] = []
        out.reserveCapacity(256)
        var taken: UInt32 = 0
        var prev: Int64 = 0
        for s in queue {
            if !(s.id > prev) {
                throw AlgorithmError.precondition
            }
            prev = s.id
            if s.id > after && taken < limit {
                try Checked.append(&out, 256, s)
                taken = taken + 1
            }
        }
        return out
    }
}
