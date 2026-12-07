// SCE-GENERATED — DO NOT EDIT
// source-hash: ccc8e0fafb229cb285f809ae6f673953a6b07b436f495cd9dcc97d774ff43e5d
// source: causal_raise.scxml
#![doc = "SCE-MAP: causal_raise.scxml:21 :: _forge_body"]
// SCE-MAP: causal_raise.scxml:21 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function, no instance state. `#![no_std]`-clean when no `bytes`
// parameter (this fixture: no_std_clean = true).

use sce_forge_runtime::portable::{BoundedList, CapacityExceeded};

use super::causal_entry;

/// The digest of the document this unit is generated from (docs/adr/0174): a unit
/// that names this one by its path is held to it where the two are compiled.
#[allow(dead_code)]
pub const SCE_DOCUMENT_DIGEST: u64 = 0xccc8e0fafb229cb2;

#[allow(clippy::all)]
#[allow(unused_assignments)]
#[inline]
pub fn causal_raise<SceStorage: ::sce_forge_runtime::portable::ListStorage>(
    vector: &[causal_entry::CausalEntryPayload],
    other: &[causal_entry::CausalEntryPayload],
    out: &mut BoundedList<causal_entry::CausalEntryPayload, 64, SceStorage>,
) -> Result<(), CapacityExceeded> {
    out.clear();
    out.reserve(64);
    let mut top: u64 = 0;
    for &mine in vector.iter() {
        top = mine.seq;
        for &theirs in other.iter() {
            if theirs.hi == mine.hi && theirs.lo == mine.lo && theirs.seq > top {
                top = theirs.seq;
            }
        }
        let raised = causal_entry::CausalEntryPayload {
            hi: mine.hi,
            lo: mine.lo,
            seq: top,
        };
        out.push(raised)?;
    }
    let mut named: bool = false;
    for &added in other.iter() {
        named = false;
        for &known in vector.iter() {
            if known.hi == added.hi && known.lo == added.lo {
                named = true;
            }
        }
        if !named {
            out.push(added)?;
        }
    }
    return Ok(());
}
