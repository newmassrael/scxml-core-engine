// SCE-GENERATED — DO NOT EDIT
// source-hash: 3797620416941e87d212ae9ecc293a5007d1b54eba0a221186618982a70afc13
// source: retry_jittered.scxml
#![doc = "SCE-MAP: retry_jittered.scxml:23 :: _forge_body"]
// SCE-MAP: retry_jittered.scxml:23 :: _forge_body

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
pub const SCE_DOCUMENT_DIGEST: u64 = 0x3797620416941e87;

#[allow(clippy::all)]
#[allow(unused_assignments)]
pub fn retry_jittered(
    base_ms: i64,
    jitter_pct: i64,
    draw: i64,
) -> Result<i64, sce_forge_runtime::algorithm::AlgorithmError> {
    if !(base_ms > 0 && jitter_pct >= 0 && jitter_pct <= 100 && draw >= 0) {
        return Err(sce_forge_runtime::algorithm::AlgorithmError::Precondition);
    }
    let delta: i64 = sce_forge_runtime::algorithm::checked::i64::add(
        sce_forge_runtime::algorithm::proven::i64::mul(
            sce_forge_runtime::algorithm::proven::i64::div(base_ms, 100),
            jitter_pct,
        ),
        sce_forge_runtime::algorithm::proven::i64::div(
            sce_forge_runtime::algorithm::proven::i64::mul(
                sce_forge_runtime::algorithm::proven::i64::rem(base_ms, 100),
                jitter_pct,
            ),
            100,
        ),
    )?;
    let waited: i64 = sce_forge_runtime::algorithm::checked::i64::add(
        sce_forge_runtime::algorithm::proven::i64::sub(base_ms, delta),
        sce_forge_runtime::algorithm::proven::i64::rem(
            draw,
            sce_forge_runtime::algorithm::checked::i64::add(
                sce_forge_runtime::algorithm::checked::i64::mul(2, delta)?,
                1,
            )?,
        ),
    )?;
    return Ok(if waited < 1 { 1 } else { waited });
}
