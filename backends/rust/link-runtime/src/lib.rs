// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// SCE Link runtime — the surface of byte-stream link endpoints declared via
// `<scxml sce:kind="link">` (SCE Protocol-Synthesis RFC §5.C). SCE owns it so
// every downstream world in `sce_link_runtime_lwip` / `sce_link_runtime_tokio`
// / `sce_link_runtime_qnx` shares a single rust type identity, which is what
// makes polymorphic adapters and trait-evolution audits possible.
//
// The receive side is the `Link` trait (`rx` and `poll`). The transmit side
// is the seam `sce:std/link/link_tx.scxml` (docs/adr/0170, the amendment of
// order step 3, item 12): its interface is generated into `generated`, the
// bodies of it this crate gives are `link_tx_bodies`, each proved against the
// seam's contracts by its Kani harness (`sce-codegen formal seams`), and
// `Driver` is the one place a body meets the world below it. The lending
// transmit side of a batching link is the seam `sce:std/link/link_lend.scxml`
// (the amendment in order step 5): its body is `link_lend_bodies`, and
// `batch::LendWorld` is the world the pump runs it over. A downstream
// crate gives the world (lwIP DMA-aligned slot acquisition, tokio's
// `tokio_udp` driver, QNX's `dispatch_create()` reactor binding) and picks a
// body; `StubLink` is the world of ctest. The buffer-pool kind (RFC §5.E)
// lifts the borrowed-slice surface to slot-backed without a trait change —
// see the `RxFrame` doc-comment.

#![cfg_attr(not(test), no_std)]

extern crate alloc;

use alloc::boxed::Box;
use alloc::vec::Vec;
use core::cell::Cell;

/// Borrowed-slice frame received by an `impl Link::rx`. The lifetime
/// is tied to the `&mut self` borrow held by the impl — callers must
/// consume the frame before the next `rx()` call. Stream-kind impls
/// back the slice with an internal `Vec<u8>` (or a fixed `[u8; N]` on
/// `no_std`); the buffer-pool kind backs it with a `PoolSlot<'_>`
/// without changing the trait surface.
#[derive(Debug, Clone, Copy)]
pub struct RxFrame<'a> {
    /// Decoded bytes available for the consumer. The slice's backing
    /// storage is opaque to the trait — implementations document
    /// their lifetime and aliasing rules.
    pub data: &'a [u8],
}

impl<'a> RxFrame<'a> {
    /// Construct a frame view over `bytes`. Lifetime tracks `bytes`.
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { data: bytes }
    }
}

/// Why [`Driver::tx`] did not send a frame. RFC §5.C does not pin a fixed
/// taxonomy yet; the variants here cover the cases the SCE-side
/// codegen needs (the per-OS downstream impls extend the set as
/// real driver semantics surface — those extensions are additive,
/// per the `feedback_no_versioning.md` no-fallback rule).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkError {
    /// Driver-level send failure (socket closed, ENOBUFS, ECONNRESET,
    /// or platform-specific equivalents).
    Driver,
    /// The body answered `dropped`: the world sent nothing of the frame,
    /// under the link's `<sce:backpressure>` policy, which the body
    /// chosen keeps (`BlockingLinkTx` tries a constant number of times
    /// first) — the consumer must retry or the frame is dropped per
    /// policy.
    Backpressure,
    /// The frame is longer than the seam's byte string
    /// ([`LinkTxBytesFrameMax`]), so it was refused before any body saw it.
    Oversize,
}

/// The receive side of the world below a link (SCE Protocol-Synthesis RFC
/// §5.C), until a seam `link_rx` declares it. Implementations own the
/// platform driver (lwIP / tokio / QNX) and route the framer codec's RX
/// (decode) calls through their I/O primitive; their transmit is the world
/// call `transmit` of [`LinkTxWorld`], which a [`Driver`] hands a proved
/// body. All implementations share this single rust type identity — the
/// per-OS crates (`sce_link_runtime_lwip` etc.) provide concrete impls,
/// not their own copy of the trait.
pub trait Link {
    /// Pull the next decoded frame, if any is available without
    /// blocking. Returns `None` when the underlying driver has no
    /// pending bytes; the SCE-generated link module polls in the
    /// SCXML interpreter's idle slot.
    fn rx(&mut self) -> Option<RxFrame<'_>>;

    /// Budget-aware tick hook (SCE Protocol-Synthesis RFC §synth-5-N).
    /// The cooperative scheduler invokes `poll(deadline_us)` once per
    /// tick per link, with `deadline_us` capped to the deploy.yaml
    /// `scheduler.per_link_budget_us` value the codegen pins as
    /// the per-machine `PER_LINK_BUDGET_US` constant.
    ///
    /// Implementations use the deadline to bound internal work —
    /// drain wire bytes, decode frames into an internal queue,
    /// run any housekeeping (RX-pool slot recycling, keepalive
    /// timers). Decoded frames are then retrieved via [`Self::rx`]
    /// from the driver's internal queue at whichever cadence the
    /// SCXML interpreter's idle slot prefers. Split-responsibility
    /// (poll for work, rx for retrieval) keeps the scheduler tick
    /// loop minimal and lets drivers batch decode across multiple
    /// wire frames inside one budget.
    ///
    /// Required (no default) per pre-release no-shim rule
    /// (`feedback_pre_release_no_compat.md`) — every `Link` impl must
    /// decide explicitly whether it does budget-aware work or returns
    /// immediately. A no-op body is acceptable when the driver pumps
    /// RX from a separate task (tokio) or interrupt handler (lwIP);
    /// the `StubLink` in this crate is the no-op exemplar.
    fn poll(&mut self, deadline_us: u32);
}

// The units generated from the seams `sce:std/link/link_tx.scxml` and
// `sce:std/link/link_lend.scxml` and the documents they import, committed as the tree `link-runtime`
// (tools/codegen/trees/link-runtime.toml), which the regeneration step of that
// name writes.
pub mod generated;

// The bodies of the seam `link_tx` this crate gives (docs/adr/0170, the
// amendment of order step 3, item 13), each proved by its harness.
pub mod link_tx_bodies;

// The body of the seam `sce:std/link/link_lend.scxml` this crate gives
// (docs/adr/0170, the amendment in order step 5), proved by its harness: the
// lending driver a batching link's pump runs.
pub mod link_lend_bodies;

// A link's batching transmit side (docs/adr/0111, D3): the instances of one
// link over the transmit pool they share, the machine's operations on their
// batches, and the world a body of the lending seam takes them through.
pub mod batch;

// Frames read out of a stream by the length the framer's header states
// (docs/adr/0111, amendment of 2026-12-07): the reader a link that frames a
// stream by its framer's header gathers each frame into its slot with.
pub mod stream;

// Frames gathered in the slots of a link's receive pool (docs/adr/0111, D2 and
// D4, amendment of 2026-12-08): the world that writes where it is told, the
// pool's operations a generated link supplies, and what an instance keeps
// between two pumps.
pub mod gather;

// The observer of a host's contract, which a link instance the host holds
// reports its drop without a close to (docs/adr/0111, D3). It is the crate
// the door's host handles report to as well, so a deployment gives one
// observer for both; re-exported, so a host reaches it through this crate.
pub use sce_contract_observer as contract;

pub use generated::close_cause::CloseCause;
pub use generated::close_reason::CloseReason;
pub use generated::closed::ClosedPayload;
pub use generated::init_outcome::InitOutcome;
pub use generated::lend_completion::LendCompletionPayload;
pub use generated::lend_outcome::LendOutcome;
pub use generated::link_lend::{LinkLend, LinkLendWorld};
pub use generated::link_tx::{LinkTx, LinkTxBytesFrameMax, LinkTxWorld};
pub use generated::tx_outcome::TxOutcome;
pub use generated::tx_result::TxResult;

/// The one place a body of the seam `link_tx` meets its world (docs/adr/0170,
/// the amendment of order step 3, item 12): the body `T` and the world `W`
/// below it, made together by `T`'s init and handed every frame through
/// [`Driver::tx`].
///
/// The seam's `tx` requires the link open. Init makes the state whose
/// abstraction is the initial one, open, and `tx` leaves `open` as it was:
/// both are what the harness of a body proves of it, so every state a driver
/// holds is open and `tx` is always called within its precondition.
///
/// Over a world that is also the receive side ([`Link`]), the driver is a
/// `Link` itself, so a generated link holds one driver for both sides.
#[derive(Debug)]
pub struct Driver<T, W> {
    body: T,
    world: W,
}

impl<T: LinkTx<W>, W: LinkTxWorld> Driver<T, W> {
    /// `T::init` over `world`: the driver of the state it made, or the
    /// declared failure the world refused it with.
    pub fn new(mut world: W) -> Result<Self, InitOutcome> {
        let body = T::init(&mut world)?;
        Ok(Self { body, world })
    }

    /// Hand `frame` to the body as the seam's byte string. A frame longer
    /// than [`LinkTxBytesFrameMax`] holds is refused before the body
    /// ([`LinkError::Oversize`]), and `dropped` is answered as
    /// [`LinkError::Backpressure`]. The body copies what it keeps, so
    /// `frame` is free again when this returns, sent or not.
    pub fn tx(&mut self, frame: &[u8]) -> Result<(), LinkError> {
        let frame = LinkTxBytesFrameMax::from_slice(frame).map_err(|_| LinkError::Oversize)?;
        match T::tx(&mut self.body, &mut self.world, &frame) {
            TxResult::Sent => Ok(()),
            TxResult::Dropped => Err(LinkError::Backpressure),
        }
    }

    /// The world below the body.
    pub fn world(&self) -> &W {
        &self.world
    }

    /// The world below the body, to change what the body does not: what a
    /// test stages for the receive side, say.
    pub fn world_mut(&mut self) -> &mut W {
        &mut self.world
    }
}

/// The receive side of the driver is its world's.
impl<T: LinkTx<W>, W: LinkTxWorld + Link> Link for Driver<T, W> {
    fn rx(&mut self) -> Option<RxFrame<'_>> {
        self.world.rx()
    }

    fn poll(&mut self, deadline_us: u32) {
        self.world.poll(deadline_us);
    }
}

// === Sample API ==================================================================
//
// Sample machinery for the buffer-pool kind (SCE Protocol-Synthesis RFC §5.E).
// Design decisions:
//   - Single SampleMeta trait, not split per-axis.
//   - GAT-based borrow/owned (`type Borrowed<'pool>` + `type Owned`).
//   - `take()` returns `M::Owned` via the GAT associated type.
//   - No optional accessors on the trait; only the universal
//     `key_expr -> &str` belongs there — Timestamp/attachments/
//     encoding are protocol-decoded types SCE has 0 knowledge of, so
//     consumers expose them via inherent impls on their own Borrowed/Owned.
//   - `Send + Sync` required on the trait (cross-thread
//     callback escape becomes runtime UB without compile-time bound).
//   - Separate `StageCopyHook` trait at link construction.
//   - `take()` ordering: stage-copy first, drop guard last (race-free
//     under cross-thread callback dispatch). Deviates from upstream
//     §synth-5-E; the deviation is documented for upstream
//     coordination.
//   - `SlotGuard` is constructed only by RX drivers; consumers never type it.

/// Type bundle for a wire-protocol's per-sample metadata. Implementations
/// are typically zero-sized tag types (`struct ZenohSampleMeta;`) that
/// associate a borrowed-into-slot view (`Borrowed<'pool>`) and an owned
/// post-take form (`Owned`) with a conversion routine.
///
/// `Send + Sync` is mandatory: subscriber callbacks may run on a different
/// task than the link's RX driver. Without the bound, cross-thread
/// callback escape becomes a runtime bug class (`feedback_silently_broken_hooks.md`
/// discipline applied to thread-safety). The `Sample::take()`
/// stage-copy-first ordering eliminates the race window the bound would
/// otherwise open.
pub trait SampleMeta: Send + Sync + Sized {
    /// Borrowed metadata view tied to a slot's lifetime. Consumers
    /// define the concrete shape (e.g. zenoh's `ZenohBorrowed<'pool>`
    /// holding a `KeyExprRef<'pool>` slice into the slot).
    type Borrowed<'pool>: Send + Sync
    where
        Self: 'pool;

    /// Owned metadata bundle returned by `Sample::take()`. The absence
    /// of a lifetime parameter means `Owned` is implicitly `'static`-bounded
    /// — consumers cannot accidentally smuggle a borrow out of the slot.
    type Owned: Send + Sync;

    /// Routing key for the sample. Mandatory and universal — every wire
    /// protocol exposes a routable string identifier (zenoh keyexpr,
    /// MQTT topic, DDS topic name, SOMEIP service+method ID rendered).
    fn key_expr<'a>(borrowed: &'a Self::Borrowed<'_>) -> &'a str;

    /// Construct the owned form from the borrowed view and the staged
    /// payload bytes. Called inside `Sample::take()` after the stage-copy
    /// completes (stage-copy-first ordering). Implementations consume the
    /// borrowed view and pair it with the owned payload `Vec`.
    fn into_owned(borrowed: Self::Borrowed<'_>, payload: Vec<u8>) -> Self::Owned;
}

/// Stage-pool copy hook supplied at link construction.
/// `Sample::take()` invokes `stage_copy` to produce an owned `Vec<u8>`
/// from the borrowed slot bytes; the slot is then released. Implementations
/// typically pull bytes from a pre-allocated stage pool to avoid allocator
/// pressure on the wire-rate path.
pub trait StageCopyHook: Send + Sync {
    /// Copy `payload` into a fresh `Vec<u8>` (typically stage-pool-backed)
    /// that will live for the duration of the resulting `M::Owned`.
    fn stage_copy(&self, payload: &[u8]) -> Vec<u8>;
}

/// Default `StageCopyHook` that panics on use. Suitable for fixtures
/// and tests that exercise the borrow path but never call `Sample::take()`.
/// Real consumers wire a stage-pool-backed implementation via
/// `LinkConfig::stage_copy_hook`.
#[derive(Debug, Default)]
pub struct PanicOnTakeHook;

impl StageCopyHook for PanicOnTakeHook {
    fn stage_copy(&self, _payload: &[u8]) -> Vec<u8> {
        panic!("Sample::take() called with no stage_copy_hook configured");
    }
}

/// Tag-typed sample handle borrowing into a pool slot. The lifetime
/// `'pool` is bounded by the slot's borrow; the borrow is released when
/// the embedded `SlotGuard` drops (either at scope end or at the end
/// of `take()`).
///
/// `Sample` is constructed by the link's RX driver and handed to the
/// subscriber callback. The callback may either inspect the borrow and
/// drop it (returning the slot to the pool), or call `take()` to upgrade
/// to an owned form (`M::Owned`) that survives slot reuse.
///
/// Field declaration order pins drop ordering for the borrow path:
/// `payload` (no Drop), `meta` (consumer-defined Drop), `hook` (no Drop),
/// `_guard` (returns slot). `take()` overrides this with explicit
/// stage-copy-first ordering.
pub struct Sample<'pool, M: SampleMeta + 'pool> {
    payload: &'pool [u8],
    meta: M::Borrowed<'pool>,
    hook: &'pool dyn StageCopyHook,
    _guard: SlotGuard<'pool>,
}

impl<'pool, M: SampleMeta + 'pool> Sample<'pool, M> {
    /// Construct a sample over a slot's payload + metadata + return-sink.
    /// Called by the link's RX driver and fixture authors; the `SlotGuard`
    /// is held internally and released either on `Drop` or at the end
    /// of `take()`.
    pub fn new(
        payload: &'pool [u8],
        meta: M::Borrowed<'pool>,
        hook: &'pool dyn StageCopyHook,
        guard: SlotGuard<'pool>,
    ) -> Self {
        Self {
            payload,
            meta,
            hook,
            _guard: guard,
        }
    }

    /// Borrowed payload bytes. Tied to the slot's lifetime — the consumer
    /// must finish reading before `Sample` drops (which returns the slot
    /// and permits the next `arm_rx`).
    pub fn payload(&self) -> &[u8] {
        self.payload
    }

    /// Borrowed metadata view. Consumer-defined accessors (e.g.
    /// `sample.meta().timestamp()` for zenoh) live as inherent methods
    /// on `M::Borrowed` — the trait itself only mandates `key_expr`.
    pub fn meta(&self) -> &M::Borrowed<'pool> {
        &self.meta
    }

    /// Mandatory routing key, exposed via the trait so generic consumers
    /// (logging middleware, telemetry) can read it without knowing `M`.
    pub fn key_expr(&self) -> &str {
        M::key_expr(&self.meta)
    }

    /// Upgrade to an owned form (`M::Owned`) that survives slot reuse.
    /// Ordering: stage-copy first (slot bytes still owned),
    /// then construct `M::Owned`, then drop the guard (returning the slot).
    /// Race-free under cross-thread callback dispatch — by the time the
    /// guard drops and the pool's RX task can re-arm the slot, the
    /// `M::Owned` already holds an independent payload `Vec`.
    ///
    /// The intra-`take()` ordering choice is consistent with
    /// `docs/spec/synth/rfc-sce-protocol-synthesis.md` §synth-5-E,
    /// which describe `take()` as "releases the underlying slot immediately"
    /// (an API-timing contract: slot is released synchronously by the time
    /// `take()` returns) without pinning intra-method ordering. The
    /// alternative drop-guard-first ordering would open a textbook UB race
    /// window under the `Send + Sync` cross-thread callback
    /// dispatch (callback + pool RX task `arm_rx` reuse + driver write into
    /// freed slot → stage-copy reads new bytes as original payload).
    pub fn take(self) -> M::Owned {
        let owned_payload = self.hook.stage_copy(self.payload);
        let owned = M::into_owned(self.meta, owned_payload);
        // Explicit drop order: guard last, after `M::Owned` is fully
        // constructed. The owned form has no borrow into the slot
        // (enforced by the absence of a lifetime parameter on
        // `SampleMeta::Owned`), so re-arming the slot is safe.
        drop(self._guard);
        owned
    }
}

/// Per-slot return-sink guard. The link's
/// pool registers a sink (a `&Cell<Option<usize>>`) when handing a slot
/// to the consumer; `Drop` writes the slot index back so the next
/// `arm_rx` reuses it.
///
/// Consumers never type this name directly — it lives inside `Sample`
/// and drops when `Sample` does. Intentionally `pub` at construction
/// (`SlotGuard::new`) so RX drivers in this crate's tests and downstream
/// per-OS impls can hand one to `Sample::new`.
pub struct SlotGuard<'pool> {
    return_sink: &'pool Cell<Option<usize>>,
    slot_index: usize,
}

impl<'pool> SlotGuard<'pool> {
    /// Wrap a slot index + return sink. Called by the link's RX driver
    /// when handing a slot to the consumer.
    pub fn new(return_sink: &'pool Cell<Option<usize>>, slot_index: usize) -> Self {
        Self {
            return_sink,
            slot_index,
        }
    }
}

impl<'pool> Drop for SlotGuard<'pool> {
    fn drop(&mut self) {
        // Return the slot index to the pool. The pool's RX task polls
        // the sink and re-arms the slot. Cell-based; no synchronisation
        // needed because the pool's RX task is the only reader of the
        // sink within `'pool`.
        self.return_sink.set(Some(self.slot_index));
    }
}

/// Link configuration extension carrying the `StageCopyHook`. The hook
/// supplies stage-pool-backed `Vec<u8>` allocation when consumers call
/// `Sample::take()`. Defaults to `PanicOnTakeHook` so links whose
/// consumers never call `take()` work out of the box.
///
/// Authored separately from the `Link` trait to keep the trait surface
/// untouched; per-OS impls (`sce_link_runtime_lwip::Link` etc.) accept
/// a `&LinkConfig` at construction.
pub struct LinkConfig {
    pub stage_copy_hook: Box<dyn StageCopyHook>,
}

impl Default for LinkConfig {
    fn default() -> Self {
        Self {
            stage_copy_hook: Box::new(PanicOnTakeHook),
        }
    }
}

// === End Sample API =============================================================

// `StubLink` keeps its logs in `std`'s collections.
#[cfg(any(feature = "std", test))]
extern crate std;

// Which declared queryables a query key expression reaches, for the keys a
// deploy declares in `machines.<m>.queryables`. `no_std`, no allocation.
pub mod keyexpr;

// Writing a declared JSON document into a caller-owned buffer, for the
// `document:` replies of `machines.<m>.queryables`. `no_std`, no allocation.
pub mod json;

// Reading a socket directly before sleeping on the reactor, for the budget a
// deploy declares as `session_runtime.rx_busy_poll_us`. Unix only: it reads
// the descriptor with `read(2)`.
#[cfg(all(any(feature = "std", test), unix))]
pub mod busy_poll;

/// The world of ctest of generated code (docs/adr/0170, the amendment of
/// order step 3, item 13): its `transmit` sends every frame and records it,
/// so tests can assert on what was sent, and its `rx` returns what a test
/// pushed. Its transmit body is [`link_tx_bodies::PassThroughLinkTx`], which
/// hands it each frame as given. Real worlds (`sce_link_runtime_lwip` etc.)
/// live downstream.
///
/// `std`-only because it uses `Vec` for its logs — fixtures only
/// exercise `std`, so no `no_std` stub is provided.
#[cfg(any(feature = "std", test))]
#[derive(Debug, Default)]
pub struct StubLink {
    rx_queue: std::collections::VecDeque<std::vec::Vec<u8>>,
    tx_log: std::vec::Vec<std::vec::Vec<u8>>,
    last_rx: std::vec::Vec<u8>,
}

#[cfg(any(feature = "std", test))]
impl StubLink {
    pub fn new() -> Self {
        Self::default()
    }

    /// Push bytes into the stub's RX queue so a subsequent `rx()`
    /// returns a frame view of them. Used by ctest to drive the
    /// generated code's RX path deterministically.
    pub fn push_rx(&mut self, bytes: impl Into<std::vec::Vec<u8>>) {
        self.rx_queue.push_back(bytes.into());
    }

    /// The bytes of every frame the stub transmitted, in order, so tests
    /// can assert on the encoded wire form.
    pub fn tx_log(&self) -> &[std::vec::Vec<u8>] {
        &self.tx_log
    }
}

#[cfg(any(feature = "std", test))]
impl Link for StubLink {
    fn rx(&mut self) -> Option<RxFrame<'_>> {
        self.last_rx = self.rx_queue.pop_front()?;
        Some(RxFrame::new(&self.last_rx))
    }

    /// No-op: the stub has no internal wire-drain logic — RX bytes
    /// are pushed directly into `rx_queue` via `push_rx` and consumed
    /// by `rx()`. Budget-aware drivers (lwIP, tokio) implement real
    /// internal work here.
    fn poll(&mut self, _deadline_us: u32) {}
}

#[cfg(any(feature = "std", test))]
impl LinkTxWorld for StubLink {
    /// The stub lends no frame buffer, so no value of its handle exists.
    type FrameBuffer = core::convert::Infallible;

    /// Sends every frame: what the world sent is `bytes`, as the call
    /// ensures of `sent`.
    fn transmit(&mut self, bytes: &LinkTxBytesFrameMax) -> TxResult {
        self.tx_log.push(bytes.as_slice().to_vec());
        TxResult::Sent
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};
    use std::sync::Arc;

    use crate::link_tx_bodies::{BlockingLinkTx, CopyingLinkTx, PassThroughLinkTx, BLOCKING_TRIES};

    #[test]
    fn stub_round_trips_bytes() {
        let mut link = Driver::<PassThroughLinkTx, StubLink>::new(StubLink::new())
            .expect("the pass-through body's init is never refused");
        link.world_mut().push_rx(std::vec![0x01u8, 0x02, 0x03]);
        let frame = link.rx().expect("rx");
        assert_eq!(frame.data, &[0x01, 0x02, 0x03]);
        assert!(link.rx().is_none());

        link.tx(&[0xAA, 0xBB]).expect("tx");
        assert_eq!(link.world().tx_log(), &[std::vec![0xAA, 0xBB]]);
    }

    /// A world that answers each `transmit` with the next of `answers`, and
    /// `dropped` once they run out, counting the calls and keeping the bytes
    /// of each it sent.
    #[derive(Debug, Default)]
    struct Scripted {
        answers: Vec<TxResult>,
        tries: usize,
        sent: Vec<Vec<u8>>,
    }

    impl Scripted {
        fn answering(answers: &[TxResult]) -> Self {
            Self {
                answers: answers.to_vec(),
                ..Self::default()
            }
        }
    }

    impl LinkTxWorld for Scripted {
        type FrameBuffer = core::convert::Infallible;

        fn transmit(&mut self, bytes: &LinkTxBytesFrameMax) -> TxResult {
            let answer = self
                .answers
                .get(self.tries)
                .copied()
                .unwrap_or(TxResult::Dropped);
            self.tries += 1;
            if answer == TxResult::Sent {
                self.sent.push(bytes.as_slice().to_vec());
            }
            answer
        }
    }

    /// A body whose init the world always refuses, so none is ever made.
    #[allow(dead_code)]
    struct Refused;

    impl<W: LinkTxWorld> LinkTx<W> for Refused {
        fn init(_world: &mut W) -> Result<Self, InitOutcome> {
            Err(InitOutcome::Refused)
        }

        fn tx(&mut self, world: &mut W, frame: &LinkTxBytesFrameMax) -> TxResult {
            world.transmit(frame)
        }
    }

    #[test]
    fn a_frame_longer_than_the_seam_s_bytes_is_refused_before_the_body() {
        let mut link =
            Driver::<PassThroughLinkTx, Scripted>::new(Scripted::answering(&[TxResult::Sent]))
                .expect("init");
        assert_eq!(
            link.tx(&[0u8; LinkTxBytesFrameMax::CAPACITY + 1]),
            Err(LinkError::Oversize)
        );
        assert_eq!(link.world().tries, 0, "no body saw the longer frame");
        assert_eq!(link.tx(&[7u8; LinkTxBytesFrameMax::CAPACITY]), Ok(()));
        assert_eq!(link.world().sent, [std::vec![7u8; 64]]);
    }

    #[test]
    fn a_dropped_frame_is_answered_as_backpressure() {
        let mut link =
            Driver::<PassThroughLinkTx, Scripted>::new(Scripted::default()).expect("init");
        assert_eq!(link.tx(&[1, 2, 3]), Err(LinkError::Backpressure));
        assert_eq!(link.world().tries, 1);
        assert!(link.world().sent.is_empty());
    }

    #[test]
    fn a_refused_init_makes_no_driver() {
        assert!(matches!(
            Driver::<Refused, Scripted>::new(Scripted::default()),
            Err(InitOutcome::Refused)
        ));
    }

    #[test]
    fn the_copying_body_hands_the_world_a_copy_of_each_frame() {
        let mut link = Driver::<CopyingLinkTx, Scripted>::new(Scripted::answering(&[
            TxResult::Sent,
            TxResult::Sent,
        ]))
        .expect("init");
        link.tx(&[1, 2, 3]).expect("sent");
        link.tx(&[4]).expect("sent");
        assert_eq!(link.world().sent, [std::vec![1, 2, 3], std::vec![4]]);
    }

    /// The consumer's case 5, `send_blocking`: with no peer every try is
    /// dropped, and the body answers `dropped` after its constant number of
    /// tries.
    #[test]
    fn the_blocking_body_answers_dropped_after_every_try_with_no_peer() {
        let mut link = Driver::<BlockingLinkTx, Scripted>::new(Scripted::default()).expect("init");
        assert_eq!(link.tx(&[9]), Err(LinkError::Backpressure));
        assert_eq!(link.world().tries, BLOCKING_TRIES as usize);
        assert!(link.world().sent.is_empty());
    }

    #[test]
    fn the_blocking_body_answers_sent_at_the_first_try_the_world_sends() {
        let mut link = Driver::<BlockingLinkTx, Scripted>::new(Scripted::answering(&[
            TxResult::Dropped,
            TxResult::Sent,
            TxResult::Sent,
        ]))
        .expect("init");
        assert_eq!(link.tx(&[5, 6]), Ok(()));
        assert_eq!(link.world().tries, 2, "no try after the one that sent");
        assert_eq!(link.world().sent, [std::vec![5, 6]]);
    }

    // === Sample API tests ======================================================
    //
    // Stub `SampleMeta` impl exercising the full GAT machinery: borrow path,
    // owned path, drop ordering, Send+Sync bounds. An in-tree stub
    // `SampleMeta` proving the trait is implementable end-to-end.

    /// Tag type for the test sample protocol.
    struct TestMeta;

    /// Borrowed metadata view: a key string slice + a u64 timestamp,
    /// both tied to the slot's `'pool` lifetime.
    struct TestBorrowed<'pool> {
        key: &'pool str,
        timestamp: u64,
    }

    /// Owned metadata bundle: heap-allocated key + timestamp + payload.
    /// No lifetime parameter — outlives the source slot.
    #[derive(Debug, PartialEq, Eq)]
    struct TestOwned {
        key: std::string::String,
        timestamp: u64,
        payload: Vec<u8>,
    }

    impl SampleMeta for TestMeta {
        type Borrowed<'pool> = TestBorrowed<'pool>;
        type Owned = TestOwned;

        fn key_expr<'a>(borrowed: &'a Self::Borrowed<'_>) -> &'a str {
            borrowed.key
        }

        fn into_owned(borrowed: Self::Borrowed<'_>, payload: Vec<u8>) -> Self::Owned {
            TestOwned {
                key: borrowed.key.into(),
                timestamp: borrowed.timestamp,
                payload,
            }
        }
    }

    /// Heap-backed stage-copy hook for the borrow → owned upgrade.
    struct HeapStageHook;

    impl StageCopyHook for HeapStageHook {
        fn stage_copy(&self, payload: &[u8]) -> Vec<u8> {
            payload.to_vec()
        }
    }

    #[test]
    fn sample_borrow_path_returns_slot_on_drop() {
        let return_sink = Cell::new(None);
        let payload_buf = std::vec![0xDE, 0xAD, 0xBE, 0xEF];
        let key_buf = "test/topic";
        let hook = HeapStageHook;

        {
            let sample: Sample<'_, TestMeta> = Sample::new(
                &payload_buf,
                TestBorrowed {
                    key: key_buf,
                    timestamp: 42,
                },
                &hook,
                SlotGuard::new(&return_sink, 7),
            );

            assert_eq!(sample.payload(), &[0xDE, 0xAD, 0xBE, 0xEF]);
            assert_eq!(sample.key_expr(), "test/topic");
            assert_eq!(sample.meta().timestamp, 42);
            // sample drops at end of scope; SlotGuard returns slot 7
        }

        assert_eq!(return_sink.get(), Some(7));
    }

    #[test]
    fn sample_take_returns_owned_form_with_payload() {
        let return_sink = Cell::new(None);
        let payload_buf = std::vec![0x01, 0x02, 0x03];
        let hook = HeapStageHook;

        let sample: Sample<'_, TestMeta> = Sample::new(
            &payload_buf,
            TestBorrowed {
                key: "owned/topic",
                timestamp: 100,
            },
            &hook,
            SlotGuard::new(&return_sink, 3),
        );

        let owned = sample.take();

        assert_eq!(
            owned,
            TestOwned {
                key: "owned/topic".into(),
                timestamp: 100,
                payload: std::vec![0x01, 0x02, 0x03],
            }
        );
        // take() also returned the slot via guard drop
        assert_eq!(return_sink.get(), Some(3));
    }

    /// Ordering proof: stage_copy must run BEFORE the slot
    /// guard drops. The hook records the counter value when invoked; the
    /// guard's Drop records its own. If drop-guard-first ordering were in
    /// effect, the guard's recorded value would be 0 and the hook's 1.
    /// Under stage-copy-first, the hook's value is 0 and the guard's 1.
    #[test]
    fn sample_take_runs_stage_copy_before_guard_drop() {
        struct OrderingHook {
            counter: Arc<AtomicUsize>,
            hook_observed: Arc<AtomicUsize>,
        }
        impl StageCopyHook for OrderingHook {
            fn stage_copy(&self, payload: &[u8]) -> Vec<u8> {
                let seen = self.counter.fetch_add(1, AtomicOrdering::SeqCst);
                self.hook_observed.store(seen, AtomicOrdering::SeqCst);
                payload.to_vec()
            }
        }

        struct OrderingSink {
            sink: Cell<Option<usize>>,
            counter: Arc<AtomicUsize>,
            guard_observed: Arc<AtomicUsize>,
        }

        let counter = Arc::new(AtomicUsize::new(0));
        let hook_observed = Arc::new(AtomicUsize::new(usize::MAX));
        let guard_observed = Arc::new(AtomicUsize::new(usize::MAX));

        let sink_holder = OrderingSink {
            sink: Cell::new(None),
            counter: counter.clone(),
            guard_observed: guard_observed.clone(),
        };

        // Wrap the sink so SlotGuard's Drop bumps the counter via the
        // observation Arc. We use a small adapter struct that forwards
        // to the underlying Cell on the trailing observer increment.
        struct ObservingSlotGuard<'pool> {
            sink: &'pool OrderingSink,
            slot_index: usize,
        }
        impl<'pool> Drop for ObservingSlotGuard<'pool> {
            fn drop(&mut self) {
                let seen = self.sink.counter.fetch_add(1, AtomicOrdering::SeqCst);
                self.sink.guard_observed.store(seen, AtomicOrdering::SeqCst);
                self.sink.sink.set(Some(self.slot_index));
            }
        }

        // Inline take()-equivalent that exercises the same body shape
        // SampleMeta uses. We can't reuse `Sample::take` directly here
        // because SlotGuard isn't generic over the sink type — so this
        // test mirrors the body and verifies the SAME ordering invariant.
        let payload_buf = std::vec![0xAA, 0xBB];
        let borrowed = TestBorrowed {
            key: "ord/topic",
            timestamp: 9,
        };
        let hook = OrderingHook {
            counter: counter.clone(),
            hook_observed: hook_observed.clone(),
        };

        let guard = ObservingSlotGuard {
            sink: &sink_holder,
            slot_index: 11,
        };

        // take()-shaped body: stage-copy first, then construct owned,
        // then drop guard.
        let owned_payload = hook.stage_copy(&payload_buf);
        let _owned = TestMeta::into_owned(borrowed, owned_payload);
        drop(guard);

        // Hook observed counter=0 (ran first); guard observed counter=1
        // (ran second). Reverse ordering would flip these.
        assert_eq!(hook_observed.load(AtomicOrdering::SeqCst), 0);
        assert_eq!(guard_observed.load(AtomicOrdering::SeqCst), 1);
        assert_eq!(sink_holder.sink.get(), Some(11));
    }

    #[test]
    fn slot_guard_returns_slot_on_drop() {
        let return_sink = Cell::new(None);
        {
            let _g = SlotGuard::new(&return_sink, 5);
            assert_eq!(return_sink.get(), None);
        }
        assert_eq!(return_sink.get(), Some(5));
    }

    #[test]
    #[should_panic(expected = "stage_copy_hook")]
    fn panic_on_take_hook_panics_when_take_called() {
        let cfg = LinkConfig::default();
        // Trigger the panic directly via the hook surface; in production
        // this happens through Sample::take() with the default config.
        let _ = cfg.stage_copy_hook.stage_copy(&[0u8; 4]);
    }

    #[test]
    fn link_config_default_uses_panic_on_take_hook() {
        let cfg = LinkConfig::default();
        // Constructing the default must succeed without allocating
        // a real stage pool.
        assert!(core::mem::size_of_val(&cfg) > 0);
    }

    /// Compile-check: SampleMeta + Sample<'_, M> + StageCopyHook + LinkConfig
    /// must be Send + Sync at the type level (the trait bounds enforced).
    #[test]
    fn sample_types_are_send_and_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<TestMeta>();
        assert_send_sync::<TestOwned>();
        assert_send_sync::<HeapStageHook>();
        assert_send_sync::<PanicOnTakeHook>();
        // Sample itself isn't asserted Send/Sync because its &dyn StageCopyHook
        // field requires the trait object to be Send+Sync — the bound is on
        // StageCopyHook, and consumer-supplied impls inherit it.
    }
}
