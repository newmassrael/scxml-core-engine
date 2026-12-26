// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// SCE Mesh PatternKind — wire-stable communication pattern discriminator.
//
// Values are IMMUTABLE once shipped. Range 1-9 is in use; 10-13 carry a
// subscription to a published value (SCE_MESH.md §mesh-8.1, as docs/adr/0152
// D4 amends it: valueSubscribe, valueReset, valueChange, valueEnd), which the
// C++ router does not carry and its build refuses, so this set leaves them out
// as it leaves out 22, and dispatchEnvelope drops one as a value it does not
// know. 14-20 cover the full remote invoke
// lifecycle (§mesh-9.6.2, Session F) — all seven wires are active and carry
// the parent/child session lifecycle: wire 14 `InvokeStart` (P→C) starts
// a child session, wire 15 `InvokeStarted` (C→P) stashes the child's
// session endpoint, wire 16 `ChildEvent` (C→P) carries child→parent
// events, wire 17 `ParentEvent` (P→C) carries parent→child autoforwarded
// events, wire 18 `InvokeDone` (C→P) signals child final-state completion
// with donedata, wire 19 `InvokeCancel` (P→C) terminates the child
// session, and wire 20 `InvokeError` (bidirectional) reports instantiation
// or transport-unavailable failures (SCE_MESH.md §mesh-9.6). 21 is
// `ParallelRegionDone` — the distributed parallel-final barrier envelope
// (§mesh-16.5) whose consumer is the `ParallelCompletionTracker` on the root
// partition. Adding a variant requires a new wire value — never reuse.
// Serialized into MeshEnvelope key 3 as CBOR uint16.

#ifndef SCE_CPP_MESH_PATTERN_KIND_H
#define SCE_CPP_MESH_PATTERN_KIND_H

#include <cstdint>

namespace SCE::Mesh {

enum class PatternKind : uint16_t {
    FireForget = 1,
    RpcRequest = 2,
    RpcReply = 3,  // success or error — see envelope.rpc_status
    EventSubscribe = 4,
    EventUnsubscribe = 5,
    EventNotify = 6,
    FieldRead = 7,
    FieldWrite = 8,
    FieldNotify = 9,
    // 10-13 are a subscription's patterns (docs/adr/0152, D4), which the C++ router does not carry. SCE_MESH.md
    // §mesh-9.6.2 — full remote invoke lifecycle (Session F). All seven wires (14-20) are active;
    // each carries one edge of the §scxml-6.4 parent/child session lifecycle over same-device shm.
    InvokeStart = 14,
    InvokeStarted = 15,
    ChildEvent = 16,
    ParentEvent = 17,
    InvokeDone = 18,
    InvokeCancel = 19,
    InvokeError = 20,
    ParallelRegionDone = 21,  // SCE_MESH.md §mesh-16.5 — distributed parallel-final barrier envelope.
    // 22 is the durable receipt's (SCE_MESH.md section 10.11), not built yet. 23 is the one
    // control message of a causal route (docs/adr/0085, section 3.2), which never reaches an
    // engine: a causal binding's route (mesh/CausalRoute.h) takes it before dispatch, and
    // dispatchEnvelope drops one that arrives on any other binding.
    CausalVector = 23,
    // 24 is a store binding's notice of a refused envelope (docs/adr/0116, "Amendment of
    // 2026-12-25"), which the C++ router does not carry and its build refuses.
};

/// Wire-value guards. Any reorder or renumber breaks cross-machine
/// envelopes and must fail to compile. Update ONLY when intentionally
/// introducing a new variant at an unused value.
static_assert(static_cast<uint16_t>(PatternKind::FireForget) == 1, "PatternKind wire value changed");
static_assert(static_cast<uint16_t>(PatternKind::RpcRequest) == 2, "PatternKind wire value changed");
static_assert(static_cast<uint16_t>(PatternKind::RpcReply) == 3, "PatternKind wire value changed");
static_assert(static_cast<uint16_t>(PatternKind::EventSubscribe) == 4, "PatternKind wire value changed");
static_assert(static_cast<uint16_t>(PatternKind::EventUnsubscribe) == 5, "PatternKind wire value changed");
static_assert(static_cast<uint16_t>(PatternKind::EventNotify) == 6, "PatternKind wire value changed");
static_assert(static_cast<uint16_t>(PatternKind::FieldRead) == 7, "PatternKind wire value changed");
static_assert(static_cast<uint16_t>(PatternKind::FieldWrite) == 8, "PatternKind wire value changed");
static_assert(static_cast<uint16_t>(PatternKind::FieldNotify) == 9, "PatternKind wire value changed");
static_assert(static_cast<uint16_t>(PatternKind::InvokeStart) == 14, "PatternKind wire value changed");
static_assert(static_cast<uint16_t>(PatternKind::InvokeStarted) == 15, "PatternKind wire value changed");
static_assert(static_cast<uint16_t>(PatternKind::ChildEvent) == 16, "PatternKind wire value changed");
static_assert(static_cast<uint16_t>(PatternKind::ParentEvent) == 17, "PatternKind wire value changed");
static_assert(static_cast<uint16_t>(PatternKind::InvokeDone) == 18, "PatternKind wire value changed");
static_assert(static_cast<uint16_t>(PatternKind::InvokeCancel) == 19, "PatternKind wire value changed");
static_assert(static_cast<uint16_t>(PatternKind::InvokeError) == 20, "PatternKind wire value changed");
static_assert(static_cast<uint16_t>(PatternKind::ParallelRegionDone) == 21, "PatternKind wire value changed");
static_assert(static_cast<uint16_t>(PatternKind::CausalVector) == 23, "PatternKind wire value changed");

}  // namespace SCE::Mesh

#endif  // SCE_CPP_MESH_PATTERN_KIND_H
