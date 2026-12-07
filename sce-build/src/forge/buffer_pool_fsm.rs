// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// SCE Forge: Buffer-pool slot-lifecycle FSM (SCE Protocol-Synthesis RFC §synth-5-E).
// Single source of truth for the canonical 7-state
// FSM declared by the `buffer-pool` kind itself; consumed by the Rust
// + C11 buffer-pool templates as the contract that pins their
// phantom-typed (Rust) and tag-checked (C11) APIs to the same edge
// set.
//
// Per spec §synth-5-E: "modeled as a fixed FSM, declared
// canonically by the kind itself (not authored per pool)" — the table
// below is therefore a `const`, not a per-pool field. Future bus
// masters (hardware crypto, compression IP, GPU/NPU DMA) will *add*
// states under §synth-5-E ("FSM extension policy"); the
// existing seven states + eleven edges are stable across that
// extension and the Rust phantom-type API is preserved.

/// One of the seven slot ownership states. Spec §synth-5-E.
///
/// Discriminant values are stable: the C11 backend emits these as
/// `sce_slot_state_t` enum values for runtime tag checks, and the
/// generated `STATE_COUNT` constant in both backends must match
/// `STATES.len()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum SlotState {
    /// On freelist, no holder.
    Free = 0,
    /// Exclusive CPU write (encode TX, build reassembly).
    CpuMut = 1,
    /// TX descriptor queued, DMA not started.
    DmaArmedTx = 2,
    /// DMA actively reading slot for TX.
    DmaBusyTx = 3,
    /// RX descriptor armed, peripheral not yet writing.
    DmaArmedRx = 4,
    /// DMA actively writing slot from peripheral.
    DmaBusyRx = 5,
    /// Shared CPU read (parse decoded slot, dispatch handler).
    CpuRef = 6,
}

impl SlotState {
    /// Stable lower-snake-case name matching the spec body. Used by
    /// the Rust template to render phantom-marker names and by C11
    /// to render the enum-variant identifier.
    pub fn spec_name(self) -> &'static str {
        match self {
            Self::Free => "free",
            Self::CpuMut => "cpu-mut",
            Self::DmaArmedTx => "dma-armed-tx",
            Self::DmaBusyTx => "dma-busy-tx",
            Self::DmaArmedRx => "dma-armed-rx",
            Self::DmaBusyRx => "dma-busy-rx",
            Self::CpuRef => "cpu-ref",
        }
    }

    /// PascalCase form for Rust phantom-marker types.
    pub fn pascal_name(self) -> &'static str {
        match self {
            Self::Free => "Free",
            Self::CpuMut => "CpuMut",
            Self::DmaArmedTx => "DmaArmedTx",
            Self::DmaBusyTx => "DmaBusyTx",
            Self::DmaArmedRx => "DmaArmedRx",
            Self::DmaBusyRx => "DmaBusyRx",
            Self::CpuRef => "CpuRef",
        }
    }

    /// Whether the emitted API can hand author code a handle in this
    /// state — a `Slot<S>` on Rust, a tagged `sce_slot_handle_t` on
    /// C11.
    ///
    /// This is what decides the *shape* of an edge leaving the state,
    /// and both backends read it. An edge leaving a holdable state
    /// consumes the caller's handle, so the old state's handle is
    /// invalidated by the move (Rust) or retagged in place (C11). An
    /// edge leaving a non-holdable state has no handle to consume by
    /// construction — the slot belongs to the DMA controller or the
    /// peripheral, which signal completion with a channel/descriptor
    /// index and nothing else — so those edges are keyed by slot
    /// index and mint the resulting handle instead.
    ///
    /// `free` is not holdable: a free slot is held by the pool, and
    /// handing out a handle to it is precisely the aliasing the
    /// freelist exists to prevent.
    pub fn is_holdable(self) -> bool {
        matches!(self, Self::CpuMut | Self::CpuRef | Self::DmaArmedRx)
    }

    /// Whether a bus master owns the slot in this state rather than the
    /// CPU.
    ///
    /// Distinct from [`Self::is_holdable`], which asks whether the
    /// emitted API can hand author code a handle: `dma-armed-rx` is
    /// both — the peripheral owns the buffer while the author still
    /// holds the handle it needs to write the descriptor.
    ///
    /// An edge *into* one of these is a hand-off, which is what the
    /// spec's deferred cache-clean comes due on.
    pub fn is_dma_owned(self) -> bool {
        matches!(
            self,
            Self::DmaArmedTx | Self::DmaBusyTx | Self::DmaArmedRx | Self::DmaBusyRx
        )
    }

    /// Whether the emitted API must be able to hand out this slot's
    /// address while it is in this state.
    ///
    /// A bus master cannot be pointed at a slot it has not been given
    /// the address of, and the states that can produce an address
    /// today — `cpu-mut` and `cpu-ref`, through `read` / `write` — are
    /// exactly the two a bus master never owns. So the arm edges
    /// hand out a handle that names a slot the peripheral is about to
    /// use and offers no way to say *where* it is, which is the shape
    /// a driver stalls on: `link_arm_rx` yields a `Slot<DmaArmedRx>`,
    /// the MAC wants a `uint8_t *`, and nothing bridges the two.
    ///
    /// Derived rather than listed: a hand-off is an edge that crosses
    /// into bus-master ownership, so the states that need to publish
    /// an address are the [`Self::is_dma_owned`] ones reachable from a
    /// state that is not. That is `dma-armed-tx` and `dma-armed-rx` —
    /// the two `dma-busy-*` states are entered from their own armed
    /// state, by which point the address is already in the
    /// peripheral's descriptor and re-publishing it would name memory
    /// the bus master is actively using. A bus master added under the
    /// §synth-5-E FSM extension policy inherits the
    /// requirement from its edges instead of having to be remembered.
    pub fn publishes_bus_address(self) -> bool {
        self.is_dma_owned()
            && TRANSITIONS
                .iter()
                .any(|t| t.to == self && !t.from.is_dma_owned())
    }

    /// Which way the bytes move while a bus master owns the slot, or
    /// `None` when no bus master does.
    ///
    /// This is what picks the constness of the published address: a
    /// device that reads the slot gets `*const u8` / `const uint8_t *`,
    /// one that writes it gets `*mut u8` / `uint8_t *`. Handing a
    /// writable pointer to a TX path would let a driver mutate a
    /// buffer the DMA controller is mid-way through reading and have
    /// the type system agree with it.
    ///
    /// `dma_direction_agrees_with_the_cache_annotation` cross-checks
    /// every answer here against the cache-maintenance annotation on
    /// the edge into the state, which is derived from the same
    /// physical fact by a different route: a hand-off to a device that
    /// reads needs the CPU's writes cleaned out to memory first, and
    /// one to a device that writes needs the CPU's stale lines
    /// invalidated.
    pub fn bus_direction(self) -> Option<BusDirection> {
        match self {
            Self::DmaArmedTx | Self::DmaBusyTx => Some(BusDirection::DeviceReads),
            Self::DmaArmedRx | Self::DmaBusyRx => Some(BusDirection::DeviceWrites),
            Self::Free | Self::CpuMut | Self::CpuRef => None,
        }
    }

    /// Emitted name of this state's address accessor, or `None` when
    /// the state publishes no address.
    ///
    /// Derived from [`Self::spec_name`] so the two backends spell the
    /// accessor identically and a state added later names its own
    /// accessor rather than waiting for a template to be taught one.
    pub fn address_op_name(self) -> Option<String> {
        self.publishes_bus_address()
            .then(|| format!("{}_ptr", self.spec_name().replace('-', "_")))
    }

    /// What holding a handle in this state means, as the emitted
    /// marker's doc comment — one entry per rendered `///` line.
    ///
    /// Pre-wrapped rather than one long sentence because the caller is
    /// a template: Jinja cannot reflow, so a single string would emit a
    /// doc line several times the width of every other comment in the
    /// generated file.
    ///
    /// Lives beside the state rather than in the template so a state
    /// added under the §synth-5-E FSM extension policy arrives with its
    /// meaning attached instead of inheriting a generic sentence. Only
    /// holdable states are emitted as markers (see [`Self::is_holdable`]);
    /// the rest state why they are not, which is worth recording where
    /// someone reading the table will ask.
    pub fn holder_doc_lines(self) -> &'static [&'static str] {
        match self {
            Self::Free => &["On the freelist — held by the pool, never by author code."],
            Self::CpuMut => &[
                "Held by author code while the slot is in exclusive",
                "CPU-write state.",
            ],
            Self::DmaArmedTx => &[
                "TX descriptor queued. Owned by the DMA controller, so the",
                "edges leaving it are keyed by slot index.",
            ],
            Self::DmaBusyTx => &[
                "The DMA controller is reading the slot for TX. Reached by",
                "slot index.",
            ],
            Self::DmaArmedRx => &[
                "Returned from `link_arm_rx` so the author can register the",
                "slot index with the peripheral's RX descriptor. Hand it to",
                "`dma_start_rx` when the peripheral begins writing.",
            ],
            Self::DmaBusyRx => &[
                "The peripheral is writing the slot. Reached by slot index;",
                "`rx_complete` yields the readable `cpu-ref` handle.",
            ],
            Self::CpuRef => &[
                "Held by author code while the slot is in shared CPU-read",
                "state (post-RX-IRQ).",
            ],
        }
    }

    /// SCREAMING_SNAKE_CASE form for C11 enum variants
    /// (`SCE_SLOT_<name>` is the full identifier).
    pub fn c_enum_suffix(self) -> &'static str {
        match self {
            Self::Free => "FREE",
            Self::CpuMut => "CPU_MUT",
            Self::DmaArmedTx => "DMA_ARMED_TX",
            Self::DmaBusyTx => "DMA_BUSY_TX",
            Self::DmaArmedRx => "DMA_ARMED_RX",
            Self::DmaBusyRx => "DMA_BUSY_RX",
            Self::CpuRef => "CPU_REF",
        }
    }
}

/// Which way bytes move across the bus while a bus master owns a
/// slot. Spec §synth-5-E names the two directions in
/// the state descriptions themselves ("DMA actively reading slot for
/// TX" / "DMA actively writing slot from peripheral").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BusDirection {
    /// The device reads the slot; the CPU produced the bytes.
    DeviceReads,
    /// The device writes the slot; the CPU must not read until the
    /// completion edge.
    DeviceWrites,
}

/// Stable enumeration of all states. Order matches discriminant.
pub const STATES: [SlotState; 7] = [
    SlotState::Free,
    SlotState::CpuMut,
    SlotState::DmaArmedTx,
    SlotState::DmaBusyTx,
    SlotState::DmaArmedRx,
    SlotState::DmaBusyRx,
    SlotState::CpuRef,
];

/// Cache-maintenance annotation on a transition edge. Spec §synth-5-E.
/// The IR carries this annotation; per-edge
/// emission has no consumer — the shipped cache-maintenance emit
/// (item C5) gates on the pool-level `cache-policy: maintain` flag
/// instead, so per-edge gating is not implemented until a consumer
/// needs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheOp {
    /// No cache maintenance on this edge.
    None,
    /// `cache_clean_by_addr(slot, len)` flushes pending CPU writes
    /// before DMA reads.
    CleanIfMaintain,
    /// `cache_invalidate_by_addr(slot, len)` evicts speculative /
    /// post-DMA stale lines. The Rx-arm pre-invalidate is gated on
    /// `platform.has_speculative_prefetch == true` (§synth-5-E);
    /// post-Rx invalidate is unconditional under `maintain`.
    InvalidateIfMaintain { gated_speculative: bool },
    /// `cache_clean_by_addr(slot, len)` on next CPU→DMA hand-off
    /// after in-place mutate (cpu-ref → cpu-mut). §synth-5-E.
    CleanOnNextHandOff,
}

/// One legal edge of the slot-lifecycle FSM. Spec §synth-5-E.
#[derive(Debug, Clone, Copy)]
pub struct Transition {
    /// Source state.
    pub from: SlotState,
    /// Target state.
    pub to: SlotState,
    /// Human-readable trigger label from the spec body — mirrors the
    /// right-hand side of the spec's transition table verbatim.
    pub trigger: &'static str,
    /// Cache-maintenance annotation (§synth-5-E; carried
    /// in the IR, not yet consumed by emission — see [`CacheOp`]).
    pub cache_op: CacheOp,
    /// Whether author code can directly invoke this edge through
    /// the public author-visible API (§synth-5-E). False
    /// for IRQ-driven, peripheral-driven, and intermediate edges
    /// that the runtime owns.
    pub author_callable: bool,
    /// Identifier form of [`Self::trigger`] — the name both backends
    /// emit for this edge (`Slot::<op_name>` on Rust,
    /// `<pool>_<op_name>` on C11). Rendering from one field is what
    /// keeps the two backends from drifting into different spellings
    /// of the same transition; `pool_return` deliberately repeats
    /// because §synth-5-E gives `cpu-mut → free` and
    /// `cpu-ref → free` a single author-visible operation.
    pub op_name: &'static str,
}

/// The eleven legal transitions, verbatim from spec §synth-5-E.
/// Every emitted slot operation maps to one entry; the
/// FSM is total per §synth-5-E ("every emitted operation that
/// touches a slot maps to a transition").
pub const TRANSITIONS: [Transition; 11] = [
    Transition {
        from: SlotState::Free,
        to: SlotState::CpuMut,
        trigger: "pool_acquire_for_encode()",
        op_name: "pool_acquire_for_encode",
        cache_op: CacheOp::None,
        author_callable: true,
    },
    Transition {
        from: SlotState::CpuMut,
        to: SlotState::DmaArmedTx,
        trigger: "link_arm_tx(slot)",
        op_name: "link_arm_tx",
        cache_op: CacheOp::CleanIfMaintain,
        author_callable: true,
    },
    Transition {
        from: SlotState::DmaArmedTx,
        to: SlotState::DmaBusyTx,
        trigger: "DMA controller signal",
        op_name: "dma_start_tx",
        cache_op: CacheOp::None,
        author_callable: false,
    },
    Transition {
        from: SlotState::DmaBusyTx,
        to: SlotState::Free,
        trigger: "TX-complete IRQ; pool_return(slot)",
        op_name: "tx_complete",
        cache_op: CacheOp::None,
        author_callable: false,
    },
    Transition {
        from: SlotState::Free,
        to: SlotState::DmaArmedRx,
        trigger: "link_arm_rx(slot)",
        op_name: "link_arm_rx",
        cache_op: CacheOp::InvalidateIfMaintain {
            gated_speculative: true,
        },
        author_callable: true,
    },
    Transition {
        from: SlotState::DmaArmedRx,
        to: SlotState::DmaBusyRx,
        trigger: "peripheral start",
        op_name: "dma_start_rx",
        cache_op: CacheOp::None,
        author_callable: false,
    },
    Transition {
        from: SlotState::DmaBusyRx,
        to: SlotState::CpuRef,
        trigger: "RX-complete IRQ",
        op_name: "rx_complete",
        cache_op: CacheOp::InvalidateIfMaintain {
            gated_speculative: false,
        },
        author_callable: false,
    },
    Transition {
        from: SlotState::CpuRef,
        to: SlotState::Free,
        trigger: "handler complete; pool_return(slot)",
        op_name: "pool_return",
        cache_op: CacheOp::None,
        author_callable: true,
    },
    Transition {
        from: SlotState::CpuRef,
        to: SlotState::CpuMut,
        trigger: "in-place mutate",
        op_name: "mutate_in_place",
        cache_op: CacheOp::CleanOnNextHandOff,
        author_callable: false,
    },
    Transition {
        from: SlotState::CpuMut,
        to: SlotState::Free,
        trigger: "abort encode (error path)",
        op_name: "pool_return",
        cache_op: CacheOp::None,
        author_callable: true,
    },
    Transition {
        from: SlotState::DmaArmedTx,
        to: SlotState::CpuMut,
        trigger: "un-arm before DMA start (error path)",
        op_name: "un_arm_tx",
        cache_op: CacheOp::None,
        author_callable: false,
    },
];

/// Number of declared states. Constant for codegen consumers; the
/// emitted `STATE_COUNT` in both backends must match this.
pub const STATE_COUNT: usize = STATES.len();

/// Number of declared transitions. Constant for codegen consumers;
/// the emitted `TRANSITION_COUNT` in both backends must match this.
pub const TRANSITION_COUNT: usize = TRANSITIONS.len();

/// True iff `(from, to)` is one of the declared transitions.
/// Linear scan is fine for an 11-element table; this is a codegen-
/// time helper, not a hot-path query.
pub fn is_allowed(from: SlotState, to: SlotState) -> bool {
    TRANSITIONS.iter().any(|t| t.from == from && t.to == to)
}

/// All transitions whose `from` state matches `state`. Used by the
/// codegen layer to enumerate the legal next-edges from a given
/// holder state when emitting phantom-typed accessor methods.
pub fn transitions_from(state: SlotState) -> impl Iterator<Item = &'static Transition> {
    TRANSITIONS.iter().filter(move |t| t.from == state)
}

/// All transitions that author code can directly invoke via the
/// public author-visible API (§synth-5-E). Excludes
/// IRQ-driven and intermediate edges. Used by the codegen layer
/// to pick which edges become public methods on `Slot<state>` /
/// the C11 handle.
pub fn author_callable_transitions() -> impl Iterator<Item = &'static Transition> {
    TRANSITIONS.iter().filter(|t| t.author_callable)
}

/// The edges the runtime owns: the DMA controller signal, the
/// peripheral start, the TX/RX completion IRQs, the un-arm error
/// path, and the in-place mutate. Exactly the complement of
/// [`author_callable_transitions`].
///
/// These are emitted too, as an explicitly-`unsafe` seam that the
/// driver or ISR calls. Leaving them unemitted does not make them
/// unreachable — it makes the pool a one-way sink. `free →
/// dma-armed-{tx,rx}` are author-callable, so a pool with no seam
/// can be drained but never refilled: `dma-busy-tx → free` and
/// `dma-busy-rx → cpu-ref` are the only paths back to the freelist
/// and both live here. §synth-5-E states the FSM is total over
/// emitted operations, which is only true of an emit that carries
/// every edge.
///
/// `unsafe` is the honest marker rather than a naming convention:
/// calling one of these before the hardware event it names hands out
/// a view of memory the peripheral is still writing.
pub fn runtime_seam_transitions() -> impl Iterator<Item = &'static Transition> {
    TRANSITIONS.iter().filter(|t| !t.author_callable)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states_count_matches_spec() {
        assert_eq!(STATE_COUNT, 7, "§synth-5-E declares seven states");
    }

    #[test]
    fn transitions_count_matches_spec() {
        assert_eq!(
            TRANSITION_COUNT, 11,
            "§synth-5-E declares eleven legal transitions"
        );
    }

    #[test]
    fn each_state_has_a_distinct_discriminant() {
        let mut seen = std::collections::HashSet::new();
        for s in STATES.iter() {
            assert!(seen.insert(*s as u8), "discriminant collision for {:?}", s);
        }
        assert_eq!(seen.len(), STATE_COUNT);
    }

    #[test]
    fn spec_names_are_unique_and_lower_kebab() {
        let mut seen = std::collections::HashSet::new();
        for s in STATES.iter() {
            let name = s.spec_name();
            assert!(seen.insert(name), "duplicate spec_name for {:?}", s);
            assert!(
                name.chars().all(|c| c.is_ascii_lowercase() || c == '-'),
                "spec_name {:?} must be lower-kebab-case",
                name,
            );
        }
    }

    #[test]
    fn pascal_names_are_unique_and_pascal_case() {
        let mut seen = std::collections::HashSet::new();
        for s in STATES.iter() {
            let name = s.pascal_name();
            assert!(seen.insert(name), "duplicate pascal_name for {:?}", s);
            // First char uppercase, no hyphen / underscore.
            let first = name.chars().next().expect("pascal_name non-empty");
            assert!(
                first.is_ascii_uppercase(),
                "pascal_name {:?} must start uppercase",
                name
            );
            assert!(
                !name.contains('-'),
                "pascal_name {:?} must not contain '-'",
                name
            );
            assert!(
                !name.contains('_'),
                "pascal_name {:?} must not contain '_'",
                name
            );
        }
    }

    #[test]
    fn c_enum_suffixes_are_unique_and_screaming_snake() {
        let mut seen = std::collections::HashSet::new();
        for s in STATES.iter() {
            let name = s.c_enum_suffix();
            assert!(seen.insert(name), "duplicate c_enum_suffix for {:?}", s);
            assert!(
                name.chars().all(|c| c.is_ascii_uppercase() || c == '_'),
                "c_enum_suffix {:?} must be SCREAMING_SNAKE",
                name,
            );
        }
    }

    /// Every transition declared in the spec is reachable through
    /// `is_allowed`. Pins the eleven edges verbatim.
    #[test]
    fn all_eleven_spec_transitions_are_allowed() {
        let expected: &[(SlotState, SlotState)] = &[
            (SlotState::Free, SlotState::CpuMut),
            (SlotState::CpuMut, SlotState::DmaArmedTx),
            (SlotState::DmaArmedTx, SlotState::DmaBusyTx),
            (SlotState::DmaBusyTx, SlotState::Free),
            (SlotState::Free, SlotState::DmaArmedRx),
            (SlotState::DmaArmedRx, SlotState::DmaBusyRx),
            (SlotState::DmaBusyRx, SlotState::CpuRef),
            (SlotState::CpuRef, SlotState::Free),
            (SlotState::CpuRef, SlotState::CpuMut),
            (SlotState::CpuMut, SlotState::Free),
            (SlotState::DmaArmedTx, SlotState::CpuMut),
        ];
        assert_eq!(
            expected.len(),
            TRANSITION_COUNT,
            "test fixture must list every edge",
        );
        for (from, to) in expected {
            assert!(
                is_allowed(*from, *to),
                "transition {:?} -> {:?} must be allowed (spec §5.E)",
                from,
                to,
            );
        }
    }

    /// Self-edges are forbidden — no state has a no-op transition
    /// to itself in the spec.
    #[test]
    fn self_edges_are_forbidden() {
        for s in STATES.iter() {
            assert!(
                !is_allowed(*s, *s),
                "self-edge {:?} -> {:?} must not be a declared transition",
                s,
                s,
            );
        }
    }

    /// Representative invalid edges that real code might attempt.
    /// Pinning these prevents accidental table edits from quietly
    /// admitting them.
    #[test]
    fn representative_forbidden_edges_are_rejected() {
        // Direct CPU read of a free slot bypassing acquire — would
        // mean handing out a Slot<CpuRef> from acquire(), which
        // breaks the "free → cpu-mut only" rule.
        assert!(!is_allowed(SlotState::Free, SlotState::CpuRef));
        // Skipping the IRQ-driven Rx pipeline.
        assert!(!is_allowed(SlotState::Free, SlotState::CpuRef));
        assert!(!is_allowed(SlotState::DmaArmedRx, SlotState::CpuRef));
        assert!(!is_allowed(SlotState::DmaBusyRx, SlotState::Free));
        // TX un-arm after the DMA controller has already started —
        // spec only permits un-arm from `dma-armed-tx`, not
        // `dma-busy-tx`.
        assert!(!is_allowed(SlotState::DmaBusyTx, SlotState::CpuMut));
        // Direct cpu-mut → cpu-ref or cpu-mut → dma-armed-rx are
        // not legal hand-offs — must go through `free` first.
        assert!(!is_allowed(SlotState::CpuMut, SlotState::CpuRef));
        assert!(!is_allowed(SlotState::CpuMut, SlotState::DmaArmedRx));
        // Direct dma-armed-rx → cpu-ref bypasses the IRQ pipeline.
        assert!(!is_allowed(SlotState::DmaArmedRx, SlotState::CpuRef));
    }

    #[test]
    fn transitions_from_free_yields_two_edges() {
        let edges: Vec<_> = transitions_from(SlotState::Free).collect();
        assert_eq!(
            edges.len(),
            2,
            "free has two outgoing edges (cpu-mut, dma-armed-rx)"
        );
        let targets: Vec<_> = edges.iter().map(|t| t.to).collect();
        assert!(targets.contains(&SlotState::CpuMut));
        assert!(targets.contains(&SlotState::DmaArmedRx));
    }

    #[test]
    fn transitions_from_cpu_mut_yields_two_edges() {
        let edges: Vec<_> = transitions_from(SlotState::CpuMut).collect();
        assert_eq!(
            edges.len(),
            2,
            "cpu-mut has two outgoing edges (dma-armed-tx, free)"
        );
        let targets: Vec<_> = edges.iter().map(|t| t.to).collect();
        assert!(targets.contains(&SlotState::DmaArmedTx));
        assert!(targets.contains(&SlotState::Free));
    }

    #[test]
    fn transitions_from_cpu_ref_yields_two_edges() {
        let edges: Vec<_> = transitions_from(SlotState::CpuRef).collect();
        assert_eq!(
            edges.len(),
            2,
            "cpu-ref has two outgoing edges (free, cpu-mut)"
        );
    }

    #[test]
    fn cache_annotations_match_the_spec() {
        // cpu-mut → dma-armed-tx: clean if maintain (§synth-5-E)
        let tx_arm = TRANSITIONS
            .iter()
            .find(|t| t.from == SlotState::CpuMut && t.to == SlotState::DmaArmedTx)
            .expect("tx-arm edge present");
        assert!(matches!(tx_arm.cache_op, CacheOp::CleanIfMaintain));

        // free → dma-armed-rx: invalidate if maintain && speculative (§synth-5-E)
        let rx_arm = TRANSITIONS
            .iter()
            .find(|t| t.from == SlotState::Free && t.to == SlotState::DmaArmedRx)
            .expect("rx-arm edge present");
        assert!(matches!(
            rx_arm.cache_op,
            CacheOp::InvalidateIfMaintain {
                gated_speculative: true
            }
        ));

        // dma-busy-rx → cpu-ref: invalidate if maintain (§synth-5-E, unconditional)
        let rx_complete = TRANSITIONS
            .iter()
            .find(|t| t.from == SlotState::DmaBusyRx && t.to == SlotState::CpuRef)
            .expect("rx-complete edge present");
        assert!(matches!(
            rx_complete.cache_op,
            CacheOp::InvalidateIfMaintain {
                gated_speculative: false
            }
        ));

        // cpu-ref → cpu-mut: clean on next hand-off (§synth-5-E)
        let in_place = TRANSITIONS
            .iter()
            .find(|t| t.from == SlotState::CpuRef && t.to == SlotState::CpuMut)
            .expect("in-place mutate edge present");
        assert!(matches!(in_place.cache_op, CacheOp::CleanOnNextHandOff));
    }

    #[test]
    fn author_callable_transitions_match_the_spec() {
        // §synth-5-E lists four author-visible operations:
        //   pool_acquire_for_encode  (free → cpu-mut)
        //   pool_return              (cpu-mut|cpu-ref → free) — two edges
        //   link_arm_tx              (cpu-mut → dma-armed-tx)
        //   link_arm_rx              (free → dma-armed-rx)
        // → five author-callable edges total.
        let count = author_callable_transitions().count();
        assert_eq!(count, 5, "five author-visible edges per §synth-5-E");

        let pairs: Vec<(SlotState, SlotState)> = author_callable_transitions()
            .map(|t| (t.from, t.to))
            .collect();
        assert!(pairs.contains(&(SlotState::Free, SlotState::CpuMut)));
        assert!(pairs.contains(&(SlotState::CpuMut, SlotState::DmaArmedTx)));
        assert!(pairs.contains(&(SlotState::Free, SlotState::DmaArmedRx)));
        assert!(pairs.contains(&(SlotState::CpuMut, SlotState::Free)));
        assert!(pairs.contains(&(SlotState::CpuRef, SlotState::Free)));
    }

    /// A deferred cache-clean has to be discharged by whatever edge
    /// comes due, and this is what checks that something does.
    ///
    /// §synth-5-E attaches no call to `cpu-ref → cpu-mut` itself:
    /// the in-place mutate leaves dirty CPU lines and the obligation
    /// falls on the *next* hand-off to a bus master. Today that is
    /// `link_arm_tx`, which cleans on every hand-off under `maintain`
    /// whether or not the slot arrived through an in-place mutate — so
    /// the obligation is discharged by construction, and nothing says
    /// so or would notice if it stopped being true.
    ///
    /// Making `link_arm_tx`'s clean conditional — on a dirty flag, on
    /// whether the slot was written since acquire — would silently
    /// strip the clean from exactly the path that needs it most,
    /// because that path is the one where the CPU wrote *after* the
    /// slot was last cleaned. Stated as a property over the table so
    /// the check survives an edge set that grows.
    #[test]
    fn a_deferred_cache_clean_is_discharged_by_every_hand_off_out_of_its_target() {
        let deferred: Vec<&Transition> = TRANSITIONS
            .iter()
            .filter(|t| matches!(t.cache_op, CacheOp::CleanOnNextHandOff))
            .collect();
        assert!(
            !deferred.is_empty(),
            "no edge defers a cache-clean; this check has lost its subject",
        );

        let mut hand_offs = 0usize;
        for d in deferred {
            // Every edge leaving the state the deferral lands in and
            // reaching a bus master is a hand-off, and each one must
            // carry the clean the deferral is owed.
            let outgoing: Vec<&Transition> = transitions_from(d.to)
                .filter(|t| t.to.is_dma_owned())
                .collect();
            assert!(
                !outgoing.is_empty(),
                "{} → {} defers a cache-clean to the next hand-off, but no edge \
                 leaves {} for a bus master — the obligation can never come due",
                d.from.spec_name(),
                d.to.spec_name(),
                d.to.spec_name(),
            );
            for h in outgoing {
                hand_offs += 1;
                assert!(
                    matches!(h.cache_op, CacheOp::CleanIfMaintain),
                    "{} → {} defers a cache-clean, but the hand-off {} → {} that \
                     comes due carries {:?} instead of CleanIfMaintain — a slot \
                     mutated in place would reach the bus master with dirty CPU \
                     lines (spec §synth-5-E)",
                    d.from.spec_name(),
                    d.to.spec_name(),
                    h.from.spec_name(),
                    h.to.spec_name(),
                    h.cache_op,
                );
            }
        }
        assert!(
            hand_offs >= 1,
            "no hand-off edge was examined; the filter stopped selecting",
        );
    }

    /// The two ownership predicates answer different questions, and a
    /// state can be both. Pin the overlap so a future edit cannot
    /// quietly collapse one into the other.
    #[test]
    fn dma_ownership_and_holdability_are_independent_axes() {
        // Owned by a bus master, and the author still holds the handle
        // it needs to write the peripheral's descriptor.
        assert!(SlotState::DmaArmedRx.is_dma_owned());
        assert!(SlotState::DmaArmedRx.is_holdable());
        // CPU-owned and holdable.
        assert!(!SlotState::CpuMut.is_dma_owned());
        assert!(SlotState::CpuMut.is_holdable());
        // Bus-master owned with no handle in author hands.
        assert!(SlotState::DmaBusyRx.is_dma_owned());
        assert!(!SlotState::DmaBusyRx.is_holdable());
        // Neither: the pool holds it.
        assert!(!SlotState::Free.is_dma_owned());
        assert!(!SlotState::Free.is_holdable());
        assert_eq!(STATES.iter().filter(|s| s.is_dma_owned()).count(), 4);
    }

    /// `is_holdable` decides whether an edge leaving a state consumes
    /// a handle or takes a slot index, so both backends branch on it.
    /// Pin the partition and the reason for each side.
    #[test]
    fn holdable_states_are_the_cpu_owned_ones_plus_the_armed_rx_handle() {
        // The pool owns a free slot; handing out a handle to one is
        // the aliasing the freelist prevents.
        assert!(!SlotState::Free.is_holdable());
        // Hardware owns these — a completion IRQ arrives with an
        // index, never with a handle the author could have kept.
        assert!(!SlotState::DmaArmedTx.is_holdable());
        assert!(!SlotState::DmaBusyTx.is_holdable());
        assert!(!SlotState::DmaBusyRx.is_holdable());
        // CPU-owned, plus the armed-RX handle `link_arm_rx` returns so
        // the author can write the peripheral's descriptor.
        assert!(SlotState::CpuMut.is_holdable());
        assert!(SlotState::CpuRef.is_holdable());
        assert!(SlotState::DmaArmedRx.is_holdable());
        assert_eq!(STATES.iter().filter(|s| s.is_holdable()).count(), 3);
    }

    /// The states that must publish an address are the hand-off
    /// targets — where a slot passes from CPU or pool custody into a
    /// bus master's — and nothing else.
    ///
    /// Pinned against a hand-listed set because the derivation is the
    /// load-bearing part: `is_dma_owned` alone would also select the
    /// two `dma-busy-*` states, and emitting an accessor for those
    /// would offer a driver the address of a buffer the peripheral is
    /// mid-transfer on, which is the aliasing the DMA states exist to
    /// forbid.
    #[test]
    fn address_publication_states_are_exactly_the_bus_hand_off_targets() {
        let publish: Vec<SlotState> = STATES
            .iter()
            .copied()
            .filter(|s| s.publishes_bus_address())
            .collect();
        assert_eq!(
            publish,
            vec![SlotState::DmaArmedTx, SlotState::DmaArmedRx],
            "the arm states are where a slot's address is owed to a bus master",
        );
        // The busy states are DMA-owned but are entered from their own
        // armed state, so the address was already published.
        for busy in [SlotState::DmaBusyTx, SlotState::DmaBusyRx] {
            assert!(busy.is_dma_owned(), "{busy:?} is bus-master owned");
            assert!(
                !busy.publishes_bus_address(),
                "{busy:?} re-publishes an address the peripheral is already using",
            );
        }
        // And nothing CPU- or pool-owned publishes one: those states
        // hand out `read` / `write` views instead.
        for cpu in [SlotState::Free, SlotState::CpuMut, SlotState::CpuRef] {
            assert!(
                !cpu.publishes_bus_address(),
                "{cpu:?} is not a bus hand-off target",
            );
        }
    }

    /// Every state a bus master owns has a direction, and it agrees
    /// with the cache-maintenance annotation on the edge that hands
    /// the slot over.
    ///
    /// The two facts are derived from the same physical property by
    /// different routes — a device that reads needs the CPU's dirty
    /// lines cleaned out first, a device that writes needs the CPU's
    /// stale lines invalidated — so checking them against each other
    /// catches an edit to either one alone. Getting this wrong is what
    /// hands a TX path a writable pointer, or an RX path a `const` one
    /// the driver then casts away.
    #[test]
    fn dma_direction_agrees_with_the_cache_annotation() {
        let mut checked = 0usize;
        for s in STATES.iter() {
            let Some(dir) = s.bus_direction() else {
                assert!(
                    !s.is_dma_owned(),
                    "{s:?} is bus-master owned but declares no direction",
                );
                continue;
            };
            assert!(
                s.is_dma_owned(),
                "{s:?} declares a bus direction but no bus master owns it",
            );
            // Only the hand-off edges carry a maintenance annotation;
            // an armed → busy edge is a signal, not a transfer of
            // custody, so it has none to compare against.
            for t in TRANSITIONS
                .iter()
                .filter(|t| t.to == *s && !t.from.is_dma_owned())
            {
                let expected_by_cache = match t.cache_op {
                    CacheOp::CleanIfMaintain => BusDirection::DeviceReads,
                    CacheOp::InvalidateIfMaintain { .. } => BusDirection::DeviceWrites,
                    other => panic!(
                        "hand-off {} → {} carries {other:?}: a slot crossing into \
                         bus-master ownership needs its cache state settled one way \
                         or the other (spec §synth-5-E)",
                        t.from.spec_name(),
                        t.to.spec_name(),
                    ),
                };
                assert_eq!(
                    dir,
                    expected_by_cache,
                    "{} declares {dir:?} but the hand-off {} → {} carries {:?}, \
                     which describes the opposite direction",
                    s.spec_name(),
                    t.from.spec_name(),
                    t.to.spec_name(),
                    t.cache_op,
                );
                checked += 1;
            }
        }
        assert_eq!(
            checked, 2,
            "both hand-off edges must have been cross-checked",
        );
    }

    /// The accessor names must be usable as identifiers on both
    /// backends and must not collide with an edge's name, which would
    /// put two different functions on one symbol.
    #[test]
    fn address_op_names_are_unique_identifiers_distinct_from_edge_names() {
        let edge_names: std::collections::HashSet<&str> =
            TRANSITIONS.iter().map(|t| t.op_name).collect();
        let mut seen = std::collections::HashSet::new();
        let mut count = 0usize;
        for s in STATES.iter() {
            let Some(name) = s.address_op_name() else {
                continue;
            };
            assert!(
                seen.insert(name.clone()),
                "duplicate address_op_name {name}"
            );
            assert!(
                !edge_names.contains(name.as_str()),
                "{name} collides with a transition's emitted name",
            );
            assert!(
                name.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
                "address_op_name {name} must be lower_snake_case",
            );
            count += 1;
        }
        assert_eq!(
            count,
            STATES.iter().filter(|s| s.publishes_bus_address()).count(),
            "every publishing state must name its accessor",
        );
        assert!(
            count >= 2,
            "only {count} accessors named; the filter narrowed"
        );
    }

    /// Nothing may be declared holdable that no transition produces —
    /// that would emit a `Slot<S>` type with no way to obtain one,
    /// which is the dead-code shape the seam exists to remove.
    #[test]
    fn every_holdable_state_has_a_producer() {
        for s in STATES.iter().filter(|s| s.is_holdable()) {
            assert!(
                TRANSITIONS.iter().any(|t| t.to == *s),
                "{s:?} is holdable but no transition produces it",
            );
        }
    }

    /// The runtime seam is exactly the complement of the author API,
    /// and it is not empty. Six edges: the two DMA starts, the two
    /// completions, the un-arm error path, and the in-place mutate.
    #[test]
    fn runtime_seam_is_the_complement_of_the_author_api() {
        let seam: Vec<(SlotState, SlotState)> =
            runtime_seam_transitions().map(|t| (t.from, t.to)).collect();
        assert_eq!(
            seam.len(),
            TRANSITION_COUNT - author_callable_transitions().count(),
            "seam and author API must partition the edge set",
        );
        assert_eq!(seam.len(), 6, "six runtime-owned edges (spec §5.E)");
        for pair in [
            (SlotState::DmaArmedTx, SlotState::DmaBusyTx),
            (SlotState::DmaBusyTx, SlotState::Free),
            (SlotState::DmaArmedRx, SlotState::DmaBusyRx),
            (SlotState::DmaBusyRx, SlotState::CpuRef),
            (SlotState::CpuRef, SlotState::CpuMut),
            (SlotState::DmaArmedTx, SlotState::CpuMut),
        ] {
            assert!(seam.contains(&pair), "{pair:?} must be a seam edge");
        }
    }

    /// Every state must be reachable from `free` and must have a way
    /// out. This is the property the pre-seam emit violated: three
    /// states had no producer and the two DMA-busy states had no
    /// consumer, so arming a slot removed it from the pool forever.
    ///
    /// Stated over `TRANSITIONS` rather than over a hand-listed set,
    /// so a state added under the §synth-5-E FSM extension policy
    /// inherits the requirement instead of slipping
    /// in unreachable.
    #[test]
    fn every_state_is_reachable_from_free_and_has_a_way_out() {
        let mut reached = std::collections::HashSet::from([SlotState::Free]);
        // Eleven edges: |STATES| passes is a generous fixpoint bound.
        for _ in 0..STATE_COUNT {
            for t in TRANSITIONS.iter() {
                if reached.contains(&t.from) {
                    reached.insert(t.to);
                }
            }
        }
        for s in STATES.iter() {
            assert!(
                reached.contains(s),
                "{s:?} is not reachable from free — no emitted operation can \
                 ever put a slot into it",
            );
            assert!(
                TRANSITIONS.iter().any(|t| t.from == *s),
                "{s:?} has no outgoing edge — a slot entering it is stranded",
            );
        }
    }

    /// A slot must be able to get back to `free` from every state,
    /// not merely leave it. Without this, "has a way out" is
    /// satisfied by a cycle that never returns the slot to the pool.
    #[test]
    fn every_state_can_return_to_free() {
        // Backward fixpoint: states from which `free` is reachable.
        let mut returns = std::collections::HashSet::from([SlotState::Free]);
        for _ in 0..STATE_COUNT {
            for t in TRANSITIONS.iter() {
                if returns.contains(&t.to) {
                    returns.insert(t.from);
                }
            }
        }
        for s in STATES.iter() {
            assert!(
                returns.contains(s),
                "{s:?} cannot reach free — a slot arriving there leaks",
            );
        }
    }

    /// Two edges leaving the same state must not share an emitted
    /// name: on Rust they would collide in one `impl Slot<From>`
    /// block, on C11 in one function name. Edges leaving *different*
    /// states may share one (`pool_return` covers `cpu-mut → free`
    /// and `cpu-ref → free` per §synth-5-E).
    #[test]
    fn op_names_are_unique_per_source_state() {
        for s in STATES.iter() {
            let mut seen = std::collections::HashSet::new();
            for t in transitions_from(*s) {
                assert!(
                    seen.insert(t.op_name),
                    "{:?} has two edges emitting `{}`",
                    s,
                    t.op_name,
                );
            }
        }
    }

    /// Emitted names must be usable as identifiers in both backends.
    #[test]
    fn op_names_are_lower_snake_identifiers() {
        for t in TRANSITIONS.iter() {
            assert!(!t.op_name.is_empty(), "{:?} has an empty op_name", t.from);
            assert!(
                t.op_name
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
                "op_name {:?} must be lower_snake_case",
                t.op_name,
            );
            let first = t.op_name.chars().next().expect("non-empty");
            assert!(
                first.is_ascii_lowercase(),
                "op_name {:?} must start with a letter",
                t.op_name,
            );
        }
    }

    /// The spec's table of transitions (§synth-5-E), read from the spec
    /// itself: the rows of the fenced block after the line that opens
    /// it, each `<from> → <to> : <trigger>`, a continuation line (a
    /// cache annotation) belonging to the row above it. Found by its
    /// content, so an edit anywhere else in the spec does not move it.
    fn spec_transition_rows() -> Vec<(String, String, String)> {
        const OPENS: &str = "Transitions (allowed; everything else is a violation):";
        let spec = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../docs/spec/synth/rfc-sce-protocol-synthesis.md");
        let body = std::fs::read_to_string(&spec)
            .unwrap_or_else(|e| panic!("spec must be readable at {}: {e}", spec.display()));
        let mut lines = body.lines().skip_while(|line| line.trim() != OPENS);
        assert!(
            lines.next().is_some(),
            "the spec has no line {OPENS:?} opening its table of transitions"
        );
        let mut lines = lines.skip_while(|line| line.trim().is_empty());
        assert_eq!(
            lines.next().map(str::trim),
            Some("```"),
            "the table of transitions is a fenced block"
        );
        lines
            .take_while(|line| line.trim() != "```")
            .filter_map(|line| {
                let (edge, trigger) = line.split_once(" : ")?;
                let (from, to) = edge.split_once('→')?;
                Some((
                    from.trim().to_string(),
                    to.trim().to_string(),
                    trigger.trim().to_string(),
                ))
            })
            .collect()
    }

    /// Every edge of [`TRANSITIONS`] is a row of the spec's table of
    /// transitions, its trigger as the row states it, and every row is an
    /// edge: the table here and the spec's are one set. The spec is read
    /// rather than a copy of it, and each edge is found by what it says,
    /// so the check holds wherever the table stands in the spec.
    #[test]
    fn every_edge_is_a_row_of_the_specs_table_and_every_row_an_edge() {
        let rows = spec_transition_rows();
        let edges: Vec<(String, String, String)> = TRANSITIONS
            .iter()
            .map(|t| {
                (
                    t.from.spec_name().to_string(),
                    t.to.spec_name().to_string(),
                    t.trigger.to_string(),
                )
            })
            .collect();
        for edge in &edges {
            assert!(
                rows.contains(edge),
                "the spec's table of transitions has no row {} → {} : {}; its rows: {rows:#?}",
                edge.0,
                edge.1,
                edge.2,
            );
        }
        for row in &rows {
            assert!(
                edges.contains(row),
                "the spec's row {} → {} : {} is no edge of TRANSITIONS",
                row.0,
                row.1,
                row.2,
            );
        }
        assert_eq!(
            rows.len(),
            TRANSITION_COUNT,
            "the spec's table has one row per edge"
        );
    }

    /// IRQ-driven and peripheral-driven edges must NOT be marked
    /// author-callable — exposing them would let authors call into
    /// `pool_complete_dma_tx()` etc. directly, breaking the
    /// IRQ-handler-as-sole-source contract.
    #[test]
    fn irq_driven_edges_are_not_author_callable() {
        for t in TRANSITIONS.iter() {
            if t.from == SlotState::DmaArmedTx && t.to == SlotState::DmaBusyTx
                || t.from == SlotState::DmaBusyTx && t.to == SlotState::Free
                || t.from == SlotState::DmaArmedRx && t.to == SlotState::DmaBusyRx
                || t.from == SlotState::DmaBusyRx && t.to == SlotState::CpuRef
            {
                assert!(
                    !t.author_callable,
                    "edge {:?} -> {:?} is IRQ/peripheral-driven and must not be author-callable",
                    t.from, t.to,
                );
            }
        }
    }
}
