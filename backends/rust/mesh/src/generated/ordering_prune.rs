// SCE-GENERATED — DO NOT EDIT
// source-hash: 6bb383a2d3cbb32bbba49d4f750a70bd942f101bbd2a5d67161de8c846717c32
// source: ordering_prune.scxml
#![doc = "SCE-MAP: ordering_prune.scxml:13 :: _forge_body"]
// SCE-MAP: ordering_prune.scxml:13 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function, no instance state. `#![no_std]`-clean when no `bytes`
// parameter (this fixture: no_std_clean = true).

use sce_forge_runtime::portable::BoundedList;

use super::ordering_slot;

/// The digest of the document this unit is generated from (docs/adr/0174): a unit
/// that names this one by its path is held to it where the two are compiled.
#[allow(dead_code)]
pub const SCE_DOCUMENT_DIGEST: u64 = 0x6bb383a2d3cbb32b;

#[allow(clippy::all)]
#[allow(unused_assignments)]
pub fn ordering_prune<SceStorage: ::sce_forge_runtime::portable::ListStorage>(
    pending: &[ordering_slot::OrderingSlotPayload],
    next: u64,
    out: &mut BoundedList<ordering_slot::OrderingSlotPayload, 256, SceStorage>,
) {
    out.clear();
    out.reserve(256);
    for &slot in pending.iter() {
        if slot.seq >= next {
            sce_forge_runtime::algorithm::proven::appended(out.push(slot));
        }
    }
    return;
}
