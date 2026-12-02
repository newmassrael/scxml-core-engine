// SCE-GENERATED — DO NOT EDIT
// source-hash: 34b50366cccdc1a1b7d3479ce330aa289470e9482c2ae654ba90dd258c7162e5
// source: algorithm_ledger_total.scxml
// SCE-MAP: algorithm_ledger_total.scxml:7 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `LedgerTotal`, a file of the
// module that calls it: a call is qualified by the enum
// (`LedgerTotal.ledgerTotal(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_LedgerTotal_34b50366cccdc1a1 {}

public enum LedgerTotal {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x34b50366cccdc1a1

    public static func ledgerTotal(_ entries: [SchemaEntryPayload]) throws(AlgorithmError) -> SchemaTotalPayload {
        var t: SchemaTotalPayload = SchemaTotalPayload(count: 0, sum: 0)
        for e in entries {
            t.count = (try Checked.add(t.count, 1))
            t.sum = (try Checked.add(t.sum, e.amount))
        }
        return t
    }
}
