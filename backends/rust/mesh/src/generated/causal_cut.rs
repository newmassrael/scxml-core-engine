// SCE-GENERATED — DO NOT EDIT
// source-hash: 07efdaec87010b32b964601ab49123dbe1bd0cc360a9d526376067b508d0ea16
// source: causal_cut.scxml
#![doc = "SCE-MAP: causal_cut.scxml:39 :: _forge_body"]
// SCE-MAP: causal_cut.scxml:39 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function, no instance state. `#![no_std]`-clean when no `bytes`
// parameter (this fixture: no_std_clean = true).

use sce_forge_runtime::portable::{BoundedList, CapacityExceeded};

use super::causal_entry;
use super::causal_known;
use super::envelope_id;

/// The digest of the document this unit is generated from (docs/adr/0174): a unit
/// that names this one by its path is held to it where the two are compiled.
#[allow(dead_code)]
pub const SCE_DOCUMENT_DIGEST: u64 = 0x07efdaec87010b32;

#[allow(clippy::all)]
#[allow(unused_assignments)]
#[inline]
pub fn causal_cut<SceStorage: ::sce_forge_runtime::portable::ListStorage>(
    members: u32,
    known: &[causal_known::CausalKnownPayload],
    out: &mut BoundedList<causal_entry::CausalEntryPayload, 64, SceStorage>,
) -> Result<(), CapacityExceeded> {
    let mut holders =
        BoundedList::<envelope_id::EnvelopeIdPayload, 64, SceStorage>::with_capacity(64);
    let mut named =
        BoundedList::<envelope_id::EnvelopeIdPayload, 64, SceStorage>::with_capacity(64);
    let mut first_hi: u64 = 0;
    let mut first_lo: u64 = 0;
    let mut found: bool = false;
    for &mark in known.iter() {
        found = false;
        for &holder in holders.iter() {
            if holder.hi == mark.holder_hi && holder.lo == mark.holder_lo {
                found = true;
            }
        }
        if !found {
            if holders.len() == 0 {
                first_hi = mark.holder_hi;
                first_lo = mark.holder_lo;
            }
            let member = envelope_id::EnvelopeIdPayload {
                hi: mark.holder_hi,
                lo: mark.holder_lo,
            };
            holders.push(member)?;
        }
        if mark.holder_hi == first_hi && mark.holder_lo == first_lo {
            found = false;
            for &told in named.iter() {
                if told.hi == mark.hi && told.lo == mark.lo {
                    found = true;
                }
            }
            if !found {
                let column = envelope_id::EnvelopeIdPayload {
                    hi: mark.hi,
                    lo: mark.lo,
                };
                named.push(column)?;
            }
        }
    }
    out.clear();
    out.reserve(64);
    if holders.len() as u32 >= members {
        let mut listed =
            BoundedList::<envelope_id::EnvelopeIdPayload, 64, SceStorage>::with_capacity(64);
        let mut fresh: bool = false;
        let mut low: u64 = 0;
        for &author in known.iter() {
            fresh = false;
            for &candidate in named.iter() {
                if candidate.hi == author.hi && candidate.lo == author.lo {
                    fresh = true;
                }
            }
            if fresh {
                for &seen in listed.iter() {
                    if seen.hi == author.hi && seen.lo == author.lo {
                        fresh = false;
                    }
                }
            }
            if fresh {
                let judged = envelope_id::EnvelopeIdPayload {
                    hi: author.hi,
                    lo: author.lo,
                };
                listed.push(judged)?;
                low = author.seq;
                let mut naming =
                    BoundedList::<envelope_id::EnvelopeIdPayload, 64, SceStorage>::with_capacity(
                        64,
                    );
                for &entry in known.iter() {
                    if entry.hi == author.hi && entry.lo == author.lo {
                        if entry.seq < low {
                            low = entry.seq;
                        }
                        found = false;
                        for &namer in naming.iter() {
                            if namer.hi == entry.holder_hi && namer.lo == entry.holder_lo {
                                found = true;
                            }
                        }
                        if !found {
                            let signer = envelope_id::EnvelopeIdPayload {
                                hi: entry.holder_hi,
                                lo: entry.holder_lo,
                            };
                            naming.push(signer)?;
                        }
                    }
                }
                if naming.len() == holders.len() && low > 0 {
                    let stable = causal_entry::CausalEntryPayload {
                        hi: author.hi,
                        lo: author.lo,
                        seq: low,
                    };
                    out.push(stable)?;
                }
            }
        }
    }
    return Ok(());
}
