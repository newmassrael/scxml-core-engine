#![doc = "SCE-MAP: algorithm_remaining_wait:12 :: _forge_body"]
// SCE-MAP: algorithm_remaining_wait:12 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function, no instance state. `#![no_std]`-clean when no `bytes`
// parameter (this fixture: no_std_clean = true).

#[allow(clippy::all)]
#[allow(unused_assignments)]
#[inline]
pub fn algorithm_remaining_wait(timeout: u32, spent: u32) -> u32 {
    return u32::max(u32::saturating_sub(timeout, spent), 1);
}
