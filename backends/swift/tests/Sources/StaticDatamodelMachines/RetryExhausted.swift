// SCE-GENERATED — DO NOT EDIT
// source-hash: a036ff2dfb58b6742fb2df166159d58a0c4400de591c1d86df9740ad09eeb162
// source: sce:std/mesh/retry_exhausted.scxml
// SCE-MAP: retry_exhausted.scxml:17 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `RetryExhausted`, a file of the
// module that calls it: a call is qualified by the enum
// (`RetryExhausted.retryExhausted(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_RetryExhausted_a036ff2dfb58b674 {}

public enum RetryExhausted {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xa036ff2dfb58b674

    public static func retryExhausted(_ attempts: UInt32, _ maxRetries: UInt32, _ retryable: Bool) throws(AlgorithmError) -> Bool {
        if !(maxRetries > 0) {
            throw AlgorithmError.precondition
        }
        return !retryable || attempts > maxRetries
    }
}
