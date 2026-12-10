// SCE-GENERATED — DO NOT EDIT
// source-hash: 8e2156205e00dd0d81e198d85ef6c87b579e0055cdc340ed12cdd3617f617f60
// source: ordering_hold.scxml
#![doc = "SCE-MAP: ordering_hold.scxml:17 :: _forge_body"]
// SCE-MAP: ordering_hold.scxml:17 :: _forge_body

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
pub const SCE_DOCUMENT_DIGEST: u64 = 0x8e2156205e00dd0d;

#[allow(clippy::all)]
#[allow(unused_assignments)]
pub fn ordering_hold<SceStorage: ::sce_forge_runtime::portable::ListStorage>(
    pending: &[ordering_slot::OrderingSlotPayload],
    seq: u64,
    now: i64,
    out: &mut BoundedList<ordering_slot::OrderingSlotPayload, 256, SceStorage>,
) -> Result<(), sce_forge_runtime::algorithm::AlgorithmError> {
    let arrived = ordering_slot::OrderingSlotPayload {
        seq: seq,
        arrived_at_ms: now,
    };
    out.clear();
    out.reserve(256);
    let mut placed: bool = false;
    for &slot in pending.iter() {
        if slot.seq == seq {
            placed = true;
        }
        if !placed && seq < slot.seq {
            out.push(arrived)?;
            placed = true;
        }
        out.push(slot)?;
    }
    if !placed {
        out.push(arrived)?;
    }
    return Ok(());
}
