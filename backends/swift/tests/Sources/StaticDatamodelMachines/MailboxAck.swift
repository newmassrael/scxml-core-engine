// SCE-GENERATED — DO NOT EDIT
// source-hash: 5a1aa51ca5a8db7035ce9d7d91cc1a8dbefd495dd1a69b8489d65864a9902e3a
// source: sce:std/sync/mailbox_ack.scxml
// SCE-MAP: mailbox_ack.scxml:19 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `MailboxAck`, a file of the
// module that calls it: a call is qualified by the enum
// (`MailboxAck.mailboxAck(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_MailboxAck_5a1aa51ca5a8db70 {}

public enum MailboxAck {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x5a1aa51ca5a8db70

    public static func mailboxAck(_ queue: [MailboxSlotPayload], _ acked: [EnvelopeIdPayload]) -> [MailboxSlotPayload] {
        var out: [MailboxSlotPayload] = []
        out.reserveCapacity(256)
        for s in queue {
            var gone: Bool = false
            for a in acked {
                if a.hi == s.hi && a.lo == s.lo {
                    gone = true
                }
            }
            if !gone {
                out.append(s)
            }
        }
        return out
    }
}
