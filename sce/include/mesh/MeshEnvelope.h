// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// SCE Mesh MeshEnvelope — cross-transport message envelope.
//
// CloudEvents v1.0 field naming where applicable (id, source, type, subject,
// datacontenttype, data) with SCE-specific extensions (pattern, rpc_status,
// invoke_id, qos). Wire form is canonical CBOR (RFC 8949 §4.2.1) with
// integer keys; see MeshEnvelopeCodec for encode/decode.
//
// Authoritative schema and key map: SCE_MESH.md §mesh-13 "Pattern Realization".

#ifndef SCE_CPP_MESH_MESH_ENVELOPE_H
#define SCE_CPP_MESH_MESH_ENVELOPE_H

#include "mesh/CausalEntry.h"
#include "mesh/PatternKind.h"
#include "mesh/PayloadCodec.h"
#include "mesh/QosHints.h"
#include "mesh/RpcStatus.h"

#include <array>
#include <cstdint>
#include <optional>
#include <string>
#include <vector>

namespace SCE::Mesh {

struct MeshEnvelope {
    // ── Required (CloudEvents core + SCE pattern discriminator) ──
    std::array<uint8_t, 16> id{};                       // CE 'id'              — UUID v7 (v4 fallback)
    std::string source;                                 // CE 'source'          — sender machine name
    std::string type;                                   // CE 'type'            — SCXML event name
    PatternKind pattern = PatternKind::FireForget;      // SCE extension — pattern discriminator
    PayloadCodec datacontenttype = PayloadCodec::None;  // CE 'datacontenttype' — payload codec
    std::vector<uint8_t> data;  // CE 'data'            — payload bytes (codec-encoded; may be empty)

    // ── Optional ──
    std::optional<std::string> subject;  // CE 'subject' — interaction key (someip method_id, zenoh key)
    std::optional<std::array<uint8_t, 16>> correlation_id;  // RPC req↔resp matching (UUID v7)
    /// CE-extension — response routing endpoint. On a remote invoke's
    /// `InvokeStart`, `InvokeStarted` and `ChildEvent` it is the sending
    /// session's Mesh endpoint (common/MeshEndpoint.h), which the receiver
    /// names as the origin of that session's events (docs/adr/0090).
    std::optional<std::string> reply_to;
    std::optional<std::array<uint8_t, 16>> invoke_id;  // RESERVED for <invoke type="sce:mesh-rpc"> lifecycle
    /// SCE-extension — per-session routing identifier (UUID v7, generated
    /// once per TransportRouter construction). `source` carries the stable
    /// document identity (machine_name); `routing_id` discriminates sessions
    /// of the same document at echo-filter and self-observation sites.
    /// Absent on inbound envelopes from peers that have not yet been
    /// migrated to stamp this field — self-filter callers MUST require both
    /// `has_value()` AND equality against the local `routing_id_`, so an
    /// unstamped envelope never collides with the local session. Document
    /// identity invariant lives in SCE_MESH.md §mesh-10.9.
    std::optional<std::array<uint8_t, 16>> routing_id;
    std::optional<RpcStatus> rpc_status;           // RpcReply only (absent ⇒ Ok)
    std::optional<std::string> rpc_error_message;  // RpcReply non-Ok detail
    std::optional<uint64_t> deadline_unix_ms;      // RPC absolute deadline
    /// NOT YET SERIALIZED: present in-memory only. encode/decode silently
    /// drops this field. Do not rely on round-trip equality when qos is set.
    /// Wire serialization (CBOR key 13) is added in Session C/D together
    /// with the first transport that consumes QoS hints.
    std::optional<QosHints> qos;
    /// Per-(source, target) monotonic sequence number stamped by the
    /// sender's mesh-send-callback when the route requires ordering. Wire
    /// serialization is CBOR integer key 14 (SCE_MESH.md §mesh-10.6.3). Absent
    /// on envelopes whose sending route has `ordering: none` or runs on a
    /// transport that `supplies_ordering=true`; receivers with an active
    /// OrderingBuffer drop envelopes missing this field and raise
    /// error.communication.missing_sequence (pre-release wire format; no
    /// backward-compat shim).
    std::optional<std::uint64_t> sequence_no;

    /// SCE_MESH.md §mesh-16.5 wire-21 region routing — replaces the earlier
    /// `subject = "parallel_id/region_id"` string-concat subject field.
    /// The non-root partition's `sendParallelRegionDone` sets BOTH fields
    /// on every wire-21 envelope; the root partition's `onParallelRegionDone`
    /// dispatches by `parallel_id` to the matching `tracker_<pid>_` and
    /// forwards `region_id` into `onRemoteRegionComplete`. Receiver MUST
    /// check both `has_value()` and silently drop otherwise — a wire-21
    /// envelope missing either field violates the sender contract.
    /// CBOR integer keys 16 (parallel_id) and 17 (region_id).
    std::optional<std::string> parallel_id;
    std::optional<std::string> region_id;

    /// SCE_MESH.md §mesh-9.6.2 wire-15 `InvokeStarted` — carries the child
    /// session's URI endpoint back to the parent. Format per §mesh-9.6.1 L1410:
    /// `<parent_device>:<parent_machine>:<invoke_id>`. The parent stashes
    /// this string into `activeInvokes_[invoke_id].sessionId` so that
    /// (a) subsequent wire-16 `ChildEvent` envelopes stamp `_event.origin`
    /// with it (§mesh-9.6.3), and (b) finalize/autoforward matching against
    /// the child's identity survives across process boundaries. Absent on
    /// every other wire. CBOR integer key 18.
    std::optional<std::string> child_session_id;

    /// A causal route's tag (SCE_MESH.md §mesh-10.12; docs/adr/0085,
    /// section 3.2): the view's epoch (CBOR key 19) and a vector of at most 64
    /// entries (key 20), the sender's own entry first. On a change that
    /// entry is its dot and the rest its causal context; on a
    /// `CausalVector` the vector is the sender's delivered vector. Present
    /// together, on a causal route only; a receiver that finds one without
    /// the other cannot place the envelope and does not deliver it.
    std::optional<std::uint64_t> causal_epoch;
    std::optional<std::vector<CausalEntry>> causal_vector;

    /// The repair partner a `CausalVector` names (docs/adr/0085, section
    /// 3.4; CBOR key 22): the replica identity, a 16-byte UUID v7, of the one
    /// member that answers it, and answers it to its sender alone. On a
    /// `CausalVector` that names one, and on no other envelope.
    std::optional<std::array<uint8_t, 16>> causal_partner;

    /// The instance of an open machine that sent the envelope (CBOR key 21;
    /// docs/adr/0113, D1; docs/adr/0181): with `source`, the machine, it is
    /// the pair a server keys the sender's window and mailbox on. A text of at
    /// most 64 bytes on the wire; absent on an envelope of a machine that is
    /// not open.
    std::optional<std::string> instance;

    /// Whom the sender quotes (CBOR keys 23 and 24; docs/adr/0194, the
    /// amendment of 2026-12-27, A1): the principal a machine that judged a
    /// caller's credential itself asks for. The subject is the principal's
    /// name as its issuer wrote it, at most 256 bytes on the wire, and the
    /// issuer at most 1024; with no issuer the subject is the name of a kind
    /// of one principal. Absent on an envelope that quotes nobody.
    std::optional<std::string> quoted_subject;
    std::optional<std::string> quoted_issuer;

    bool operator==(const MeshEnvelope &other) const noexcept {
        return id == other.id && source == other.source && type == other.type && pattern == other.pattern &&
               datacontenttype == other.datacontenttype && data == other.data && subject == other.subject &&
               correlation_id == other.correlation_id && reply_to == other.reply_to && invoke_id == other.invoke_id &&
               rpc_status == other.rpc_status && rpc_error_message == other.rpc_error_message &&
               deadline_unix_ms == other.deadline_unix_ms && qos == other.qos && sequence_no == other.sequence_no &&
               routing_id == other.routing_id && parallel_id == other.parallel_id && region_id == other.region_id &&
               child_session_id == other.child_session_id && causal_epoch == other.causal_epoch &&
               causal_vector == other.causal_vector && causal_partner == other.causal_partner &&
               instance == other.instance && quoted_subject == other.quoted_subject &&
               quoted_issuer == other.quoted_issuer;
    }
};

}  // namespace SCE::Mesh

#endif  // SCE_CPP_MESH_MESH_ENVELOPE_H
