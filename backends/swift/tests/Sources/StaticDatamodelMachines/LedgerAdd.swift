// SCE-GENERATED — DO NOT EDIT
// source-hash: a1cee9c136ae26771959ba2cbbd305cdf8dd701a47d24b9c6aff4bb43ce53561
// source: algorithm_ledger_add.scxml
// SCE-MAP: algorithm_ledger_add.scxml:8 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `LedgerAdd`, a file of the
// module that calls it: a call is qualified by the enum
// (`LedgerAdd.ledgerAdd(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_LedgerAdd_a1cee9c136ae2677 {}

public enum LedgerAdd {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xa1cee9c136ae2677

    public static func ledgerAdd(_ entries: [SchemaEntryPayload], _ id: UInt32, _ amount: Int32) throws(AlgorithmError) -> [SchemaEntryPayload] {
        let fresh: SchemaEntryPayload = SchemaEntryPayload(id: id, amount: amount)
        var out: [SchemaEntryPayload] = []
        out.reserveCapacity(8)
        var seen: Bool = false
        for e in entries {
            if e.id == id {
                seen = true
                try Checked.append(&out, 8, fresh)
            } else {
                try Checked.append(&out, 8, e)
            }
        }
        if !seen {
            try Checked.append(&out, 8, fresh)
        }
        return out
    }
}
