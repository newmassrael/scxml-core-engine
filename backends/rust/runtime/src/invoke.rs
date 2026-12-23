// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

//! §scxml-6.4: Invoke lifecycle management — Single Source of Truth
//!
//! 1:1 port of C++ `sce/include/core/InvokeHelper.h`.
//!
//! # Defer / Cancel / Execute Pattern
//!
//! §scxml-6.4 requires that invoke elements in states entered-but-not-exited
//! during a macrostep are executed at the **end** of that macrostep:
//!
//! 1. **Entry** → `defer_invoke`: add to pending list
//! 2. **Exit**  → `cancel_invokes_for_state`: remove from pending list
//! 3. **Macrostep end** → `execute_pending_invokes`: execute all remaining
//!
//! This prevents invoking in states that are immediately exited (test 422).

use std::fmt::Debug;

/// §scxml-6.4: Pending invoke structure for defer/cancel/execute pattern.
///
/// Matches C++ `PendingInvoke` struct in generated code.
#[derive(Debug, Clone)]
pub struct PendingInvoke<S: Copy + PartialEq + Debug> {
    /// §scxml-6.4.1: Runtime-generated invoke identifier
    /// Format: "stateid.platformid.index" (e.g., "s01.140234567890._invoke_0")
    pub invoke_id: String,
    /// State containing the invoke element
    pub state: S,
    /// The `<invoke>` this entry defers, as the document names it — what the
    /// execute step dispatches on, compared whole. Reading it back out of
    /// `invoke_id` by substring matched `probe` against `probe2`.
    pub document_id: &'static str,
}

/// §scxml-6.4: Active child session tracking.
///
/// Matches C++ `ChildSession` struct in generated code.
#[derive(Debug, Clone)]
pub struct ChildSession {
    /// Child's session ID (format: "parentSessionId.invokeId")
    pub session_id: String,
    /// Invoke element ID (e.g., "_invoke_0")
    pub invoke_id: String,
    /// Parent's session ID
    pub parent_session_id: String,
    /// §scxml-6.4.1: Autoforward events to child
    pub autoforward: bool,
    /// §scxml-6.5: Finalize handler script content
    pub finalize_script: String,
}

/// §scxml-6.4: Defer invoke execution until macrostep end.
///
/// 1:1 port of C++ `InvokeHelper::deferInvoke`.
pub fn defer_invoke<S: Copy + PartialEq + Debug>(
    pending: &mut Vec<PendingInvoke<S>>,
    invoke: PendingInvoke<S>,
) {
    crate::log_seam::log_event!(INVOKE_DEFERRED, Str(&invoke.invoke_id));
    pending.push(invoke);
}

/// §scxml-6.4: Cancel pending invokes for exited state.
///
/// 1:1 port of C++ `InvokeHelper::cancelInvokesForState`.
/// Uses retain (inverse of C++ remove_if + erase).
pub fn cancel_invokes_for_state<S: Copy + PartialEq + Debug>(
    pending: &mut Vec<PendingInvoke<S>>,
    state: S,
) {
    let before = pending.len();
    pending.retain(|p| {
        if p.state == state {
            crate::log_seam::log_event!(INVOKE_CANCELLED, Str(&p.invoke_id));
            false
        } else {
            true
        }
    });
    if pending.len() < before {
        crate::log_seam::log_event!(
            INVOKES_CANCELLED_FOR_STATE,
            U32(crate::log_seam::count(before - pending.len()))
        );
    }
}

/// §scxml-6.4: Execute all pending invokes at macrostep end.
///
/// 1:1 port of C++ `InvokeHelper::executePendingInvokes`.
/// Copy-and-clear pattern prevents iterator invalidation during execution
/// (executing an invoke may trigger events that modify the pending list).
pub fn execute_pending_invokes<S: Copy + PartialEq + Debug, F>(
    pending: &mut Vec<PendingInvoke<S>>,
    mut executor: F,
) where
    F: FnMut(&PendingInvoke<S>),
{
    if pending.is_empty() {
        return;
    }

    crate::log_seam::log_event!(
        INVOKES_EXECUTING,
        U32(crate::log_seam::count(pending.len()))
    );

    // §scxml-6.4: Take pending list to prevent iterator invalidation
    let invokes_to_execute = std::mem::take(pending);

    for invoke_info in &invokes_to_execute {
        crate::log_seam::log_event!(INVOKE_STARTING, Str(&invoke_info.invoke_id));
        executor(invoke_info);
    }
}

/// §scxml-6.3.1: what every `done.invoke.<id>` begins with, spelled once so
/// building the name and recognising it cannot disagree.
pub const DONE_INVOKE_PREFIX: &str = "done.invoke.";

/// §scxml-3.12.1: the generic completion descriptor. A document that names no
/// specific `done.invoke.<id>` matches every completion through it, so it is
/// the event a completion falls back to when the specific name is not one the
/// document declares.
pub const DONE_INVOKE_EVENT: &str = "done.invoke";

/// The event an invocation that did not finish raises instead of its
/// completion — a host-run invocation past its `_sce_deadline_ms` — named
/// the way `sce:mesh-rpc` names a request that ran out of time
/// (SCE_MESH.md §9.5), so a document handles the two alike. Specific form:
/// `error.invoke.<id>`.
pub const ERROR_INVOKE_PREFIX: &str = "error.invoke.";

/// The generic form of [`ERROR_INVOKE_PREFIX`], for a document that names
/// no specific `error.invoke.<id>` — as [`DONE_INVOKE_EVENT`] is for a
/// completion.
pub const ERROR_INVOKE_EVENT: &str = "error.invoke";

/// §scxml-6.3.1: Create done.invoke event name.
///
/// 1:1 port of C++ `InvokeHelper::createDoneInvokeEventName`.
pub fn create_done_invoke_event_name(invoke_id: &str) -> String {
    format!("{DONE_INVOKE_PREFIX}{invoke_id}")
}

/// §scxml-3.12.1: Validate invoke ID format.
///
/// 1:1 port of C++ `InvokeHelper::isValidInvokeId`.
pub fn is_valid_invoke_id(invoke_id: &str) -> bool {
    !invoke_id.is_empty()
}

/// §scxml-6.4: Get count of pending invokes.
pub fn get_pending_count<S: Copy + PartialEq + Debug>(pending: &[PendingInvoke<S>]) -> usize {
    pending.len()
}

/// §scxml-6.4: Check if specific invoke is pending.
pub fn is_invoke_pending<S: Copy + PartialEq + Debug>(
    pending: &[PendingInvoke<S>],
    invoke_id: &str,
) -> bool {
    pending.iter().any(|p| p.invoke_id == invoke_id)
}
