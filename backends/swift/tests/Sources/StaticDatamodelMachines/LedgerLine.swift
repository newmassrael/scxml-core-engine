// SCE-GENERATED — DO NOT EDIT
// source-hash: a4d51341b4c2faa9ecf7e674a095736d0b61e4dd0db21e43d561c13b65d4550d
// source: algorithm_ledger_line.scxml
// SCE-MAP: algorithm_ledger_line.scxml:7 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `LedgerLine`, a file of the
// module that calls it: a call is qualified by the enum
// (`LedgerLine.ledgerLine(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_LedgerLine_a4d51341b4c2faa9 {}

public enum LedgerLine {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xa4d51341b4c2faa9

    public static func ledgerLine(_ id: UInt32, _ amount: Int32) -> SchemaEntryPayload {
        let out: SchemaEntryPayload = SchemaEntryPayload(id: id, amount: amount)
        return out
    }
}
