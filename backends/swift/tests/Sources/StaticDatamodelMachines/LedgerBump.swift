// SCE-GENERATED — DO NOT EDIT
// source-hash: 38a66500e6cc70975d9f3f67cdf5fdeaacb80b49bfd3616e91393351833b7503
// source: algorithm_ledger_bump.scxml
// SCE-MAP: algorithm_ledger_bump.scxml:7 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `LedgerBump`, a file of the
// module that calls it: a call is qualified by the enum
// (`LedgerBump.ledgerBump(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_LedgerBump_38a66500e6cc7097 {}

public enum LedgerBump {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x38a66500e6cc7097

    public static func ledgerBump(_ total: SchemaTotalPayload, _ delta: Int32) throws(AlgorithmError) -> SchemaTotalPayload {
        let next: SchemaTotalPayload = SchemaTotalPayload(count: (try Checked.add(total.count, 1)), sum: (try Checked.add(total.sum, delta)))
        return next
    }
}
