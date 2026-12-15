// SCE-GENERATED — DO NOT EDIT
// source-hash: 46ca250549481c17f047a4f5fc2c2ac615a0cf604a8558000b6a517e70e3cf57
// source: causal_cut.scxml
#![doc = "SCE-MAP: causal_cut.scxml:54 :: _forge_body"]
// SCE-MAP: causal_cut.scxml:54 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function, no instance state. `#![no_std]`-clean when no `bytes`
// parameter (this fixture: no_std_clean = true).

use sce_forge_runtime::portable::BoundedList;

use super::causal_entry;
use super::causal_known;
use super::envelope_id;

/// The digest of the document this unit is generated from (docs/adr/0174): a unit
/// that names this one by its path is held to it where the two are compiled.
#[allow(dead_code)]
pub const SCE_DOCUMENT_DIGEST: u64 = 0x46ca250549481c17;

#[allow(clippy::all)]
#[allow(unused_assignments)]
pub fn causal_cut<SceStorage: ::sce_forge_runtime::portable::ListStorage>(
    members: u32,
    known: &[causal_known::CausalKnownPayload],
    out: &mut BoundedList<causal_entry::CausalEntryPayload, 64, SceStorage>,
) -> Result<(), sce_forge_runtime::algorithm::AlgorithmError> {
    let mut holders =
        BoundedList::<envelope_id::EnvelopeIdPayload, 64, SceStorage>::with_capacity(64);
    let mut bit_of = BoundedList::<u64, 4096, SceStorage>::with_capacity(4096);
    let mut named =
        BoundedList::<envelope_id::EnvelopeIdPayload, 64, SceStorage>::with_capacity(64);
    let mut everyone: u64 = 0;
    let mut first_hi: u64 = 0;
    let mut first_lo: u64 = 0;
    for &mark in known.iter() {
        let who_hi: u64 = mark.holder_hi;
        let who_lo: u64 = mark.holder_lo;
        let mut bit: u64 = 0;
        let mut probe: u64 = 1;
        for &holder in holders.iter() {
            if holder.hi == who_hi && holder.lo == who_lo {
                bit = probe;
            }
            probe = probe << 1;
        }
        if bit == 0 {
            if holders.len() == 0 {
                first_hi = who_hi;
                first_lo = who_lo;
            }
            bit = probe;
            everyone = everyone | bit;
            let member = envelope_id::EnvelopeIdPayload {
                hi: who_hi,
                lo: who_lo,
            };
            holders.push(member)?;
        }
        bit_of.push(bit)?;
        if who_hi == first_hi && who_lo == first_lo {
            let column = envelope_id::EnvelopeIdPayload {
                hi: mark.hi,
                lo: mark.lo,
            };
            named.push(column)?;
        }
    }
    out.clear();
    out.reserve(64);
    if holders.len() >= members as usize {
        let mut stable =
            BoundedList::<causal_entry::CausalEntryPayload, 64, SceStorage>::with_capacity(64);
        let mut first_at = BoundedList::<u32, 64, SceStorage>::with_capacity(64);
        for &author in named.iter() {
            let a_hi: u64 = author.hi;
            let a_lo: u64 = author.lo;
            let mut low: u64 = 0;
            let mut first: u32 = 0;
            let mut seen: bool = false;
            let mut naming: u64 = 0;
            let mut t: u32 = 0;
            for &entry in known.iter() {
                if (t as usize) < bit_of.len() {
                    if entry.hi == a_hi && entry.lo == a_lo {
                        if !seen {
                            low = entry.seq;
                            first = t;
                            seen = true;
                        } else {
                            if entry.seq < low {
                                low = entry.seq;
                            }
                        }
                        naming =
                            naming | sce_forge_runtime::algorithm::checked::at(&bit_of, t as i128)?;
                    }
                    t = sce_forge_runtime::algorithm::proven::u32::add(t, 1);
                }
            }
            if naming == everyone && low > 0 {
                let judged = causal_entry::CausalEntryPayload {
                    hi: a_hi,
                    lo: a_lo,
                    seq: low,
                };
                stable.push(judged)?;
                first_at.push(first)?;
            }
        }
        let mut after: u32 = 0;
        let mut started: bool = false;
        let mut more: bool = stable.len() > 0;
        while more {
            let mut best: u32 = 0;
            let mut chosen: bool = false;
            let mut best_hi: u64 = 0;
            let mut best_lo: u64 = 0;
            let mut best_seq: u64 = 0;
            let mut k: u32 = 0;
            for &candidate in stable.iter() {
                if (k as usize) < first_at.len() {
                    let place: u32 =
                        sce_forge_runtime::algorithm::checked::at(&first_at, k as i128)?;
                    if (!started || place > after) && (!chosen || place < best) {
                        best = place;
                        chosen = true;
                        best_hi = candidate.hi;
                        best_lo = candidate.lo;
                        best_seq = candidate.seq;
                    }
                    k = sce_forge_runtime::algorithm::proven::u32::add(k, 1);
                }
            }
            if chosen {
                let taken = causal_entry::CausalEntryPayload {
                    hi: best_hi,
                    lo: best_lo,
                    seq: best_seq,
                };
                out.push(taken)?;
                after = best;
                started = true;
            }
            more = chosen && out.len() < stable.len();
        }
    }
    return Ok(());
}
