// SCE-GENERATED — DO NOT EDIT
// source-hash: f333d10440fa091c77845113d8f1b0a9ae608eada1ac44c2703c04dba10aa15b
// source: dedup_admit.scxml
#![doc = "SCE-MAP: dedup_admit.scxml:26 :: _forge_body"]
// SCE-MAP: dedup_admit.scxml:26 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function, no instance state. `#![no_std]`-clean when no `bytes`
// parameter (this fixture: no_std_clean = true).

use sce_forge_runtime::portable::BoundedList;

use super::envelope_id;

/// The digest of the document this unit is generated from (docs/adr/0174): a unit
/// that names this one by its path is held to it where the two are compiled.
#[allow(dead_code)]
pub const SCE_DOCUMENT_DIGEST: u64 = 0xf333d10440fa091c;

#[allow(clippy::all)]
#[allow(unused_assignments)]
#[inline]
pub fn dedup_admit<SceStorage: ::sce_forge_runtime::portable::ListStorage>(
    window: &[envelope_id::EnvelopeIdPayload],
    id: envelope_id::EnvelopeIdPayload,
    capacity: u32,
    out: &mut BoundedList<envelope_id::EnvelopeIdPayload, 256, SceStorage>,
) -> Result<(), sce_forge_runtime::algorithm::AlgorithmError> {
    if !(capacity > 0 && window.len() as u32 <= capacity) {
        return Err(sce_forge_runtime::algorithm::AlgorithmError::Precondition);
    }
    let mut held: bool = false;
    for &x in window.iter() {
        if x.hi == id.hi && x.lo == id.lo {
            held = true;
        }
    }
    out.clear();
    out.reserve(256);
    let skip: u32 = if held || (window.len() as u32) < capacity {
        0
    } else {
        1
    };
    let mut i: u32 = 0;
    for &kept in window.iter() {
        if i >= skip {
            out.push(kept)?;
        }
        i = sce_forge_runtime::algorithm::add::<u32>(i, 1)?;
    }
    if !held {
        out.push(id)?;
    }
    return Ok(());
}
