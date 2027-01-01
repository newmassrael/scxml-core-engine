// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// `<sce:extern>` whitelisted intrinsic registry — SCE Protocol-Synthesis RFC §synth-5-I.
// Closed table that mirrors the spec's
// concrete v1 whitelist (§synth-5-I):
//
//   - Atomics, per-width × per-ordering — 105 entries
//   - Fences (acquire/release/acq_rel/seq_cst + compiler_barrier + dma_fence) — 6 entries
//   - Cache maintenance (clean / invalidate / clean_invalidate by addr) — 3 entries
//   - Interrupt control (irq_save / irq_restore) — 2 entries
//
// 116 baseline symbols. Plugin-extension symbols (deploy.yaml
// `extern_symbols.target_plugin: <path>`) are out of scope here —
// the target-plugin loader composes the plugin file's additions on
// top of this baseline. `pub const` Rust slice over YAML data,
// mirroring the `ALL_DIAGNOSTIC_CODES` drift-guard pattern.
//
// Naming + signatures are spec-verbatim; if a future spec edit renames a
// symbol or shifts a signature, the change lands here as a single
// edit and downstream `<sce:extern>` rejection messages update with no
// paraphrase drift.

/// Foreign function ABI a `<sce:extern>` declaration commits to.
/// The registry admits only the two ABIs the spec example calls out
/// (§synth-5-I: `abi="c"`); future axes (e.g. `system`) ride a schema
/// extension, not a shape change here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Abi {
    C,
    Rust,
}

impl Abi {
    /// Authoring-side string parsed from the `abi` attribute. Returns
    /// `None` when the value is outside the closed two-element set.
    pub fn from_attr(s: &str) -> Option<Self> {
        match s {
            "c" => Some(Abi::C),
            "rust" => Some(Abi::Rust),
            _ => None,
        }
    }

    /// Canonical wire-form spelling. Used in diagnostic messages
    /// (`extern/abi-mismatch` `expected` field) so authors see the
    /// exact attribute string the registry stores.
    pub fn as_attr(self) -> &'static str {
        match self {
            Abi::C => "c",
            Abi::Rust => "rust",
        }
    }
}

/// Memory-ordering tag attached to atomic-family symbols. Names the
/// suffix the symbol's `name` ends in; a registry entry whose
/// `memory_ordering` is `Some(_)` always carries that suffix in its
/// `name` (verified at compile time by `registry_atomic_suffixes_match`
/// drift guard below).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryOrdering {
    Acquire,
    Release,
    AcqRel,
    Relaxed,
    SeqCst,
}

impl MemoryOrdering {
    /// Lowercase suffix as it appears in the symbol name
    /// (`sce_atomic_load_<suffix>_<width>` for load/store families,
    /// `sce_atomic_<op>_<suffix>_<width>` for fetch / cas families).
    pub fn suffix(self) -> &'static str {
        match self {
            MemoryOrdering::Acquire => "acquire",
            MemoryOrdering::Release => "release",
            MemoryOrdering::AcqRel => "acq_rel",
            MemoryOrdering::Relaxed => "relaxed",
            MemoryOrdering::SeqCst => "seq_cst",
        }
    }
}

/// Integer-width tag attached to atomic-family symbols. §synth-5-I:
/// "per-width: u8, u16, u32, u64, usize".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Width {
    U8,
    U16,
    U32,
    U64,
    USize,
}

impl Width {
    /// Lowercase suffix as it appears in the symbol name's tail.
    pub fn suffix(self) -> &'static str {
        match self {
            Width::U8 => "u8",
            Width::U16 => "u16",
            Width::U32 => "u32",
            Width::U64 => "u64",
            Width::USize => "usize",
        }
    }
}

/// Single registry entry — one `<sce:extern>` declaration shape that
/// SCE accepts at parse time.
#[derive(Debug, Clone, Copy)]
pub struct Symbol {
    /// Canonical symbol name (e.g. `sce_atomic_load_acquire_u32`).
    /// Lookup key against `<sce:extern name="...">`.
    pub name: &'static str,
    /// Canonical signature — compared exactly against
    /// `<sce:extern sig="...">`. Any drift surfaces as
    /// `extern/signature-mismatch`.
    pub sig: &'static str,
    /// Required ABI. Per-symbol — atomics + fences + cache
    /// maintenance + IRQ ride `Abi::C` in v1 because the underlying
    /// runtime crate (`sce_intrinsics_runtime`) exposes them through
    /// the C ABI for stable cross-language linkage on MCU targets.
    pub abi: Abi,
    /// Crate that provides the symbol implementation. Defaults to
    /// `sce_intrinsics_runtime` for the SCE-shipped baseline; plugin
    /// extensions (target-plugin loader) override per-symbol.
    pub crate_name: &'static str,
    /// Free-form tag describing the symbol's purpose (optional
    /// field). Surfaced in diagnostic messages for repair
    /// guidance ("you tried to use an atomic intrinsic — did you mean
    /// `sce_atomic_load_acquire_u32`?").
    pub purpose: &'static str,
    /// Memory-ordering tag for atomic-family entries; `None` for
    /// non-atomic entries (cache maintenance, IRQ control).
    pub memory_ordering: Option<MemoryOrdering>,
    /// Integer-width tag for atomic-family entries; `None` for
    /// non-atomic entries.
    pub width: Option<Width>,
    /// §synth-5-I: cache-maintenance entries MUST round
    /// `start`/`len` arguments to `platform.dcache_line_size`. Out-of-
    /// line spans trigger `mem/cache-line-alignment`. Entry's value
    /// names the minimum alignment in bytes; `None` for non-cache
    /// entries.
    pub min_dcache_alignment: Option<u32>,
}

// ── Construction helpers — keep `BASELINE_SYMBOLS` body compact ──

const fn atomic_load(
    name: &'static str,
    sig: &'static str,
    ord: MemoryOrdering,
    w: Width,
) -> Symbol {
    Symbol {
        name,
        sig,
        abi: Abi::C,
        crate_name: "sce_intrinsics_runtime",
        purpose: "atomic-load",
        memory_ordering: Some(ord),
        width: Some(w),
        min_dcache_alignment: None,
    }
}

const fn atomic_store(
    name: &'static str,
    sig: &'static str,
    ord: MemoryOrdering,
    w: Width,
) -> Symbol {
    Symbol {
        name,
        sig,
        abi: Abi::C,
        crate_name: "sce_intrinsics_runtime",
        purpose: "atomic-store",
        memory_ordering: Some(ord),
        width: Some(w),
        min_dcache_alignment: None,
    }
}

const fn atomic_cas(
    name: &'static str,
    sig: &'static str,
    ord: MemoryOrdering,
    w: Width,
    purpose: &'static str,
) -> Symbol {
    Symbol {
        name,
        sig,
        abi: Abi::C,
        crate_name: "sce_intrinsics_runtime",
        purpose,
        memory_ordering: Some(ord),
        width: Some(w),
        min_dcache_alignment: None,
    }
}

const fn atomic_fetch(
    name: &'static str,
    sig: &'static str,
    ord: MemoryOrdering,
    w: Width,
    purpose: &'static str,
) -> Symbol {
    Symbol {
        name,
        sig,
        abi: Abi::C,
        crate_name: "sce_intrinsics_runtime",
        purpose,
        memory_ordering: Some(ord),
        width: Some(w),
        min_dcache_alignment: None,
    }
}

const fn fence(
    name: &'static str,
    sig: &'static str,
    ord: Option<MemoryOrdering>,
    purpose: &'static str,
) -> Symbol {
    Symbol {
        name,
        sig,
        abi: Abi::C,
        crate_name: "sce_intrinsics_runtime",
        purpose,
        memory_ordering: ord,
        width: None,
        min_dcache_alignment: None,
    }
}

const fn cache(name: &'static str, sig: &'static str, purpose: &'static str) -> Symbol {
    Symbol {
        name,
        sig,
        abi: Abi::C,
        crate_name: "sce_intrinsics_runtime",
        purpose,
        memory_ordering: None,
        width: None,
        // §synth-5-I — minimum is the platform's
        // `dcache_line_size`; the registry stores the smallest
        // ARMv7-M cortex-M7 line size as the conservative floor.
        // `mem/cache-line-alignment` checks the actual alignment
        // against the deploy-resolved line size at validate time.
        min_dcache_alignment: Some(32),
    }
}

const fn irq(name: &'static str, sig: &'static str, purpose: &'static str) -> Symbol {
    Symbol {
        name,
        sig,
        abi: Abi::C,
        crate_name: "sce_intrinsics_runtime",
        purpose,
        memory_ordering: None,
        width: None,
        min_dcache_alignment: None,
    }
}

// ── Spec-verbatim baseline (§synth-5-I) ──────────────

use MemoryOrdering::*;
use Width::*;

/// Baseline whitelist — 116 symbols. Source of truth: SCE Protocol-Synthesis
/// RFC §synth-5-I. Per-width × per-ordering combinations
/// expanded inline so each row matches its spec line one-to-one.
///
/// Drift guards (test module below) verify entry count, name-suffix
/// alignment with `memory_ordering` + `width`, and unique names.
pub const BASELINE_SYMBOLS: &[Symbol] = &[
    // ── Atomic load (§synth-5-I): per-{acquire, relaxed} × 5 widths ──
    atomic_load(
        "sce_atomic_load_acquire_u8",
        "(*const u8) -> u8",
        Acquire,
        U8,
    ),
    atomic_load(
        "sce_atomic_load_acquire_u16",
        "(*const u16) -> u16",
        Acquire,
        U16,
    ),
    atomic_load(
        "sce_atomic_load_acquire_u32",
        "(*const u32) -> u32",
        Acquire,
        U32,
    ),
    atomic_load(
        "sce_atomic_load_acquire_u64",
        "(*const u64) -> u64",
        Acquire,
        U64,
    ),
    atomic_load(
        "sce_atomic_load_acquire_usize",
        "(*const usize) -> usize",
        Acquire,
        USize,
    ),
    atomic_load(
        "sce_atomic_load_relaxed_u8",
        "(*const u8) -> u8",
        Relaxed,
        U8,
    ),
    atomic_load(
        "sce_atomic_load_relaxed_u16",
        "(*const u16) -> u16",
        Relaxed,
        U16,
    ),
    atomic_load(
        "sce_atomic_load_relaxed_u32",
        "(*const u32) -> u32",
        Relaxed,
        U32,
    ),
    atomic_load(
        "sce_atomic_load_relaxed_u64",
        "(*const u64) -> u64",
        Relaxed,
        U64,
    ),
    atomic_load(
        "sce_atomic_load_relaxed_usize",
        "(*const usize) -> usize",
        Relaxed,
        USize,
    ),
    // ── seq_cst loads (the queue kind's SCQ emptiness counter):
    //    the one location whose access the Rust and C++ runtimes make
    //    sequentially consistent, so the C11 runtime needs the same ordering
    //    and not a fence stood in front of a weaker access.
    atomic_load(
        "sce_atomic_load_seq_cst_u8",
        "(*const u8) -> u8",
        SeqCst,
        U8,
    ),
    atomic_load(
        "sce_atomic_load_seq_cst_u16",
        "(*const u16) -> u16",
        SeqCst,
        U16,
    ),
    atomic_load(
        "sce_atomic_load_seq_cst_u32",
        "(*const u32) -> u32",
        SeqCst,
        U32,
    ),
    atomic_load(
        "sce_atomic_load_seq_cst_u64",
        "(*const u64) -> u64",
        SeqCst,
        U64,
    ),
    atomic_load(
        "sce_atomic_load_seq_cst_usize",
        "(*const usize) -> usize",
        SeqCst,
        USize,
    ),
    // ── Atomic store (§synth-5-I): per-{release, relaxed} × 5 widths ──
    atomic_store("sce_atomic_store_release_u8", "(*mut u8, u8)", Release, U8),
    atomic_store(
        "sce_atomic_store_release_u16",
        "(*mut u16, u16)",
        Release,
        U16,
    ),
    atomic_store(
        "sce_atomic_store_release_u32",
        "(*mut u32, u32)",
        Release,
        U32,
    ),
    atomic_store(
        "sce_atomic_store_release_u64",
        "(*mut u64, u64)",
        Release,
        U64,
    ),
    atomic_store(
        "sce_atomic_store_release_usize",
        "(*mut usize, usize)",
        Release,
        USize,
    ),
    atomic_store("sce_atomic_store_relaxed_u8", "(*mut u8, u8)", Relaxed, U8),
    atomic_store(
        "sce_atomic_store_relaxed_u16",
        "(*mut u16, u16)",
        Relaxed,
        U16,
    ),
    atomic_store(
        "sce_atomic_store_relaxed_u32",
        "(*mut u32, u32)",
        Relaxed,
        U32,
    ),
    atomic_store(
        "sce_atomic_store_relaxed_u64",
        "(*mut u64, u64)",
        Relaxed,
        U64,
    ),
    atomic_store(
        "sce_atomic_store_relaxed_usize",
        "(*mut usize, usize)",
        Relaxed,
        USize,
    ),
    atomic_store("sce_atomic_store_seq_cst_u8", "(*mut u8, u8)", SeqCst, U8),
    atomic_store(
        "sce_atomic_store_seq_cst_u16",
        "(*mut u16, u16)",
        SeqCst,
        U16,
    ),
    atomic_store(
        "sce_atomic_store_seq_cst_u32",
        "(*mut u32, u32)",
        SeqCst,
        U32,
    ),
    atomic_store(
        "sce_atomic_store_seq_cst_u64",
        "(*mut u64, u64)",
        SeqCst,
        U64,
    ),
    atomic_store(
        "sce_atomic_store_seq_cst_usize",
        "(*mut usize, usize)",
        SeqCst,
        USize,
    ),
    // ── CAS-weak (§synth-5-I): per-{acq_rel, release, relaxed} × 5 widths ──
    //    "returns old value" per spec comment.
    atomic_cas(
        "sce_atomic_cas_weak_acq_rel_u8",
        "(*mut u8, u8, u8) -> u8",
        AcqRel,
        U8,
        "atomic-cas-weak",
    ),
    atomic_cas(
        "sce_atomic_cas_weak_acq_rel_u16",
        "(*mut u16, u16, u16) -> u16",
        AcqRel,
        U16,
        "atomic-cas-weak",
    ),
    atomic_cas(
        "sce_atomic_cas_weak_acq_rel_u32",
        "(*mut u32, u32, u32) -> u32",
        AcqRel,
        U32,
        "atomic-cas-weak",
    ),
    atomic_cas(
        "sce_atomic_cas_weak_acq_rel_u64",
        "(*mut u64, u64, u64) -> u64",
        AcqRel,
        U64,
        "atomic-cas-weak",
    ),
    atomic_cas(
        "sce_atomic_cas_weak_acq_rel_usize",
        "(*mut usize, usize, usize) -> usize",
        AcqRel,
        USize,
        "atomic-cas-weak",
    ),
    atomic_cas(
        "sce_atomic_cas_weak_release_u8",
        "(*mut u8, u8, u8) -> u8",
        Release,
        U8,
        "atomic-cas-weak",
    ),
    atomic_cas(
        "sce_atomic_cas_weak_release_u16",
        "(*mut u16, u16, u16) -> u16",
        Release,
        U16,
        "atomic-cas-weak",
    ),
    atomic_cas(
        "sce_atomic_cas_weak_release_u32",
        "(*mut u32, u32, u32) -> u32",
        Release,
        U32,
        "atomic-cas-weak",
    ),
    atomic_cas(
        "sce_atomic_cas_weak_release_u64",
        "(*mut u64, u64, u64) -> u64",
        Release,
        U64,
        "atomic-cas-weak",
    ),
    atomic_cas(
        "sce_atomic_cas_weak_release_usize",
        "(*mut usize, usize, usize) -> usize",
        Release,
        USize,
        "atomic-cas-weak",
    ),
    atomic_cas(
        "sce_atomic_cas_weak_relaxed_u8",
        "(*mut u8, u8, u8) -> u8",
        Relaxed,
        U8,
        "atomic-cas-weak",
    ),
    atomic_cas(
        "sce_atomic_cas_weak_relaxed_u16",
        "(*mut u16, u16, u16) -> u16",
        Relaxed,
        U16,
        "atomic-cas-weak",
    ),
    atomic_cas(
        "sce_atomic_cas_weak_relaxed_u32",
        "(*mut u32, u32, u32) -> u32",
        Relaxed,
        U32,
        "atomic-cas-weak",
    ),
    atomic_cas(
        "sce_atomic_cas_weak_relaxed_u64",
        "(*mut u64, u64, u64) -> u64",
        Relaxed,
        U64,
        "atomic-cas-weak",
    ),
    atomic_cas(
        "sce_atomic_cas_weak_relaxed_usize",
        "(*mut usize, usize, usize) -> usize",
        Relaxed,
        USize,
        "atomic-cas-weak",
    ),
    // ── CAS-strong (§synth-5-I): per-{acq_rel, release, relaxed} × 5 widths ──
    atomic_cas(
        "sce_atomic_cas_strong_acq_rel_u8",
        "(*mut u8, u8, u8) -> u8",
        AcqRel,
        U8,
        "atomic-cas-strong",
    ),
    atomic_cas(
        "sce_atomic_cas_strong_acq_rel_u16",
        "(*mut u16, u16, u16) -> u16",
        AcqRel,
        U16,
        "atomic-cas-strong",
    ),
    atomic_cas(
        "sce_atomic_cas_strong_acq_rel_u32",
        "(*mut u32, u32, u32) -> u32",
        AcqRel,
        U32,
        "atomic-cas-strong",
    ),
    atomic_cas(
        "sce_atomic_cas_strong_acq_rel_u64",
        "(*mut u64, u64, u64) -> u64",
        AcqRel,
        U64,
        "atomic-cas-strong",
    ),
    atomic_cas(
        "sce_atomic_cas_strong_acq_rel_usize",
        "(*mut usize, usize, usize) -> usize",
        AcqRel,
        USize,
        "atomic-cas-strong",
    ),
    atomic_cas(
        "sce_atomic_cas_strong_release_u8",
        "(*mut u8, u8, u8) -> u8",
        Release,
        U8,
        "atomic-cas-strong",
    ),
    atomic_cas(
        "sce_atomic_cas_strong_release_u16",
        "(*mut u16, u16, u16) -> u16",
        Release,
        U16,
        "atomic-cas-strong",
    ),
    atomic_cas(
        "sce_atomic_cas_strong_release_u32",
        "(*mut u32, u32, u32) -> u32",
        Release,
        U32,
        "atomic-cas-strong",
    ),
    atomic_cas(
        "sce_atomic_cas_strong_release_u64",
        "(*mut u64, u64, u64) -> u64",
        Release,
        U64,
        "atomic-cas-strong",
    ),
    atomic_cas(
        "sce_atomic_cas_strong_release_usize",
        "(*mut usize, usize, usize) -> usize",
        Release,
        USize,
        "atomic-cas-strong",
    ),
    atomic_cas(
        "sce_atomic_cas_strong_relaxed_u8",
        "(*mut u8, u8, u8) -> u8",
        Relaxed,
        U8,
        "atomic-cas-strong",
    ),
    atomic_cas(
        "sce_atomic_cas_strong_relaxed_u16",
        "(*mut u16, u16, u16) -> u16",
        Relaxed,
        U16,
        "atomic-cas-strong",
    ),
    atomic_cas(
        "sce_atomic_cas_strong_relaxed_u32",
        "(*mut u32, u32, u32) -> u32",
        Relaxed,
        U32,
        "atomic-cas-strong",
    ),
    atomic_cas(
        "sce_atomic_cas_strong_relaxed_u64",
        "(*mut u64, u64, u64) -> u64",
        Relaxed,
        U64,
        "atomic-cas-strong",
    ),
    atomic_cas(
        "sce_atomic_cas_strong_relaxed_usize",
        "(*mut usize, usize, usize) -> usize",
        Relaxed,
        USize,
        "atomic-cas-strong",
    ),
    // ── fetch_add (§synth-5-I): per-{acq_rel, relaxed} × 5 widths ──
    atomic_fetch(
        "sce_atomic_fetch_add_acq_rel_u8",
        "(*mut u8, u8) -> u8",
        AcqRel,
        U8,
        "atomic-fetch-add",
    ),
    atomic_fetch(
        "sce_atomic_fetch_add_acq_rel_u16",
        "(*mut u16, u16) -> u16",
        AcqRel,
        U16,
        "atomic-fetch-add",
    ),
    atomic_fetch(
        "sce_atomic_fetch_add_acq_rel_u32",
        "(*mut u32, u32) -> u32",
        AcqRel,
        U32,
        "atomic-fetch-add",
    ),
    atomic_fetch(
        "sce_atomic_fetch_add_acq_rel_u64",
        "(*mut u64, u64) -> u64",
        AcqRel,
        U64,
        "atomic-fetch-add",
    ),
    atomic_fetch(
        "sce_atomic_fetch_add_acq_rel_usize",
        "(*mut usize, usize) -> usize",
        AcqRel,
        USize,
        "atomic-fetch-add",
    ),
    atomic_fetch(
        "sce_atomic_fetch_add_relaxed_u8",
        "(*mut u8, u8) -> u8",
        Relaxed,
        U8,
        "atomic-fetch-add",
    ),
    atomic_fetch(
        "sce_atomic_fetch_add_relaxed_u16",
        "(*mut u16, u16) -> u16",
        Relaxed,
        U16,
        "atomic-fetch-add",
    ),
    atomic_fetch(
        "sce_atomic_fetch_add_relaxed_u32",
        "(*mut u32, u32) -> u32",
        Relaxed,
        U32,
        "atomic-fetch-add",
    ),
    atomic_fetch(
        "sce_atomic_fetch_add_relaxed_u64",
        "(*mut u64, u64) -> u64",
        Relaxed,
        U64,
        "atomic-fetch-add",
    ),
    atomic_fetch(
        "sce_atomic_fetch_add_relaxed_usize",
        "(*mut usize, usize) -> usize",
        Relaxed,
        USize,
        "atomic-fetch-add",
    ),
    // ── fetch_sub (§synth-5-I): per-{acq_rel, relaxed} × 5 widths ──
    atomic_fetch(
        "sce_atomic_fetch_sub_acq_rel_u8",
        "(*mut u8, u8) -> u8",
        AcqRel,
        U8,
        "atomic-fetch-sub",
    ),
    atomic_fetch(
        "sce_atomic_fetch_sub_acq_rel_u16",
        "(*mut u16, u16) -> u16",
        AcqRel,
        U16,
        "atomic-fetch-sub",
    ),
    atomic_fetch(
        "sce_atomic_fetch_sub_acq_rel_u32",
        "(*mut u32, u32) -> u32",
        AcqRel,
        U32,
        "atomic-fetch-sub",
    ),
    atomic_fetch(
        "sce_atomic_fetch_sub_acq_rel_u64",
        "(*mut u64, u64) -> u64",
        AcqRel,
        U64,
        "atomic-fetch-sub",
    ),
    atomic_fetch(
        "sce_atomic_fetch_sub_acq_rel_usize",
        "(*mut usize, usize) -> usize",
        AcqRel,
        USize,
        "atomic-fetch-sub",
    ),
    atomic_fetch(
        "sce_atomic_fetch_sub_relaxed_u8",
        "(*mut u8, u8) -> u8",
        Relaxed,
        U8,
        "atomic-fetch-sub",
    ),
    atomic_fetch(
        "sce_atomic_fetch_sub_relaxed_u16",
        "(*mut u16, u16) -> u16",
        Relaxed,
        U16,
        "atomic-fetch-sub",
    ),
    atomic_fetch(
        "sce_atomic_fetch_sub_relaxed_u32",
        "(*mut u32, u32) -> u32",
        Relaxed,
        U32,
        "atomic-fetch-sub",
    ),
    atomic_fetch(
        "sce_atomic_fetch_sub_relaxed_u64",
        "(*mut u64, u64) -> u64",
        Relaxed,
        U64,
        "atomic-fetch-sub",
    ),
    atomic_fetch(
        "sce_atomic_fetch_sub_relaxed_usize",
        "(*mut usize, usize) -> usize",
        Relaxed,
        USize,
        "atomic-fetch-sub",
    ),
    // ── fetch_or (§synth-5-I): per-{acq_rel, relaxed} × 5 widths ──
    atomic_fetch(
        "sce_atomic_fetch_or_acq_rel_u8",
        "(*mut u8, u8) -> u8",
        AcqRel,
        U8,
        "atomic-fetch-or",
    ),
    atomic_fetch(
        "sce_atomic_fetch_or_acq_rel_u16",
        "(*mut u16, u16) -> u16",
        AcqRel,
        U16,
        "atomic-fetch-or",
    ),
    atomic_fetch(
        "sce_atomic_fetch_or_acq_rel_u32",
        "(*mut u32, u32) -> u32",
        AcqRel,
        U32,
        "atomic-fetch-or",
    ),
    atomic_fetch(
        "sce_atomic_fetch_or_acq_rel_u64",
        "(*mut u64, u64) -> u64",
        AcqRel,
        U64,
        "atomic-fetch-or",
    ),
    atomic_fetch(
        "sce_atomic_fetch_or_acq_rel_usize",
        "(*mut usize, usize) -> usize",
        AcqRel,
        USize,
        "atomic-fetch-or",
    ),
    atomic_fetch(
        "sce_atomic_fetch_or_relaxed_u8",
        "(*mut u8, u8) -> u8",
        Relaxed,
        U8,
        "atomic-fetch-or",
    ),
    atomic_fetch(
        "sce_atomic_fetch_or_relaxed_u16",
        "(*mut u16, u16) -> u16",
        Relaxed,
        U16,
        "atomic-fetch-or",
    ),
    atomic_fetch(
        "sce_atomic_fetch_or_relaxed_u32",
        "(*mut u32, u32) -> u32",
        Relaxed,
        U32,
        "atomic-fetch-or",
    ),
    atomic_fetch(
        "sce_atomic_fetch_or_relaxed_u64",
        "(*mut u64, u64) -> u64",
        Relaxed,
        U64,
        "atomic-fetch-or",
    ),
    atomic_fetch(
        "sce_atomic_fetch_or_relaxed_usize",
        "(*mut usize, usize) -> usize",
        Relaxed,
        USize,
        "atomic-fetch-or",
    ),
    // ── fetch_and (§synth-5-I): per-{acq_rel, relaxed} × 5 widths ──
    atomic_fetch(
        "sce_atomic_fetch_and_acq_rel_u8",
        "(*mut u8, u8) -> u8",
        AcqRel,
        U8,
        "atomic-fetch-and",
    ),
    atomic_fetch(
        "sce_atomic_fetch_and_acq_rel_u16",
        "(*mut u16, u16) -> u16",
        AcqRel,
        U16,
        "atomic-fetch-and",
    ),
    atomic_fetch(
        "sce_atomic_fetch_and_acq_rel_u32",
        "(*mut u32, u32) -> u32",
        AcqRel,
        U32,
        "atomic-fetch-and",
    ),
    atomic_fetch(
        "sce_atomic_fetch_and_acq_rel_u64",
        "(*mut u64, u64) -> u64",
        AcqRel,
        U64,
        "atomic-fetch-and",
    ),
    atomic_fetch(
        "sce_atomic_fetch_and_acq_rel_usize",
        "(*mut usize, usize) -> usize",
        AcqRel,
        USize,
        "atomic-fetch-and",
    ),
    atomic_fetch(
        "sce_atomic_fetch_and_relaxed_u8",
        "(*mut u8, u8) -> u8",
        Relaxed,
        U8,
        "atomic-fetch-and",
    ),
    atomic_fetch(
        "sce_atomic_fetch_and_relaxed_u16",
        "(*mut u16, u16) -> u16",
        Relaxed,
        U16,
        "atomic-fetch-and",
    ),
    atomic_fetch(
        "sce_atomic_fetch_and_relaxed_u32",
        "(*mut u32, u32) -> u32",
        Relaxed,
        U32,
        "atomic-fetch-and",
    ),
    atomic_fetch(
        "sce_atomic_fetch_and_relaxed_u64",
        "(*mut u64, u64) -> u64",
        Relaxed,
        U64,
        "atomic-fetch-and",
    ),
    atomic_fetch(
        "sce_atomic_fetch_and_relaxed_usize",
        "(*mut usize, usize) -> usize",
        Relaxed,
        USize,
        "atomic-fetch-and",
    ),
    // ── Exchange (the queue kind's intrusive list, §synth-5-P): stores a value
    //    and returns the old one in one step, which the list's push needs to be
    //    wait-free — a compare-and-swap loop would make it lock-free. Only the
    //    acq_rel form is in the whitelist, the one the list uses.
    atomic_fetch(
        "sce_atomic_xchg_acq_rel_u8",
        "(*mut u8, u8) -> u8",
        AcqRel,
        U8,
        "atomic-xchg",
    ),
    atomic_fetch(
        "sce_atomic_xchg_acq_rel_u16",
        "(*mut u16, u16) -> u16",
        AcqRel,
        U16,
        "atomic-xchg",
    ),
    atomic_fetch(
        "sce_atomic_xchg_acq_rel_u32",
        "(*mut u32, u32) -> u32",
        AcqRel,
        U32,
        "atomic-xchg",
    ),
    atomic_fetch(
        "sce_atomic_xchg_acq_rel_u64",
        "(*mut u64, u64) -> u64",
        AcqRel,
        U64,
        "atomic-xchg",
    ),
    atomic_fetch(
        "sce_atomic_xchg_acq_rel_usize",
        "(*mut usize, usize) -> usize",
        AcqRel,
        USize,
        "atomic-xchg",
    ),
    // ── Fences (§synth-5-I): 4 atomic-fence × ord + compiler_barrier + dma_fence ──
    fence(
        "sce_atomic_fence_acquire",
        "()",
        Some(Acquire),
        "atomic-fence",
    ),
    fence(
        "sce_atomic_fence_release",
        "()",
        Some(Release),
        "atomic-fence",
    ),
    fence(
        "sce_atomic_fence_acq_rel",
        "()",
        Some(AcqRel),
        "atomic-fence",
    ),
    fence(
        "sce_atomic_fence_seq_cst",
        "()",
        Some(SeqCst),
        "atomic-fence",
    ),
    fence("sce_compiler_barrier", "()", None, "compiler-barrier"),
    fence("sce_dma_fence", "()", None, "dma-fence"),
    // ── Cache maintenance (§synth-5-I): 3 entries ──
    cache(
        "sce_dcache_clean_by_addr",
        "(*const c_void, usize)",
        "cache-clean",
    ),
    cache(
        "sce_dcache_invalidate_by_addr",
        "(*mut c_void, usize)",
        "cache-invalidate",
    ),
    cache(
        "sce_dcache_clean_invalidate_by_addr",
        "(*mut c_void, usize)",
        "cache-clean-invalidate",
    ),
    // ── Interrupt control (§synth-5-I): 2 entries ──
    irq("sce_irq_save", "() -> irq_state_t", "irq-save"),
    irq("sce_irq_restore", "(irq_state_t)", "irq-restore"),
];

/// Closed-set lookup over [`BASELINE_SYMBOLS`]. Returns the registry
/// entry whose `name` matches `name` exactly. Used by the validator's
/// parse-time rejection path.
pub fn lookup_symbol(name: &str) -> Option<&'static Symbol> {
    BASELINE_SYMBOLS.iter().find(|s| s.name == name)
}

/// Names of the three FSM-driven cache-maintenance intrinsics per
/// spec §synth-5-I. C5 uses this list to (a) reject
/// author authoring of the cache trio in `<sce:extern>` declarations
/// per §synth-5-E author-must-not, and (b) auto-inject the
/// 3 entries into `ParsedForge.externs` when a buffer-
/// pool with `cache-policy: maintain` is parsed so the `<sce:extern>` sidecar
/// emit picks them up automatically.
pub const CACHE_MAINTENANCE_TRIO: &[&str] = &[
    "sce_dcache_clean_by_addr",
    "sce_dcache_invalidate_by_addr",
    "sce_dcache_clean_invalidate_by_addr",
];

/// `true` when `name` is one of the §synth-5-I FSM-driven cache-maintenance
/// trio. Drives the `pool/cache-maintenance-misplaced` parse-time
/// rejection (§synth-5-E).
pub fn is_cache_maintenance_trio(name: &str) -> bool {
    CACHE_MAINTENANCE_TRIO.contains(&name)
}

/// Suffix-aware lookup hint for `extern/ordering-unspecified`. When
/// the author writes a base-name without an ordering suffix (e.g.
/// `sce_atomic_load`), this helper returns the list of legal
/// suffix-bearing names so the diagnostic's repair guidance can
/// surface them without requiring the validator to enumerate the
/// closed set itself.
///
/// Returns `None` when no symbol in the registry has `base_name` as a
/// strict prefix followed by `_<ord>_<width>`. That case is handled by
/// the wider `extern/symbol-not-in-whitelist` code instead.
pub fn ordering_suffix_completions(base_name: &str) -> Option<Vec<&'static str>> {
    // Atomic-family base prefixes — the only family where the spec
    // calls out `extern/ordering-unspecified` (§synth-5-I: "atomic
    // intrinsic invoked without explicit ordering suffix").
    const ATOMIC_BASES: &[&str] = &[
        "sce_atomic_load",
        "sce_atomic_store",
        "sce_atomic_cas_weak",
        "sce_atomic_cas_strong",
        "sce_atomic_fetch_add",
        "sce_atomic_fetch_sub",
        "sce_atomic_fetch_or",
        "sce_atomic_fetch_and",
        "sce_atomic_fence",
    ];
    if !ATOMIC_BASES.contains(&base_name) {
        return None;
    }
    let prefix = format!("{base_name}_");
    let mut hits: Vec<&'static str> = BASELINE_SYMBOLS
        .iter()
        .filter(|s| s.name.starts_with(&prefix) && s.memory_ordering.is_some())
        .map(|s| s.name)
        .collect();
    hits.sort_unstable();
    if hits.is_empty() {
        None
    } else {
        Some(hits)
    }
}

// ── The cost contract of each built-in operation ─────────────────────────
//
// docs/adr/0169, D2 item 5: an algorithm's cost, and a macrostep's, is counted
// in ticks, one per statement executed and one per operator or read of an
// expression. An operation the language names but no document writes out (a
// comparison of two texts, a key looked up in a map, a `<send>` put among the
// pending ones) costs more than one tick on a lane: what it costs at most is a
// term of its operand's bound, declared here as part of its contract, the
// worst case over the lanes, which every lane must meet (D8). The cost
// analysis (`crate::forge::cost_term`) reads a contract only through
// [`operation_cost`], so a contract is stated once.

/// A built-in operation whose cost is more than the one tick of its operator
/// (docs/adr/0169, D2 item 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Operation {
    /// An equality or an ordering of two texts or two byte strings: a walk
    /// of the shorter, one tick a byte.
    TextComparison,
    /// `a + b` of two texts: the text the two make, written a byte a tick.
    TextJoin,
    /// A text or a byte string stored whole in a place: copied a byte a tick.
    TextStore,
    /// A list, a map, a set or a record stored whole in a place: each cell it
    /// holds at its bound copied, a number or a byte a tick each, and a value whose
    /// kind the analysis does not read a count with no bound (docs/adr/0223, D5,
    /// as amended 2026-12-31). A statement whose tick is another operation's, a
    /// put, a `<send>` or a return, writes the value at the same cells beside it.
    WholeStore,
    /// A value appended to a buffer or a list: a text or a byte string a byte a
    /// tick, a number a tick, and a list, a record or a union each cell it holds at
    /// its bound (docs/adr/0223, D5, as amended 2026-12-31).
    Append,
    /// `has(m, k)`, `m[k]`, a put or a remove of a map or a set: a search
    /// of its entries, the worst case of a lane that keeps them in a list or whose
    /// index starts every key at one cell. The key is read once and compared with
    /// each entry's, a tick and each cell of it (docs/adr/0169, R4 as amended
    /// 2026-12-31).
    KeyedAccess,
    /// `has(m, k)`, `m[k]`, a put or a remove of a map or a set whose type
    /// names the sorted lookup (docs/adr/0263, D5): a binary search of its
    /// keys in order, one key compared for each halving of the entries, the
    /// key read once and each compared key a tick and each cell of it. The
    /// move of the positions after a put's or a remove's is `KeyedOrder`'s.
    KeyedSearch,
    /// A clear of a map or a set: each slot it took let go, the cell of each
    /// entry's key emptied with it and no other cell read (docs/adr/0108, D8
    /// as amended 2026-12-09).
    KeyedClear,
    /// A put into a map or a set whose type names its order, or a remove from
    /// one (docs/adr/0207, D5), or from one of the sorted lookup (docs/adr/0263,
    /// D5), beside its search (`KeyedAccess` or `KeyedSearch`): the
    /// positions of the order after its entry's, moved by one, and a remove's
    /// scan of the positions for its own. The calls of the comparison that
    /// place an absent key are the comparison's own work, one call for each
    /// halving of the entries ([`placing_comparisons`]).
    KeyedOrder,
    /// `matches(t, r)` or `search(t, r)` (docs/adr/0149, D1): the steps of the
    /// automaton of `r` over `t`. A table takes one for each byte. Thompson's
    /// automaton, which a literal past the build's `regexp_states` and every
    /// value is simulated by, enters each of its states once at most for each
    /// code point and once more where it starts (D7).
    TextTest,
    /// `regexp(t)` (docs/adr/0149, D3): its text read once by the grammar, a
    /// byte a tick, and its states counted without being written.
    RegexpRead,
    /// The automaton a test by a value of `regexp[N]` builds before it walks
    /// (docs/adr/0149, D3): each byte of the value may end a quantifier, which
    /// writes as many states as the build admits at most (a state it writes is
    /// written again where a count of 0 lets it go), and the ranges its classes
    /// write are sorted.
    RegexpBuild,
    /// A normal form of a text, or a test of one (docs/adr/0149, D5;
    /// docs/adr/0188, D1 and D2): each byte the text decomposes into read, and
    /// moved by the sort that puts the combining marks after one starter in
    /// canonical order, once for each halving of them. The test of a stabilised
    /// text decomposes and sorts nothing.
    Normalise,
    /// `member(object, 'name')` (docs/adr/0163, "Amendment (2026-12-25)", A3):
    /// the canonical text of the object walked from its start, each byte once.
    MemberRead,
    /// A codec's decode or encode called from a body: its frame read or
    /// written a byte a tick.
    CodecCall,
    /// An `<sce:lift>`: its text read once, by the JSON of a schema
    /// (docs/adr/0087, section 2) or by the grammar of a text codec
    /// (docs/adr/0163, D6), each in time linear in the text, a byte a tick. The
    /// record it writes and the refusal it keeps are stores beside it
    /// (`WholeStore`).
    Lift,
    /// A `<send>`: its event put among the pending delayed sends, in the
    /// order they come due, a search of them in the worst case.
    Send,
    /// A `<cancel>`: a search of the pending delayed sends for its id.
    Cancel,
    /// A `<raise>`, or a `<send>` to the session's own internal queue: one
    /// event put at the queue's end.
    Raise,
    /// A `<log>`: its text handed to the host's log a byte a tick.
    Log,
    /// An `<sce:action>`: the call of the host. What the host does in it is
    /// the host's, outside the ticks of the machine, an assumption every
    /// judgment of a macrostep names; its arguments are expressions, counted
    /// as every expression is.
    HostAction,
    /// The keys of a graph's tables ranked by the one comparison
    /// (docs/adr/0165, D5): a heapsort of each table's keys and a binary
    /// search of the vertices for each end of an arc, a tick for each
    /// comparison of two keys a number or a bool is, and a walk of the shorter
    /// text for each one of two texts (`TextComparison`).
    GraphRank,
    /// A search of a graph (docs/adr/0165, D5): each vertex taken from its
    /// queue or its heap, and each arc scanned, once.
    GraphSearch,
    /// The moves of a vertex in the binary heap of `<sce:shortest-paths>` and
    /// `<sce:topological-order>` (docs/adr/0165, D5 and C8): each insertion,
    /// decrease and removal moves it through at most the heap's levels, the
    /// binary digits of the vertices' bound.
    GraphHeap,
}

/// What one built-in operation costs at most: `base` ticks, and `per_unit`
/// more for each unit of what it is measured by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OperationCost {
    /// The operation the contract is of.
    pub operation: Operation,
    /// The ticks it costs whatever its operand holds.
    pub base: u64,
    /// The ticks it costs for each unit of [`Self::per`].
    pub per_unit: u64,
    /// What the cost grows with, as a reader of a refusal reads it; empty
    /// for an operation of constant cost.
    pub per: &'static str,
}

/// The cost contract of every built-in operation, one entry each, in the
/// order [`Operation`] declares them.
pub const OPERATION_COSTS: &[OperationCost] = &[
    OperationCost {
        operation: Operation::TextComparison,
        base: 1,
        per_unit: 1,
        per: "byte of the shorter operand",
    },
    OperationCost {
        operation: Operation::TextJoin,
        base: 1,
        per_unit: 1,
        per: "byte of the two operands",
    },
    OperationCost {
        operation: Operation::TextStore,
        base: 1,
        per_unit: 1,
        per: "byte of the value stored",
    },
    OperationCost {
        operation: Operation::WholeStore,
        base: 1,
        per_unit: 1,
        per: "cell of the value stored at its bound",
    },
    OperationCost {
        operation: Operation::Append,
        base: 1,
        per_unit: 1,
        per: "cell of the value appended at its bound",
    },
    OperationCost {
        operation: Operation::KeyedAccess,
        base: 1,
        per_unit: 1,
        per: "entry of the map or the set and cell of the keys read",
    },
    OperationCost {
        operation: Operation::KeyedSearch,
        base: 1,
        per_unit: 1,
        per: "halving of the entries and cell of the keys read",
    },
    OperationCost {
        operation: Operation::KeyedClear,
        base: 1,
        per_unit: 1,
        per: "entry of the map or the set",
    },
    OperationCost {
        operation: Operation::KeyedOrder,
        base: 1,
        per_unit: 1,
        per: "position of the order of the map or the set",
    },
    OperationCost {
        operation: Operation::TextTest,
        base: 1,
        per_unit: 1,
        per: "step of the automaton over the text",
    },
    OperationCost {
        operation: Operation::RegexpRead,
        base: 1,
        per_unit: 1,
        per: "byte of the regular expression",
    },
    OperationCost {
        operation: Operation::RegexpBuild,
        base: 1,
        per_unit: 1,
        per: "state written and range moved for a byte of the regular expression",
    },
    OperationCost {
        operation: Operation::Normalise,
        base: 1,
        per_unit: 1,
        per: "byte decomposed and moved by the sort of its marks",
    },
    OperationCost {
        operation: Operation::MemberRead,
        base: 1,
        per_unit: 1,
        per: "byte of the object",
    },
    OperationCost {
        operation: Operation::CodecCall,
        base: 1,
        per_unit: 1,
        per: "byte of the frame",
    },
    OperationCost {
        operation: Operation::Lift,
        base: 1,
        per_unit: 1,
        per: "byte of the text lifted",
    },
    OperationCost {
        operation: Operation::Send,
        base: 1,
        per_unit: 1,
        per: "pending delayed send",
    },
    OperationCost {
        operation: Operation::Cancel,
        base: 1,
        per_unit: 1,
        per: "pending delayed send",
    },
    OperationCost {
        operation: Operation::Raise,
        base: 1,
        per_unit: 0,
        per: "",
    },
    OperationCost {
        operation: Operation::Log,
        base: 1,
        per_unit: 1,
        per: "byte of the text logged",
    },
    OperationCost {
        operation: Operation::HostAction,
        base: 1,
        per_unit: 0,
        per: "",
    },
    OperationCost {
        operation: Operation::GraphRank,
        base: 1,
        per_unit: 1,
        per: "tick of a comparison of two keys of the graph's tables",
    },
    OperationCost {
        operation: Operation::GraphSearch,
        base: 1,
        per_unit: 1,
        per: "vertex taken or arc scanned",
    },
    OperationCost {
        operation: Operation::GraphHeap,
        base: 1,
        per_unit: 1,
        per: "level of the heap a vertex moves through",
    },
];

/// How many calls of its comparison a put of an absent key makes at most into
/// a map or a set of at most `entries` entries whose type names its order
/// (docs/adr/0207, D5): a binary search of the positions it holds, fewer than
/// `entries` where the key is put, one call for each halving of them, which
/// is the count of the binary digits of `entries`, none for no entry.
pub const fn placing_comparisons(entries: u64) -> u64 {
    (u64::BITS - entries.leading_zeros()) as u64
}

/// The cost contract of `operation` ([`OPERATION_COSTS`]).
pub fn operation_cost(operation: Operation) -> &'static OperationCost {
    OPERATION_COSTS
        .iter()
        .find(|cost| cost.operation == operation)
        .expect("OPERATION_COSTS holds a contract for every operation")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// Spec-verbatim entry count. 105 atomic + 6 fence + 3 cache + 2
    /// IRQ = 116. Drift here = a future spec edit reshaped the
    /// baseline; cross-check `BASELINE_SYMBOLS` against §synth-5-I
    /// before bumping the count.
    #[test]
    fn baseline_symbol_count_matches_spec() {
        assert_eq!(
            BASELINE_SYMBOLS.len(),
            116,
            "BASELINE_SYMBOLS drifted from §synth-5-I"
        );
    }

    #[test]
    fn baseline_symbol_names_unique() {
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for s in BASELINE_SYMBOLS {
            assert!(
                seen.insert(s.name),
                "duplicate symbol name in baseline: {}",
                s.name
            );
        }
    }

    #[test]
    fn lookup_symbol_finds_baseline_entries() {
        assert!(lookup_symbol("sce_atomic_load_acquire_u32").is_some());
        assert!(lookup_symbol("sce_dcache_clean_by_addr").is_some());
        assert!(lookup_symbol("sce_irq_save").is_some());
        assert!(
            lookup_symbol("sce_atomic_load").is_none(),
            "base-name without suffix must not resolve"
        );
        assert!(lookup_symbol("not_in_registry").is_none());
    }

    /// Drift guard: every atomic-family entry's name suffix must
    /// match its `memory_ordering` + `width` tags. A future macro
    /// regression that misspells `acq_rel` as `acqrel` (or pairs
    /// `Acquire` with `_release_` text) surfaces here, not at the
    /// downstream codegen template that emits the suffix.
    #[test]
    fn registry_atomic_suffixes_match() {
        for s in BASELINE_SYMBOLS {
            if let (Some(ord), Some(w)) = (s.memory_ordering, s.width) {
                let expected = format!("_{}_{}", ord.suffix(), w.suffix());
                assert!(
                    s.name.ends_with(&expected),
                    "{}: expected to end with {expected}",
                    s.name
                );
            }
        }
    }

    #[test]
    fn ordering_suffix_completions_lists_all_load_widths() {
        let hits = ordering_suffix_completions("sce_atomic_load")
            .expect("`sce_atomic_load` is an atomic-family base");
        // 3 orderings (acquire, relaxed, seq_cst) × 5 widths = 15 hits.
        assert_eq!(hits.len(), 15, "got {hits:?}");
    }

    #[test]
    fn ordering_suffix_completions_returns_none_on_non_atomic() {
        assert!(ordering_suffix_completions("sce_dcache_clean_by_addr").is_none());
        assert!(ordering_suffix_completions("sce_irq_save").is_none());
        assert!(ordering_suffix_completions("not_a_base").is_none());
    }

    /// docs/adr/0207, D5: the binary search that places an absent key in a
    /// map's order halves the fewer than `n` positions it searches once a
    /// call of the comparison, a range of `s` positions leaving at most
    /// `s / 2`, so it calls the comparison at most once for each binary digit
    /// of `n`. Turns red if the count is one short for a bound whose search
    /// of `n - 1` positions needs every digit.
    #[test]
    fn a_placing_put_calls_its_comparison_once_for_each_halving() {
        assert_eq!(placing_comparisons(0), 0);
        assert_eq!(placing_comparisons(1), 1);
        assert_eq!(placing_comparisons(2), 2);
        assert_eq!(placing_comparisons(8), 4);
        assert_eq!(placing_comparisons(64), 7);
        assert_eq!(placing_comparisons(4096), 13);
        for n in 1..=300u64 {
            let most = (0..n)
                .map(|positions| {
                    let (mut left, mut halvings) = (positions, 0u64);
                    while left > 0 {
                        left /= 2;
                        halvings += 1;
                    }
                    halvings
                })
                .max()
                .unwrap_or(0);
            assert!(most <= placing_comparisons(n), "bound {n}");
        }
    }

    /// Every operation has one contract, in the order the operations are
    /// declared, so a new operation is costed before any analysis reads it.
    #[test]
    fn every_operation_has_one_cost_contract() {
        let operations: Vec<Operation> = OPERATION_COSTS.iter().map(|c| c.operation).collect();
        let mut sorted = operations.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(
            operations, sorted,
            "one contract each, in declaration order"
        );
        assert_eq!(operations.len(), 24, "a contract for every operation");
        for cost in OPERATION_COSTS {
            assert!(
                cost.base >= 1,
                "{:?} costs less than its operator",
                cost.operation
            );
            assert_eq!(
                cost.per_unit == 0,
                cost.per.is_empty(),
                "{:?} names what it grows with exactly when it grows",
                cost.operation
            );
        }
    }

    #[test]
    fn abi_round_trip() {
        assert_eq!(Abi::from_attr("c"), Some(Abi::C));
        assert_eq!(Abi::from_attr("rust"), Some(Abi::Rust));
        assert!(Abi::from_attr("system").is_none());
        assert_eq!(Abi::C.as_attr(), "c");
        assert_eq!(Abi::Rust.as_attr(), "rust");
    }
}
