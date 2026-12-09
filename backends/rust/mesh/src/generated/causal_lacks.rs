// SCE-GENERATED — DO NOT EDIT
// source-hash: 2f8e76553166e2f9d168af377639615c11c33034e2d2f79ad6641ec870227504
// source: causal_lacks.scxml
#![doc = "SCE-MAP: causal_lacks.scxml:16 :: _forge_body"]
// SCE-MAP: causal_lacks.scxml:16 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function, no instance state. `#![no_std]`-clean when no `bytes`
// parameter (this fixture: no_std_clean = true).

use super::causal_entry;

/// The digest of the document this unit is generated from (docs/adr/0174): a unit
/// that names this one by its path is held to it where the two are compiled.
#[allow(dead_code)]
pub const SCE_DOCUMENT_DIGEST: u64 = 0x2f8e76553166e2f9;

#[allow(clippy::all)]
#[allow(unused_assignments)]
#[inline]
pub fn causal_lacks(
    vector: &[causal_entry::CausalEntryPayload],
    dot: causal_entry::CausalEntryPayload,
) -> bool {
    let mut seen: u64 = 0;
    for &entry in vector.iter() {
        if entry.hi == dot.hi && entry.lo == dot.lo {
            seen = entry.seq;
        }
    }
    return dot.seq > seen;
}
