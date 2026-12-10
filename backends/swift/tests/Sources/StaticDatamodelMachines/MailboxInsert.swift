// SCE-GENERATED — DO NOT EDIT
// source-hash: 9b535f0c1c2bde906291c5c1d13ee756612030bf065b3c76763410c984988d5a
// source: sce:std/sync/mailbox_insert.scxml
// SCE-MAP: mailbox_insert.scxml:20 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `MailboxInsert`, a file of the
// module that calls it: a call is qualified by the enum
// (`MailboxInsert.mailboxInsert(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_MailboxInsert_9b535f0c1c2bde90 {}

public enum MailboxInsert {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x9b535f0c1c2bde90

    public static func mailboxInsert(_ queue: [MailboxSlotPayload], _ counter: Int64, _ hi: UInt64, _ lo: UInt64) throws(AlgorithmError) -> [MailboxSlotPayload] {
        if !(counter >= 0 && counter < 9223372036854775807) {
            throw AlgorithmError.precondition
        }
        var out: [MailboxSlotPayload] = []
        out.reserveCapacity(256)
        var held: Bool = false
        var prev: Int64 = 0
        for s in queue {
            if !(s.id > prev && s.id <= counter) {
                throw AlgorithmError.precondition
            }
            prev = s.id
            if s.hi == hi && s.lo == lo {
                held = true
            }
            try Checked.append(&out, 256, s)
        }
        if !held {
            let fresh: MailboxSlotPayload = MailboxSlotPayload(id: counter + 1, hi: hi, lo: lo)
            try Checked.append(&out, 256, fresh)
        }
        return out
    }
}
