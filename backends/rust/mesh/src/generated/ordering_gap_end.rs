// SCE-GENERATED — DO NOT EDIT
// source-hash: 31071edc0f3a3c41a1dbae9f64a21be692c4067d95608a5e78bc9b5e39351dd1
// source: ordering_gap_end.scxml
#![doc = "SCE-MAP: ordering_gap_end.scxml:21 :: _forge_body"]
// SCE-MAP: ordering_gap_end.scxml:21 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function, no instance state. `#![no_std]`-clean when no `bytes`
// parameter (this fixture: no_std_clean = true).

use super::ordering_slot;

/// The digest of the document this unit is generated from (docs/adr/0174): a unit
/// that names this one by its path is held to it where the two are compiled.
#[allow(dead_code)]
pub const SCE_DOCUMENT_DIGEST: u64 = 0x31071edc0f3a3c41;

#[allow(clippy::all)]
#[allow(unused_assignments)]
#[inline]
pub fn ordering_gap_end(
    pending: &[ordering_slot::OrderingSlotPayload],
    next: u64,
    now: i64,
    timeout_ms: i64,
) -> Result<u64, sce_forge_runtime::algorithm::AlgorithmError> {
    let mut resume: u64 = next;
    let mut first: bool = true;
    for &slot in pending.iter() {
        if first
            && slot.seq != next
            && sce_forge_runtime::algorithm::sub::<i64>(now, slot.arrived_at_ms)? >= timeout_ms
        {
            resume = slot.seq;
        }
        first = false;
    }
    return Ok(resume);
}
