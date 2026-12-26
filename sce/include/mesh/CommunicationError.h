// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// SCE Mesh CommunicationError — `_event.data` builder for the
// `error.communication` event class.
//
// SCE_MESH.md §mesh-10.7.1 pins the JSON-shaped `_event.data` convention for
// `error.*` events; §mesh-16.7 catalogues the reason codes and their per-
// condition extra fields. This header is the runtime single-source-of-
// truth for that shape: every call site that needs to raise
// `error.communication` populates a `CommunicationError` value and asks
// `toJsonBytes()` to render it. The resulting bytes are suitable for
// `MeshEnvelope::data` when `datacontenttype == PayloadCodec::Json`.
//
// Field set covers the baseline (errorName, reason, detail, source,
// envelope_id), the §mesh-16.7 row-8 `PEER_PARTITIONED` extras
// (target / last_seen_ms_ago), the §mesh-16.7 row-12 `ORDERING_GAP`
// extras (lost_seq_lo / lost_seq_hi), the §mesh-16.7 row-6
// `PARALLEL_BARRIER_TIMEOUT` extras (parallel_id / missing_regions /
// timeout_ms), the §mesh-16.7 row-13 `REGION_PARTITIONED` extras
// (machine / partition, reusing last_seen_ms_ago), the §mesh-16.7
// row-4 `ENVELOPE_CORRUPT` extras (transport / codec / position),
// the §mesh-16.7 row-5 `INVOKE_CHILD_LOST` extras (invoke_id as a wire
// string covering both §mesh-9.5 UUID-form and §mesh-9.6 W3C-string-form,
// reusing target), the §mesh-16.7 row-2 `SEND_FAILED` extras
// (transport_error, reusing transport / target), and the §mesh-16.7
// row-3 `DELIVERY_EXHAUSTED` extras (attempts, reusing
// transport / target / transport_error to carry the last observed
// API decline). Each raise site populates only the extras named in
// its row of the catalog; the remainder stay empty and are skipped
// on render.
//
// Design notes:
//   * Pure header; the canonical JSON render uses
//     `nlohmann::ordered_json` so insertion order is preserved — the
//     fixed field order (errorName → reason → optional extras) is
//     therefore the source order of the assignments inside
//     `toJsonBytes`.
//   * RFC 8259 escapes (`"`, `\\`, control chars) and the omit-when-
//     absent semantics for optionals are delegated to nlohmann; the
//     hand-rolled encoder this header used to carry is gone now that
//     `nlohmann/json.hpp` is already published through `sce_core` for
//     every consumer.
//   * `envelope_id` renders as the RFC 4122 §3 canonical 36-char form
//     produced by `SCE::uuid::to_string`, so authors comparing against
//     engine-side `_event.data.envelope_id` get the familiar hex-dash
//     shape rather than raw bytes.

#ifndef SCE_CPP_MESH_COMMUNICATION_ERROR_H
#define SCE_CPP_MESH_COMMUNICATION_ERROR_H

#include "common/ErrorData.h"
#include "common/Uuid.h"

#include <nlohmann/json.hpp>

#include <array>
#include <cstdint>
#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

namespace SCE::Mesh {

/// §mesh-16.7 reason-code vocabulary: the communication half of the one
/// vocabulary every engine and the Mesh write `_event.data.reason` from
/// (sce:std/engine/error_reason.scxml, docs/adr/0106 #111), generated into
/// sce/include/generated (tools/codegen/trees/runtime-cpp.toml). Its members
/// keep the names this header gave the rows (`ReasonCode::TransportUnavailable`),
/// and the wire string is the vocabulary's declared name
/// (`"transportUnavailable"`), so no spelling of a code is written here.
using ReasonCode = ::SCE::Common::ErrorReason;

/// The rows of `SCE_MESH.md` §mesh-16.7, in row order: the codes a
/// `CommunicationError` carries. `tests/mesh/ReasonCodeCatalogTest` holds it to
/// the markdown catalog in both directions, so adding a §mesh-16.7 row
/// requires adding its code to the vocabulary and to this list. Each row says
/// what its code reports.
inline constexpr std::array<ReasonCode, 21> kReasonCodeTable = {{
    // 1: transport connect or reconnect failure.
    ReasonCode::TransportUnavailable,
    // 2: envelope `send()` returns error from transport API.
    ReasonCode::SendFailed,
    // 3: reliable transport unable to deliver after configured retries.
    ReasonCode::DeliveryExhausted,
    // 4: inbound envelope deserialization or schema validation fails.
    ReasonCode::EnvelopeCorrupt,
    // 5: invoke child device unreachable (transport-level).
    ReasonCode::InvokeChildLost,
    // 6: parallel barrier timeout (§mesh-16.5).
    ReasonCode::ParallelBarrierTimeout,
    // 7: envelope dedup window overflow (sustained rate exceeds window
    // capacity).
    ReasonCode::DedupWindowOverflow,
    // 8: peer machine's liveness signal observed lost.
    ReasonCode::PeerPartitioned,
    // 9: transport backpressure queue full, outbound envelope dropped
    // (§mesh-10.10 `OutboundBuffer` at `max_pending_per_target`).
    ReasonCode::BackpressureDrop,
    // 10: peer rejected envelope due to authorization failure.
    ReasonCode::Unauthorized,
    // 11: inbound envelope reached an active `OrderingBuffer` without
    // `sequence_no` (§mesh-10.6.3).
    ReasonCode::MissingSequence,
    // 12: `OrderingBuffer` fast-forwarded past a missing sequence range after
    // `gap_timeout` expired (§mesh-10.6.4).
    ReasonCode::OrderingGap,
    // 13: peer region-partition's liveness signal observed lost (§mesh-16.4
    // per-partition liveness).
    ReasonCode::RegionPartitioned,
    // 14: an RpcReply carried a live correlation id but arrived from a peer
    // outside the request binding's §mesh-14.6 responder set. The correlation
    // entry is left in place, so the request stays answerable by a declared
    // responder; this raise is the loud-fail that keeps the rejection from
    // being a silent drop.
    ReasonCode::RpcReplyFromUndeclaredPeer,
    // 15: an envelope held by the §mesh-10.10 `OutboundBuffer` waiting for
    // peer readiness exceeded the deploy.yaml `outbound_buffer.max_age_ms`
    // bound and was dropped instead of dispatched when readiness finally
    // arrived. Distinct from row 9, which is a capacity bound observed at
    // admit: this one is an age bound observed at drain.
    ReasonCode::OutboundStaleDrop,
    // 16: a DDS notification reader whose deployment declared
    // `transports.dds.qos.deadline_ms` went a full period with no sample.
    // Distinct from row 8: the peer may be alive and merely publishing slower
    // than the deployment declared it would.
    ReasonCode::NotificationDeadlineMissed,
    // 17: a machine was restored from a checkpoint (§mesh-10.11), and an
    // envelope a peer source sent it after that checkpoint was durable may
    // have been admitted and lost with the process, which neither side can
    // know. Raised once per peer source in each restored session that holds
    // state for it, in the first macrostep after the restore (ADR 0045).
    ReasonCode::Restored,
    // 18: an envelope on a causal route tagged with another epoch than the
    // receiver's view, or by a replica the view does not hold. Raised by the
    // causal route (mesh/CausalRoute.h) through `causalViewMismatch`, on the
    // receiving side; the envelope is not delivered.
    ReasonCode::CausalViewMismatch,
    // 19: a response on a binding that verifies what its peer sends (an
    // https client under `verify:`, SCE_MESH.md section 22.9) whose
    // signature did not verify. Nothing of it is taken and nothing is
    // acknowledged; raised once per edge by the https client
    // (mesh/transports/HttpsClient.h), on the dialing side.
    ReasonCode::ResponseUnauthenticated,
    // 20: an instance of an open machine (docs/adr/0113, D4) was fenced:
    // its server answered an exchange made under the incarnation it held
    // `412`, so what it waited on may or may not have taken effect. Raised
    // on the dialing side by the Rust host core's router and by the generated
    // C++ router of an instance (docs/adr/0181, D9), once for each envelope
    // its https client tells it the server had not acknowledged.
    ReasonCode::OutcomeUnknown,
    // 21: the session of a machine bound over the store that a send reached
    // refused it, its position of the journals being one that will not come
    // (docs/adr/0116, "Amendment of 2026-12-25"). Raised by the Rust host
    // core, the one that carries a store binding; no C++ machine raises it.
    ReasonCode::SendRefused,
}};

/// The wire string of `code`: the vocabulary's declared name. The empty
/// string for a value no member names, which the enum holds only through a
/// cast, and the record then names no code.
[[nodiscard]] inline constexpr std::string_view reasonCodeString(ReasonCode code) {
    const char *name = ::SCE::Generated::ErrorReason::declared_name(code);
    return name != nullptr ? std::string_view(name) : std::string_view();
}

struct CommunicationError {
    /// §mesh-16.7 machine-readable reason code. Required — raise sites
    /// must populate it with one of `kReasonCodeTable`'s codes; the JSON
    /// emit writes its declared name.
    ReasonCode reason{ReasonCode::TransportUnavailable};

    /// §mesh-10.7.1 baseline: human-readable detail string. Optional.
    std::optional<std::string> detail;

    /// §mesh-10.7.1 baseline: envelope `source` (sender machine name) for
    /// inbound-triggered conditions. Absent for outbound-triggered
    /// conditions where `source` is not yet known.
    std::optional<std::string> source;

    /// §mesh-10.7.1 baseline: envelope id (UUID v7 bytes). Rendered as the
    /// RFC 4122 canonical 36-char string via SCE::uuid::to_string.
    std::optional<std::array<std::uint8_t, 16>> envelope_id;

    /// §mesh-16.7 row 5 (INVOKE_CHILD_LOST): wire-level invoke id of the
    /// invoke whose reply will never arrive. Two source-equivalent
    /// shapes share this single wire field:
    ///   * §mesh-9.5 `<invoke type="sce:mesh-rpc">` — caller stringifies
    ///     the UUID v7 correlation key (`SCE::uuid::to_string`) so
    ///     the wire shape is the canonical 36-char RFC 4122 form,
    ///     matching `envelope_id`.
    ///   * §mesh-9.6 `<invoke type="scxml">` — caller stashes the W3C
    ///     SCXML invokeId string directly (an author-declared
    ///     `<invoke id="myInvoke">` literal, or the codegen
    ///     auto-generated `_invoke_0` form). W3C 6.4.1 specifies
    ///     invokeid as a free-form string with no UUID requirement.
    ///
    /// The C++ field is `optional<string>` (not `array<uint8_t,16>`)
    /// to accommodate the §mesh-9.6 path natively without a parallel
    /// `invoke_string_id` field. Distinct from `envelope_id` (which
    /// keys the envelope that triggered an inbound condition) —
    /// `invoke_id` keys the invoke whose reply will never arrive.
    std::optional<std::string> invoke_id;

    /// §mesh-16.7 row 8 (PEER_PARTITIONED): deploy.yaml name of the peer
    /// whose liveliness token transitioned to DELETE (e.g. "motor").
    /// Authors branch on this inside
    /// `<transition event="error.communication"
    ///  cond="_event.data.reason == 'peerPartitioned' &&
    ///        _event.data.target == 'motor'">` to react to a specific
    /// peer's drop.
    std::optional<std::string> target;

    /// §mesh-16.7 row 8 (PEER_PARTITIONED): milliseconds since the last
    /// PUT sample was observed for this peer, measured against
    /// `std::chrono::steady_clock`. Signed so a reasonable sentinel
    /// exists should a future raise site need one; current raise
    /// sites populate it only when a PUT has been observed.
    std::optional<std::int64_t> last_seen_ms_ago;

    /// §mesh-16.7 row 9 (BACKPRESSURE_DROP) and other transport-keyed rows
    /// (1 TRANSPORT_UNAVAILABLE, 2 SEND_FAILED, 3 DELIVERY_EXHAUSTED,
    /// 4 ENVELOPE_CORRUPT): the transport kind ("someip", "zenoh_keyexpr",
    /// etc.) whose plumbing observed the condition. The target-keyed
    /// extra reuses the `target` member above.
    std::optional<std::string> transport;

    /// §mesh-16.7 row 2 (SEND_FAILED): underlying transport-API error
    /// message captured by the dispatcher at the moment of decline.
    /// SOME/IP populates a sentinel string when `app.send()` returns
    /// `false` (vsomeip exposes no errno equivalent); Zenoh populates
    /// `ZException::what()` when `Publisher::put` throws; both keep
    /// the field absent on the happy path. Distinct from the
    /// human-readable `detail` field (§mesh-10.7.1 baseline): `detail` is
    /// SCE-authored prose, `transport_error` is the raw API surface
    /// the SCXML author may want to log or correlate to transport
    /// telemetry. Pairs with `transport` (which names the binding)
    /// and `target` (which names the peer that declined).
    ///
    /// Row 3 DELIVERY_EXHAUSTED reuses this field to carry the LAST
    /// observed transport_error before the retry layer gave up — so
    /// the author can correlate the exhaustion event with the
    /// underlying API decline that drove the final attempt's failure.
    std::optional<std::string> transport_error;

    /// §mesh-16.7 row 10 (UNAUTHORIZED): underlying transport-API status
    /// string captured at the moment the peer rejected on
    /// authorization. Distinct from `transport_error` (row 2's
    /// SEND_FAILED dispatcher-decline): row 10 fires at the trust-
    /// boundary handshake (Zenoh TLS / SOMEIP SD denial), so the
    /// status string is the raw rejection text from the underlying
    /// API — `ZException::what()` for zenoh (carrying the TLS error
    /// chain), the SD response code label for SOMEIP. Lets the author
    /// log / correlate the rejection without re-deriving it from
    /// transport telemetry, while keeping the SCE-authored reason
    /// (`reason: "unauthorized"`) on the wire as the SCE-level signal.
    /// Absent on every other row's raise site — row 10 is the only
    /// producer.
    ///
    /// Production-deferred under current zenoh-cpp (axis-6 limitation,
    /// docs/SCE_AXIS_6_PATTERNS.md A6-001). zenoh-cpp generic-wraps
    /// every connection error into `Z_ENETWORK` so the `ZException::what()`
    /// substring scan in `mesh/third_party/AuthClassifier.h` does not
    /// fire — the zenoh-side row-10 raise path is dead code until
    /// upstream exposes a typed auth-failure discriminator. The SOMEIP
    /// SD-denial arm remains live (binding-declared classification, no
    /// text inspection needed).
    std::optional<std::string> transport_status;

    /// §mesh-16.7 row 3 (DELIVERY_EXHAUSTED): total number of dispatch
    /// attempts the retry layer made before giving up. Equals
    /// `max_retries + 1` for the common "exhausted after configured
    /// retries" path (first attempt + N retries); equals `1` when
    /// the dispatcher classified its first failure as TERMINAL
    /// (`SendResult.retryable == false`) and the retry layer
    /// fast-failed without consuming attempts. Absent on every other
    /// row's raise site — row 3 is the only producer.
    std::optional<std::int64_t> attempts;

    /// §mesh-16.7 row 4 (ENVELOPE_CORRUPT): payload codec name of the
    /// inbound envelope whose deserialization failed. Spec restricts
    /// the value to `"cbor" | "json" | "typed" | "raw"`. SCE's
    /// MeshEnvelope wire is canonical CBOR (§mesh-7.5) so every current
    /// raise site stamps `"cbor"`; the field exists in string form
    /// so future per-binding-codec transports can mark their slot
    /// without an enum-coupling refactor through the raise sites.
    std::optional<std::string> codec;

    /// §mesh-16.7 row 4 (ENVELOPE_CORRUPT): byte offset within the
    /// envelope at which deserialization failed, when the codec
    /// reports one. The generated envelope codec answers a refusal
    /// with the `CodecError` kind that refused it and leaves its
    /// cursor where it began, so `decodeEnvelope`'s bool return
    /// carries no post-failure offset and current raise sites leave
    /// this absent — preserving the
    /// optional contract documented in §mesh-16.7. A future codec
    /// upgrade that surfaces fault position populates this without
    /// touching the catalog row.
    std::optional<std::int64_t> position;

    /// §mesh-16.7 row 9 (BACKPRESSURE_DROP): outbound buffer depth at the
    /// moment the overflow was observed. Signed for symmetry with
    /// `last_seen_ms_ago`; depth is never negative in practice.
    std::optional<std::int64_t> queue_depth;

    /// §mesh-16.7 row 7 (DEDUP_WINDOW_OVERFLOW): per-sender dedup ring
    /// capacity (the emitting router's `kCapacity`, i.e. deploy.yaml
    /// `machines.<name>.dedup.window_size`, 256 by default) at the moment
    /// an eviction was observed. The "sustained rate exceeds capacity"
    /// condition the spec names is detected operationally as
    /// "novel-id insert evicted an existing entry" — the runtime
    /// cannot retain unbounded history to confirm a leaked duplicate,
    /// so eviction is the closest in-bounds signal of the underlying
    /// fault.
    std::optional<std::int64_t> window_size;

    /// §mesh-16.7 row 15 (OUTBOUND_STALE_DROP): how long the dropped
    /// envelope had been waiting for peer readiness, in milliseconds,
    /// measured from the admit that enqueued it to the drain that
    /// discarded it. Paired with the declared bound so an author can
    /// tell "barely over" from "the peer was gone for a minute"
    /// without correlating against deploy.yaml.
    std::optional<std::int64_t> age_ms;

    /// §mesh-16.7 row 15 (OUTBOUND_STALE_DROP): the deploy.yaml
    /// `outbound_buffer.max_age_ms` the drop was measured against.
    std::optional<std::int64_t> max_age_ms;

    /// §mesh-16.7 row 16 (NOTIFICATION_DEADLINE_MISSED): the deadline
    /// period the deployment declared, in milliseconds. Paired with
    /// `missed_count` so an author can tell one late sample from a
    /// publisher that has stopped.
    std::optional<std::int64_t> deadline_ms;

    /// §mesh-16.7 row 16: DDS's cumulative count of missed deadlines on
    /// this reader at the moment of the raise.
    std::optional<std::int64_t> missed_count;

    /// §mesh-16.7 row 12 (ORDERING_GAP): inclusive low end of the fast-
    /// forwarded sequence range.
    std::optional<std::uint64_t> lost_seq_lo;

    /// §mesh-16.7 row 12 (ORDERING_GAP): inclusive high end of the fast-
    /// forwarded sequence range.
    std::optional<std::uint64_t> lost_seq_hi;

    /// §mesh-16.7 row 6 (PARALLEL_BARRIER_TIMEOUT): author-declared id of
    /// the `<parallel>` whose §mesh-16.5 completion barrier fired. Always
    /// populated by the barrier-timeout raise site; absent for every
    /// other row. Authors branch on the combination of
    /// `reason == 'parallelBarrierTimeout'` and
    /// `_event.data.parallel_id == '<id>'` to react to a specific
    /// barrier.
    std::optional<std::string> parallel_id;

    /// §mesh-16.7 row 6 (PARALLEL_BARRIER_TIMEOUT): sorted list of region
    /// ids that had not reported completion when the barrier fired.
    /// Sender contract: non-empty — at least one region must be
    /// missing when the timer wins the race against the completion
    /// threshold. An empty vector indicates a raise-site contract
    /// violation. Rendered as a JSON array of strings.
    std::optional<std::vector<std::string>> missing_regions;

    /// §mesh-16.7 row 6 (PARALLEL_BARRIER_TIMEOUT): the deploy-declared
    /// `barrier_timeout_ms:` value in force when the timer armed.
    /// Serialized as an unsigned milliseconds count to match the
    /// shape §mesh-14 accepts at parse time.
    std::optional<std::uint64_t> timeout_ms;

    /// §mesh-16.7 row 13 (REGION_PARTITIONED): deploy.yaml machine name of
    /// the peer whose **partition** liveliness token transitioned to
    /// DELETE. Orthogonal to `target` (row 8) — row 13 is a machine +
    /// partition pair, row 8 is a machine identity. Authors branch on
    /// `_event.data.reason == 'regionPartitioned' &&
    ///  _event.data.machine == 'motor' &&
    ///  _event.data.partition == 'motor_right'` to react to a specific
    /// region going down within a sibling machine.
    std::optional<std::string> machine;

    /// §mesh-16.7 row 13 (REGION_PARTITIONED): deploy.yaml partition name
    /// under the machine named in `machine`. Populated together with
    /// `machine` by the per-partition liveliness subscriber when it
    /// observes a DELETE on `sce/live/<machine>/<partition>`.
    std::optional<std::string> partition;

    /// Row 18 of the catalog (CAUSAL_VIEW_MISMATCH): the epoch the envelope on
    /// a causal route was tagged with.
    std::optional<std::uint64_t> epoch;

    /// Row 18 of the catalog (CAUSAL_VIEW_MISMATCH): the replica identity
    /// that tagged it, as RFC 4122 text; the empty text when the envelope
    /// named none.
    std::optional<std::string> replica;

    /// §mesh-16.7 row 14 exactly as the row names it: the machine the reply
    /// came from, and the request it tried to retire — the correlation key
    /// it carried, as RFC 4122 text. Every site that refuses such a reply
    /// builds the row here, so it reads the same on every transport and
    /// matches the Rust and Kotlin cores byte for byte.
    [[nodiscard]] static CommunicationError replyFromUndeclaredPeer(std::string replier,
                                                                    const std::array<std::uint8_t, 16> &request) {
        CommunicationError err;
        err.reason = ReasonCode::RpcReplyFromUndeclaredPeer;
        err.source = std::move(replier);
        err.invoke_id = SCE::uuid::to_string(request);
        return err;
    }

    /// Row 18 of the catalog exactly as the row names it: the machine the
    /// envelope came from, the epoch it was tagged with and the replica that
    /// tagged it (RFC 4122 text, empty when it named none). Its columns follow
    /// `source` in the order the Rust core writes them
    /// (backends/rust/mesh/src/signal.rs), so a document cannot tell which
    /// core refused the envelope.
    [[nodiscard]] static CommunicationError causalViewMismatch(std::string sender, std::uint64_t tagged_epoch,
                                                               std::string tagged_by) {
        CommunicationError err;
        err.reason = ReasonCode::CausalViewMismatch;
        err.source = std::move(sender);
        err.epoch = tagged_epoch;
        err.replica = std::move(tagged_by);
        return err;
    }

    /// Render to canonical JSON bytes for `MeshEnvelope::data`.
    ///
    /// Uses `nlohmann::ordered_json` so the wire field order matches
    /// the source order of the assignments below — errorName, reason,
    /// then any populated optional in declaration order. Optional
    /// fields whose `std::optional` is empty are skipped entirely;
    /// they are not emitted as JSON `null`, matching §mesh-10.7.1's
    /// "absent or null" wording and keeping the payload small on the
    /// happy path.
    [[nodiscard]] std::vector<std::uint8_t> toJsonBytes() const {
        nlohmann::ordered_json j;
        j["errorName"] = "communication";
        j["reason"] = reasonCodeString(reason);
        if (detail) {
            j["detail"] = *detail;
        }
        if (source) {
            j["source"] = *source;
        }
        if (envelope_id) {
            j["envelope_id"] = SCE::uuid::to_string(*envelope_id);
        }
        if (invoke_id) {
            j["invoke_id"] = *invoke_id;
        }
        if (target) {
            j["target"] = *target;
        }
        if (last_seen_ms_ago) {
            j["last_seen_ms_ago"] = *last_seen_ms_ago;
        }
        if (transport) {
            j["transport"] = *transport;
        }
        if (transport_error) {
            j["transport_error"] = *transport_error;
        }
        if (transport_status) {
            j["transport_status"] = *transport_status;
        }
        if (attempts) {
            j["attempts"] = *attempts;
        }
        if (codec) {
            j["codec"] = *codec;
        }
        if (position) {
            j["position"] = *position;
        }
        if (queue_depth) {
            j["queue_depth"] = *queue_depth;
        }
        if (window_size) {
            j["window_size"] = *window_size;
        }
        if (age_ms) {
            j["age_ms"] = *age_ms;
        }
        if (max_age_ms) {
            j["max_age_ms"] = *max_age_ms;
        }
        if (deadline_ms) {
            j["deadline_ms"] = *deadline_ms;
        }
        if (missed_count) {
            j["missed_count"] = *missed_count;
        }
        if (lost_seq_lo) {
            j["lost_seq_lo"] = *lost_seq_lo;
        }
        if (lost_seq_hi) {
            j["lost_seq_hi"] = *lost_seq_hi;
        }
        if (parallel_id) {
            j["parallel_id"] = *parallel_id;
        }
        if (missing_regions) {
            j["missing_regions"] = *missing_regions;
        }
        if (timeout_ms) {
            j["timeout_ms"] = *timeout_ms;
        }
        if (machine) {
            j["machine"] = *machine;
        }
        if (partition) {
            j["partition"] = *partition;
        }
        if (epoch) {
            j["epoch"] = *epoch;
        }
        if (replica) {
            j["replica"] = *replica;
        }
        const std::string out = j.dump();
        return std::vector<std::uint8_t>(out.begin(), out.end());
    }
};

}  // namespace SCE::Mesh

#endif  // SCE_CPP_MESH_COMMUNICATION_ERROR_H
