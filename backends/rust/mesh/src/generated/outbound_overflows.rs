// SCE-GENERATED — DO NOT EDIT
// source-hash: a58f6624548b520a5ba51086e8783c160d80754eb4040e27c0302b3da2a2c079
// source: outbound_overflows.scxml
#![doc = "SCE-MAP: outbound_overflows.scxml:17 :: _forge_body"]
// SCE-MAP: outbound_overflows.scxml:17 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function, no instance state. `#![no_std]`-clean when no `bytes`
// parameter (this fixture: no_std_clean = true).

/// The digest of the document this unit is generated from (docs/adr/0174): a unit
/// that names this one by its path is held to it where the two are compiled.
#[allow(dead_code)]
pub const SCE_DOCUMENT_DIGEST: u64 = 0xa58f6624548b520a;

#[allow(clippy::all)]
#[allow(unused_assignments)]
#[inline]
pub fn outbound_overflows(depth: u32, max_pending: u32) -> bool {
    return depth >= max_pending;
}
