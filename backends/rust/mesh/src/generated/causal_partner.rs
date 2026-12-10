// SCE-GENERATED — DO NOT EDIT
// source-hash: 852358e194881561d81ace61378bc6c7127c9cd02c1b52003cb858a223a42d81
// source: causal_partner.scxml
#![doc = "SCE-MAP: causal_partner.scxml:33 :: _forge_body"]
// SCE-MAP: causal_partner.scxml:33 :: _forge_body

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
pub const SCE_DOCUMENT_DIGEST: u64 = 0x852358e194881561;

#[allow(clippy::all)]
#[allow(unused_assignments)]
pub fn causal_partner<SceStorage: ::sce_forge_runtime::portable::ListStorage>(
    members: &[envelope_id::EnvelopeIdPayload],
    own: envelope_id::EnvelopeIdPayload,
    last: envelope_id::EnvelopeIdPayload,
    out: &mut BoundedList<envelope_id::EnvelopeIdPayload, 1, SceStorage>,
) {
    let mut has_after: bool = false;
    let mut after_hi: u64 = 0;
    let mut after_lo: u64 = 0;
    let mut has_least: bool = false;
    let mut least_hi: u64 = 0;
    let mut least_lo: u64 = 0;
    for &member in members.iter() {
        if member.hi != own.hi || member.lo != own.lo {
            if !has_least || member.hi < least_hi || member.hi == least_hi && member.lo < least_lo {
                least_hi = member.hi;
                least_lo = member.lo;
                has_least = true;
            }
            if (member.hi > last.hi || member.hi == last.hi && member.lo > last.lo)
                && (!has_after
                    || member.hi < after_hi
                    || member.hi == after_hi && member.lo < after_lo)
            {
                after_hi = member.hi;
                after_lo = member.lo;
                has_after = true;
            }
        }
    }
    out.clear();
    out.reserve(1);
    if has_after {
        let next = envelope_id::EnvelopeIdPayload {
            hi: after_hi,
            lo: after_lo,
        };
        sce_forge_runtime::algorithm::proven::appended(out.push(next));
    } else {
        if has_least {
            let first = envelope_id::EnvelopeIdPayload {
                hi: least_hi,
                lo: least_lo,
            };
            sce_forge_runtime::algorithm::proven::appended(out.push(first));
        }
    }
    return;
}
