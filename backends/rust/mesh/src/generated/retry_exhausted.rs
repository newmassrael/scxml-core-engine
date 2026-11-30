// SCE-GENERATED — DO NOT EDIT
// source-hash: 3993d914fee9c41ee7c7d7be22e581d08a49884afa3dce4c7442e7940bb7b43e
// source: retry_exhausted.scxml
#![doc = "SCE-MAP: retry_exhausted.scxml:17 :: _forge_body"]
// SCE-MAP: retry_exhausted.scxml:17 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function, no instance state. `#![no_std]`-clean when no `bytes`
// parameter (this fixture: no_std_clean = true).

/// The digest of the document this unit is generated from (docs/adr/0174): a unit
/// that names this one by its path is held to it where the two are compiled.
#[allow(dead_code)]
pub const SCE_DOCUMENT_DIGEST: u64 = 0x3993d914fee9c41e;

#[allow(clippy::all)]
#[allow(unused_assignments)]
#[inline]
pub fn retry_exhausted(
    attempts: u32,
    max_retries: u32,
    retryable: bool,
) -> Result<bool, sce_forge_runtime::algorithm::AlgorithmError> {
    if !(max_retries > 0) {
        return Err(sce_forge_runtime::algorithm::AlgorithmError::Precondition);
    }
    return Ok(!retryable || attempts > max_retries);
}
