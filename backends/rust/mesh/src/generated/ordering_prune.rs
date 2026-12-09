// SCE-GENERATED — DO NOT EDIT
// source-hash: f429fd9510de172f0572b435bdf6ccf2a0c618b4fc0fd6fb809d6220d512a7a1
// source: ordering_prune.scxml
#![doc = "SCE-MAP: ordering_prune.scxml:11 :: _forge_body"]
// SCE-MAP: ordering_prune.scxml:11 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function, no instance state. `#![no_std]`-clean when no `bytes`
// parameter (this fixture: no_std_clean = true).

use sce_forge_runtime::portable::{BoundedList, CapacityExceeded};

use super::ordering_slot;

/// The digest of the document this unit is generated from (docs/adr/0174): a unit
/// that names this one by its path is held to it where the two are compiled.
#[allow(dead_code)]
pub const SCE_DOCUMENT_DIGEST: u64 = 0xf429fd9510de172f;

#[allow(clippy::all)]
#[allow(unused_assignments)]
#[inline]
pub fn ordering_prune<SceStorage: ::sce_forge_runtime::portable::ListStorage>(
    pending: &[ordering_slot::OrderingSlotPayload],
    next: u64,
    out: &mut BoundedList<ordering_slot::OrderingSlotPayload, 256, SceStorage>,
) -> Result<(), CapacityExceeded> {
    out.clear();
    out.reserve(256);
    for &slot in pending.iter() {
        if slot.seq >= next {
            out.push(slot)?;
        }
    }
    return Ok(());
}
