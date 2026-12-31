// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// SCE-VERIFIES: mesh-10.6.3 mesh-10.9 mesh-7.5
//

#include "mesh/MeshEnvelopeCodec.h"
#include "mesh/CausalLayer.h"
#include "mesh/MeshEnvelope.h"

#include <gtest/gtest.h>

#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <optional>
#include <string>
#include <vector>

using SCE::Mesh::MeshEnvelope;
using SCE::Mesh::PatternKind;
using SCE::Mesh::PayloadCodec;
using SCE::Mesh::RpcStatus;

namespace {

constexpr std::array<uint8_t, 16> kSampleId = {
    0x01, 0x82, 0xb1, 0x4d, 0xa3, 0x5c, 0x70, 0x12, 0xb4, 0xde, 0xf0, 0x42, 0x9a, 0x88, 0x77, 0x66,
};

constexpr std::array<uint8_t, 16> kSampleCorrelation = {
    0xff, 0xee, 0xdd, 0xcc, 0xbb, 0xaa, 0x70, 0x01, 0x90, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08,
};

constexpr std::array<uint8_t, 16> kSampleRoutingId = {
    0x01, 0x92, 0x3c, 0x4a, 0x5b, 0x6c, 0x70, 0x33, 0x80, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77,
};

MeshEnvelope minimalEnvelope() {
    MeshEnvelope env{};
    env.id = kSampleId;
    env.source = "ecu_brake";
    env.type = "brake.activate";
    env.pattern = PatternKind::FireForget;
    env.datacontenttype = PayloadCodec::Json;
    env.data = {'{', '"', 'v', '"', ':', '4', '2', '}'};
    return env;
}

MeshEnvelope fullEnvelope() {
    MeshEnvelope env = minimalEnvelope();
    env.pattern = PatternKind::RpcReply;
    env.subject = "service.compute_force";
    env.correlation_id = kSampleCorrelation;
    env.reply_to = "#brake_service";
    env.invoke_id = kSampleCorrelation;
    env.rpc_status = RpcStatus::DeadlineExceeded;
    env.rpc_error_message = "remote took too long";
    env.deadline_unix_ms = 1'713'000'000'000ULL;
    env.sequence_no = 42ULL;
    env.routing_id = kSampleRoutingId;
    return env;
}

}  // namespace

// ── Round-trip tests ────────────────────────────────────────────────────

TEST(MeshEnvelopeCodecTest, MinimalRoundTrip) {
    auto env = minimalEnvelope();
    auto bytes = SCE::Mesh::encodeEnvelope(env);
    ASSERT_FALSE(bytes.empty());

    MeshEnvelope decoded;
    ASSERT_TRUE(SCE::Mesh::decodeEnvelope(bytes.data(), bytes.size(), decoded));
    EXPECT_EQ(env, decoded);
}

TEST(MeshEnvelopeCodecTest, FullRoundTrip) {
    auto env = fullEnvelope();
    auto bytes = SCE::Mesh::encodeEnvelope(env);
    ASSERT_FALSE(bytes.empty());

    MeshEnvelope decoded;
    ASSERT_TRUE(SCE::Mesh::decodeEnvelope(bytes.data(), bytes.size(), decoded));
    EXPECT_EQ(env, decoded);
    EXPECT_TRUE(decoded.subject.has_value());
    EXPECT_TRUE(decoded.correlation_id.has_value());
    EXPECT_TRUE(decoded.rpc_status.has_value());
    EXPECT_EQ(*decoded.rpc_status, RpcStatus::DeadlineExceeded);
}

TEST(MeshEnvelopeCodecTest, EmptyDataRoundTrip) {
    auto env = minimalEnvelope();
    env.datacontenttype = PayloadCodec::None;
    env.data.clear();
    auto bytes = SCE::Mesh::encodeEnvelope(env);
    ASSERT_FALSE(bytes.empty());

    MeshEnvelope decoded;
    ASSERT_TRUE(SCE::Mesh::decodeEnvelope(bytes.data(), bytes.size(), decoded));
    EXPECT_TRUE(decoded.data.empty());
    EXPECT_EQ(env, decoded);
}

TEST(MeshEnvelopeCodecTest, OptionalsAbsentStayAbsent) {
    auto env = minimalEnvelope();
    auto bytes = SCE::Mesh::encodeEnvelope(env);

    MeshEnvelope decoded;
    ASSERT_TRUE(SCE::Mesh::decodeEnvelope(bytes.data(), bytes.size(), decoded));
    EXPECT_FALSE(decoded.subject);
    EXPECT_FALSE(decoded.correlation_id);
    EXPECT_FALSE(decoded.reply_to);
    EXPECT_FALSE(decoded.invoke_id);
    EXPECT_FALSE(decoded.rpc_status);
    EXPECT_FALSE(decoded.rpc_error_message);
    EXPECT_FALSE(decoded.deadline_unix_ms);
    EXPECT_FALSE(decoded.sequence_no);
    EXPECT_FALSE(decoded.routing_id);
    EXPECT_FALSE(decoded.parallel_id);
    EXPECT_FALSE(decoded.region_id);
}

TEST(MeshEnvelopeCodecTest, EmptyTextStringRoundTrip) {
    auto env = minimalEnvelope();
    env.source = "";
    env.subject = std::string("");
    auto bytes = SCE::Mesh::encodeEnvelope(env);
    ASSERT_FALSE(bytes.empty());

    MeshEnvelope decoded;
    ASSERT_TRUE(SCE::Mesh::decodeEnvelope(bytes.data(), bytes.size(), decoded));
    EXPECT_EQ(decoded.source, "");
    EXPECT_TRUE(decoded.subject.has_value());
    EXPECT_EQ(*decoded.subject, "");
    EXPECT_EQ(env, decoded);
}

TEST(MeshEnvelopeCodecTest, LargePayloadRoundTrip) {
    // Forces the encoder past its 256-byte stack buffer into the heap pass.
    auto env = minimalEnvelope();
    env.data.assign(4096, 0xAB);
    auto bytes = SCE::Mesh::encodeEnvelope(env);
    ASSERT_FALSE(bytes.empty());

    MeshEnvelope decoded;
    ASSERT_TRUE(SCE::Mesh::decodeEnvelope(bytes.data(), bytes.size(), decoded));
    EXPECT_EQ(decoded.data.size(), 4096u);
    EXPECT_EQ(env, decoded);
}

// ── Forward-compatibility ───────────────────────────────────────────────

TEST(MeshEnvelopeCodecTest, UnknownIntegerKeySkipped) {
    // Hand-craft a CBOR map that contains all required keys plus an unknown
    // key (99) carrying a text string. A correctly forward-compatible
    // decoder skips the unknown entry and decodes the rest.
    //
    // CBOR map of 7 entries (a7) =
    //   0:bytes16 1:"a" 2:"b" 3:1(uint) 4:1(uint) 5:bytes(0) 99:"future"
    //
    // Wire bytes built explicitly so the test would catch a regression in
    // the codec's skip of an unknown entry.
    std::vector<uint8_t> wire;
    wire.push_back(0xA7);  // map(7)

    // 0: id (bytes16)
    wire.push_back(0x00);  // key 0
    wire.push_back(0x50);  // bytes(16)
    for (auto b : kSampleId) {
        wire.push_back(b);
    }

    // 1: source = "a"
    wire.push_back(0x01);
    wire.push_back(0x61);
    wire.push_back('a');

    // 2: type = "b"
    wire.push_back(0x02);
    wire.push_back(0x61);
    wire.push_back('b');

    // 3: pattern = 1 (FireForget)
    wire.push_back(0x03);
    wire.push_back(0x01);

    // 4: datacontenttype = 0 (None)
    wire.push_back(0x04);
    wire.push_back(0x00);

    // 5: data = empty bytes
    wire.push_back(0x05);
    wire.push_back(0x40);  // bytes(0)

    // 99: unknown key with text string "future" (6 bytes)
    wire.push_back(0x18);
    wire.push_back(99);  // uint(99) — single byte form
    wire.push_back(0x66);
    wire.push_back('f');
    wire.push_back('u');
    wire.push_back('t');
    wire.push_back('u');
    wire.push_back('r');
    wire.push_back('e');

    MeshEnvelope decoded;
    ASSERT_TRUE(SCE::Mesh::decodeEnvelope(wire.data(), wire.size(), decoded));
    EXPECT_EQ(decoded.source, "a");
    EXPECT_EQ(decoded.type, "b");
    EXPECT_EQ(decoded.pattern, PatternKind::FireForget);
    EXPECT_TRUE(decoded.data.empty());
}

// ── Negative cases ──────────────────────────────────────────────────────

TEST(MeshEnvelopeCodecTest, MissingRequiredKeyFails) {
    // Map of 5 entries: drop the required 'data' field (key 5).
    std::vector<uint8_t> wire;
    wire.push_back(0xA5);  // map(5)

    wire.push_back(0x00);
    wire.push_back(0x50);
    for (auto b : kSampleId) {
        wire.push_back(b);
    }

    wire.push_back(0x01);
    wire.push_back(0x61);
    wire.push_back('a');
    wire.push_back(0x02);
    wire.push_back(0x61);
    wire.push_back('b');
    wire.push_back(0x03);
    wire.push_back(0x01);
    wire.push_back(0x04);
    wire.push_back(0x00);

    MeshEnvelope decoded;
    EXPECT_FALSE(SCE::Mesh::decodeEnvelope(wire.data(), wire.size(), decoded));
}

TEST(MeshEnvelopeCodecTest, EmptyInputFails) {
    MeshEnvelope decoded;
    EXPECT_FALSE(SCE::Mesh::decodeEnvelope(nullptr, 0, decoded));

    uint8_t dummy = 0;
    EXPECT_FALSE(SCE::Mesh::decodeEnvelope(&dummy, 0, decoded));
}

TEST(MeshEnvelopeCodecTest, NonMapInputFails) {
    // CBOR uint(42) at root — well-formed but not a map.
    uint8_t wire[] = {0x18, 0x2A};
    MeshEnvelope decoded;
    EXPECT_FALSE(SCE::Mesh::decodeEnvelope(wire, sizeof(wire), decoded));
}

TEST(MeshEnvelopeCodecTest, CorruptBytesFail) {
    // Map header claims 3 entries but stream ends mid-key.
    uint8_t wire[] = {0xA3, 0x00};
    MeshEnvelope decoded;
    EXPECT_FALSE(SCE::Mesh::decodeEnvelope(wire, sizeof(wire), decoded));
}

TEST(MeshEnvelopeCodecTest, InvalidPatternKindRejected) {
    // pattern=99 is out of the 1-9 valid range.
    std::vector<uint8_t> wire;
    wire.push_back(0xA6);
    // key 0: id
    wire.push_back(0x00);
    wire.push_back(0x50);
    for (auto b : kSampleId) {
        wire.push_back(b);
    }
    // key 1: source
    wire.push_back(0x01);
    wire.push_back(0x61);
    wire.push_back('x');
    // key 2: type
    wire.push_back(0x02);
    wire.push_back(0x61);
    wire.push_back('y');
    // key 3: pattern = 99 (INVALID)
    wire.push_back(0x03);
    wire.push_back(0x18);
    wire.push_back(99);
    // key 4: datacontenttype = 0
    wire.push_back(0x04);
    wire.push_back(0x00);
    // key 5: data = empty
    wire.push_back(0x05);
    wire.push_back(0x40);

    MeshEnvelope decoded;
    EXPECT_FALSE(SCE::Mesh::decodeEnvelope(wire.data(), wire.size(), decoded));
}

TEST(MeshEnvelopeCodecTest, InvalidPayloadCodecRejected) {
    std::vector<uint8_t> wire;
    wire.push_back(0xA6);
    wire.push_back(0x00);
    wire.push_back(0x50);
    for (auto b : kSampleId) {
        wire.push_back(b);
    }
    wire.push_back(0x01);
    wire.push_back(0x61);
    wire.push_back('x');
    wire.push_back(0x02);
    wire.push_back(0x61);
    wire.push_back('y');
    wire.push_back(0x03);
    wire.push_back(0x01);  // FireForget
    // key 4: datacontenttype = 55 (INVALID)
    wire.push_back(0x04);
    wire.push_back(0x18);
    wire.push_back(55);
    wire.push_back(0x05);
    wire.push_back(0x40);

    MeshEnvelope decoded;
    EXPECT_FALSE(SCE::Mesh::decodeEnvelope(wire.data(), wire.size(), decoded));
}

TEST(MeshEnvelopeCodecTest, InvalidRpcStatusRejected) {
    // RpcStatus has gaps (e.g. 2 is not defined). Inject rpc_status=2.
    auto env = minimalEnvelope();
    auto bytes = SCE::Mesh::encodeEnvelope(env);
    // Build a map with rpc_status=2 appended.
    std::vector<uint8_t> wire;
    wire.push_back(0xA7);  // map(7) = 6 required + 1 optional
    // Copy body from minimal (skip the 0xA6 header byte).
    wire.insert(wire.end(), bytes.begin() + 1, bytes.end());
    // key 10: rpc_status = 2 (INVALID — no such code)
    wire.push_back(0x0A);
    wire.push_back(0x02);

    MeshEnvelope decoded;
    EXPECT_FALSE(SCE::Mesh::decodeEnvelope(wire.data(), wire.size(), decoded));
}

// ── Wire-stability ──────────────────────────────────────────────────────
//
// Pinning the leading byte of a known minimal envelope ensures we did not
// silently drift to e.g. an indefinite-length map, which would still
// round-trip but break the canonical-CBOR contract.

TEST(MeshEnvelopeCodecTest, MinimalEnvelopeUsesDefiniteMap) {
    auto bytes = SCE::Mesh::encodeEnvelope(minimalEnvelope());
    ASSERT_FALSE(bytes.empty());
    // Major type 5 (map) + 6 entries — required-fields-only envelope.
    EXPECT_EQ(bytes[0], 0xA6);
}

TEST(MeshEnvelopeCodecTest, FullEnvelopeMapHeaderEntries) {
    auto bytes = SCE::Mesh::encodeEnvelope(fullEnvelope());
    ASSERT_FALSE(bytes.empty());
    // 6 required + 9 optionals = 15 entries (single-byte map header form).
    EXPECT_EQ(bytes[0], 0xAF);
}

TEST(MeshEnvelopeCodecTest, SequenceNoRoundTrip) {
    // §10.6.3 — sequence_no is an optional uint64 on CBOR key 14. Round-trip
    // covers the stamped case; OptionalsAbsentStayAbsent covers the absent
    // case for the default-ordered route.
    auto env = minimalEnvelope();
    env.sequence_no = 123456789ULL;

    auto bytes = SCE::Mesh::encodeEnvelope(env);
    ASSERT_FALSE(bytes.empty());

    MeshEnvelope decoded;
    ASSERT_TRUE(SCE::Mesh::decodeEnvelope(bytes.data(), bytes.size(), decoded));
    ASSERT_TRUE(decoded.sequence_no.has_value());
    EXPECT_EQ(*decoded.sequence_no, 123456789ULL);
    EXPECT_EQ(env, decoded);
}

TEST(MeshEnvelopeCodecTest, Wire21TypedFieldsRoundTripBothSet) {
    // §16.5 wire-21 envelope: non-root partition populates BOTH
    // parallel_id (key 16) and region_id (key 17). Root partition
    // dispatches on these typed fields — no string concat / split.
    auto env = minimalEnvelope();
    env.pattern = PatternKind::ParallelRegionDone;
    env.parallel_id = "root";
    env.region_id = "left";

    auto bytes = SCE::Mesh::encodeEnvelope(env);
    ASSERT_FALSE(bytes.empty());

    MeshEnvelope decoded;
    ASSERT_TRUE(SCE::Mesh::decodeEnvelope(bytes.data(), bytes.size(), decoded));
    ASSERT_TRUE(decoded.parallel_id.has_value());
    ASSERT_TRUE(decoded.region_id.has_value());
    EXPECT_EQ(*decoded.parallel_id, "root");
    EXPECT_EQ(*decoded.region_id, "left");
    EXPECT_EQ(env, decoded);
}

TEST(MeshEnvelopeCodecTest, Wire21TypedFieldsRoundTripParallelOnly) {
    // Malformed-by-contract but wire-round-trippable: a sender that sets
    // only one side violates §16.5 contract; the codec itself is agnostic,
    // so round-trip preserves the asymmetry. The receiver-side silent-drop
    // is enforced in the generated `onParallelRegionDone` (state_machine.jinja2).
    auto env = minimalEnvelope();
    env.parallel_id = "root";

    auto bytes = SCE::Mesh::encodeEnvelope(env);
    ASSERT_FALSE(bytes.empty());

    MeshEnvelope decoded;
    ASSERT_TRUE(SCE::Mesh::decodeEnvelope(bytes.data(), bytes.size(), decoded));
    ASSERT_TRUE(decoded.parallel_id.has_value());
    EXPECT_EQ(*decoded.parallel_id, "root");
    EXPECT_FALSE(decoded.region_id);
    EXPECT_EQ(env, decoded);
}

TEST(MeshEnvelopeCodecTest, Wire21TypedFieldsRoundTripRegionOnly) {
    auto env = minimalEnvelope();
    env.region_id = "left";

    auto bytes = SCE::Mesh::encodeEnvelope(env);
    ASSERT_FALSE(bytes.empty());

    MeshEnvelope decoded;
    ASSERT_TRUE(SCE::Mesh::decodeEnvelope(bytes.data(), bytes.size(), decoded));
    EXPECT_FALSE(decoded.parallel_id);
    ASSERT_TRUE(decoded.region_id.has_value());
    EXPECT_EQ(*decoded.region_id, "left");
    EXPECT_EQ(env, decoded);
}

TEST(MeshEnvelopeCodecTest, RoutingIdRoundTrip) {
    // §10.9 — routing_id is an optional 16-byte UUID v7 on CBOR key 15.
    // Stamped on outbound envelopes by each TransportRouter to discriminate
    // session identity from the stable document-level `source` (machine_name);
    // self-filter and future per-session keying consume this axis.
    auto env = minimalEnvelope();
    env.routing_id = kSampleRoutingId;

    auto bytes = SCE::Mesh::encodeEnvelope(env);
    ASSERT_FALSE(bytes.empty());

    MeshEnvelope decoded;
    ASSERT_TRUE(SCE::Mesh::decodeEnvelope(bytes.data(), bytes.size(), decoded));
    ASSERT_TRUE(decoded.routing_id.has_value());
    EXPECT_EQ(*decoded.routing_id, kSampleRoutingId);
    EXPECT_EQ(env, decoded);
}

TEST(MeshEnvelopeCodecTest, GoldenBytesForFixedEnvelope) {
    // A fully-deterministic envelope and the exact CBOR bytes it must
    // produce. Any change to the wire format — encoder bug, key reorder,
    // a change to the generated codec or its CBOR items — flips at least
    // one byte and fails this test.
    //
    // Envelope: id=kSampleId, source="ecu", type="evt", FireForget+Json,
    //           data={0xAA,0xBB}, no optionals.
    MeshEnvelope env{};
    env.id = kSampleId;
    env.source = "ecu";
    env.type = "evt";
    env.pattern = PatternKind::FireForget;
    env.datacontenttype = PayloadCodec::Json;
    env.data = {0xAA, 0xBB};

    const std::vector<uint8_t> expected = {
        0xA6,        // map(6)
        0x00, 0x50,  // key 0, bstr(16)
        0x01, 0x82, 0xb1, 0x4d, 0xa3, 0x5c, 0x70, 0x12, 0xb4, 0xde, 0xf0, 0x42, 0x9a, 0x88, 0x77, 0x66,  // kSampleId
        0x01, 0x63, 'e',  'c',  'u',  // key 1, tstr(3) "ecu"
        0x02, 0x63, 'e',  'v',  't',  // key 2, tstr(3) "evt"
        0x03, 0x01,                   // key 3, uint(1) FireForget
        0x04, 0x01,                   // key 4, uint(1) Json
        0x05, 0x42, 0xAA, 0xBB,       // key 5, bstr(2) {AA,BB}
    };

    auto bytes = SCE::Mesh::encodeEnvelope(env);
    EXPECT_EQ(bytes, expected);
}

TEST(MeshEnvelopeCodecTest, InvokeStartRoundTrip) {
    // SCE_MESH.md §9.6.2 wire 14 (`InvokeStart`, Parent→Child): carries
    // `invoke_id` (correlation UUID reused for the entire child-session
    // lifecycle), `type` (SCXML invoke type URI, e.g. "scxml"), and `data`
    // (opaque CBOR map of {src, params, content, namelist, autoforward}
    // encoded by the parent's sender). The pattern enum value must
    // round-trip as 14.
    MeshEnvelope env = minimalEnvelope();
    env.pattern = PatternKind::InvokeStart;
    env.type = "scxml";
    env.invoke_id = kSampleCorrelation;
    env.data = {0x00, 0x01, 0x02, 0x03};  // opaque inner-CBOR stand-in

    auto bytes = SCE::Mesh::encodeEnvelope(env);
    ASSERT_FALSE(bytes.empty());

    MeshEnvelope decoded;
    ASSERT_TRUE(SCE::Mesh::decodeEnvelope(bytes.data(), bytes.size(), decoded));
    EXPECT_EQ(decoded.pattern, PatternKind::InvokeStart);
    EXPECT_EQ(static_cast<uint16_t>(decoded.pattern), 14u);
    ASSERT_TRUE(decoded.invoke_id.has_value());
    EXPECT_EQ(*decoded.invoke_id, kSampleCorrelation);
    EXPECT_EQ(decoded.type, "scxml");
    EXPECT_EQ(env, decoded);
}

TEST(MeshEnvelopeCodecTest, InvokeErrorReplyFromWorkerShapeEncodes) {
    // Mirrors the exact envelope shape the TransportRouter's
    // pumpScxmlInvokeRequests lambda constructs when answering a wire-14
    // InvokeStart with a wire-20 InvokeError(SESSION_F_NOT_IMPLEMENTED).
    // A prior debugging round found encodeEnvelope returning an empty
    // buffer for this exact shape — guarding against regression.
    MeshEnvelope env{};
    env.id = kSampleId;
    env.source = "worker_session_f_wired";
    env.type = "error.invoke";
    env.pattern = PatternKind::InvokeError;
    env.invoke_id = kSampleCorrelation;
    env.subject = "waiting.140000000000000.remote_inv";
    env.correlation_id = kSampleCorrelation;
    env.rpc_status = RpcStatus::Unimplemented;
    env.rpc_error_message = std::string("scxml invoke from 'parent_session_f_wired' to 'worker_session_f_wired': "
                                        "SESSION_F_NOT_IMPLEMENTED per SCE_MESH.md §9.6/§10.7.1 — remote "
                                        "<invoke type=\"scxml\"> runtime (wire patterns 14-20) is not yet implemented");
    env.routing_id = kSampleRoutingId;

    auto bytes = SCE::Mesh::encodeEnvelope(env);
    ASSERT_FALSE(bytes.empty()) << "InvokeError reply envelope failed to encode";

    MeshEnvelope decoded;
    ASSERT_TRUE(SCE::Mesh::decodeEnvelope(bytes.data(), bytes.size(), decoded));
    EXPECT_EQ(decoded.pattern, PatternKind::InvokeError);
    EXPECT_EQ(*decoded.rpc_status, RpcStatus::Unimplemented);
    EXPECT_EQ(decoded.rpc_error_message->substr(0, 36), "scxml invoke from 'parent_session_f_");
}

TEST(MeshEnvelopeCodecTest, InvokeErrorRoundTrip) {
    // SCE_MESH.md §9.6.2 wire 20 (`InvokeError`, bidirectional): carries
    // `invoke_id` for correlation, `rpc_status` (Unimplemented = 12 for the
    // §9.6 line 1396 `SESSION_F_NOT_IMPLEMENTED` round-trip), and
    // `rpc_error_message` carrying the reason text that the receiving
    // parent's MeshDispatch translates into a local `error.execution`
    // raise. The pattern enum value must round-trip as 20.
    MeshEnvelope env = minimalEnvelope();
    env.pattern = PatternKind::InvokeError;
    env.type = "error.invoke";
    env.invoke_id = kSampleCorrelation;
    env.rpc_status = RpcStatus::Unimplemented;
    env.rpc_error_message = "SESSION_F_NOT_IMPLEMENTED";
    env.data.clear();
    env.datacontenttype = PayloadCodec::None;

    auto bytes = SCE::Mesh::encodeEnvelope(env);
    ASSERT_FALSE(bytes.empty());

    MeshEnvelope decoded;
    ASSERT_TRUE(SCE::Mesh::decodeEnvelope(bytes.data(), bytes.size(), decoded));
    EXPECT_EQ(decoded.pattern, PatternKind::InvokeError);
    EXPECT_EQ(static_cast<uint16_t>(decoded.pattern), 20u);
    ASSERT_TRUE(decoded.invoke_id.has_value());
    EXPECT_EQ(*decoded.invoke_id, kSampleCorrelation);
    ASSERT_TRUE(decoded.rpc_status.has_value());
    EXPECT_EQ(*decoded.rpc_status, RpcStatus::Unimplemented);
    ASSERT_TRUE(decoded.rpc_error_message.has_value());
    EXPECT_EQ(*decoded.rpc_error_message, "SESSION_F_NOT_IMPLEMENTED");
    EXPECT_EQ(env, decoded);
}

// ── An instance of an open machine (docs/adr/0113, D1; docs/adr/0181) ──

namespace {

/// The envelope the Rust codec's test of key 21 writes
/// (backends/rust/forge-conformance/tests/forge_cbor_codec.rs,
/// `an_instance_is_key_21_of_the_mesh_envelope_and_absent_from_every_other`):
/// id 00..0f, source "phone", type "evt", the default pattern and payload
/// codec, no payload.
MeshEnvelope phoneEnvelope() {
    MeshEnvelope env{};
    for (std::size_t i = 0; i < env.id.size(); ++i) {
        env.id[i] = static_cast<uint8_t>(i);
    }
    env.source = "phone";
    env.type = "evt";
    env.pattern = PatternKind::FireForget;
    env.datacontenttype = PayloadCodec::None;
    return env;
}

/// The bytes the Rust codec writes for phoneEnvelope() with no instance: the
/// six required entries alone.
std::vector<uint8_t> phoneBytes() {
    std::vector<uint8_t> wire = {0xA6, 0x00, 0x50};
    for (uint8_t i = 0; i < 16; ++i) {
        wire.push_back(i);
    }
    for (const uint8_t byte :
         {uint8_t{0x01}, uint8_t{0x65}, uint8_t{'p'}, uint8_t{'h'}, uint8_t{'o'}, uint8_t{'n'}, uint8_t{'e'},
          uint8_t{0x02}, uint8_t{0x63}, uint8_t{'e'}, uint8_t{'v'}, uint8_t{'t'}, uint8_t{0x03}, uint8_t{0x01},
          uint8_t{0x04}, uint8_t{0x00}, uint8_t{0x05}, uint8_t{0x40}}) {
        wire.push_back(byte);
    }
    return wire;
}

/// The same bytes with `instance` as key 21 after every other entry, as the
/// Rust codec writes them.
std::vector<uint8_t> phoneBytesOf(const std::string &instance) {
    std::vector<uint8_t> wire = phoneBytes();
    wire[0] = 0xA7;
    wire.push_back(0x15);
    if (instance.size() <= 23) {
        wire.push_back(static_cast<uint8_t>(0x60 | instance.size()));
    } else {
        wire.push_back(0x78);
        wire.push_back(static_cast<uint8_t>(instance.size()));
    }
    wire.insert(wire.end(), instance.begin(), instance.end());
    return wire;
}

}  // namespace

TEST(MeshEnvelopeCodecTest, AnEnvelopeOfNoInstanceIsTheBytesItWasBefore) {
    // Every envelope of a machine that is not open writes no key 21, and
    // reads back with no instance. Red if an absent instance is written.
    const MeshEnvelope env = phoneEnvelope();
    const auto bytes = SCE::Mesh::encodeEnvelope(env);
    EXPECT_EQ(bytes, phoneBytes());
    MeshEnvelope decoded;
    ASSERT_TRUE(SCE::Mesh::decodeEnvelope(bytes.data(), bytes.size(), decoded));
    EXPECT_FALSE(decoded.instance.has_value());
    EXPECT_EQ(env, decoded);
}

TEST(MeshEnvelopeCodecTest, AnInstanceIsKey21AsARustInstanceWritesIt) {
    // The bytes the Rust codec's test holds its encoder to, for the same
    // instances: written here byte for byte, and read back with the instance.
    // Red if the C++ codec drops the instance on either half, numbers the key
    // otherwise, or writes it elsewhere than after every other entry.
    const std::array<std::string, 3> instances = {std::string("a"), std::string("Z-9_.b"), std::string(64, 'x')};
    for (const auto &instance : instances) {
        SCOPED_TRACE(instance);
        MeshEnvelope env = phoneEnvelope();
        env.instance = instance;
        const auto expected = phoneBytesOf(instance);
        EXPECT_EQ(SCE::Mesh::encodeEnvelope(env), expected);
        MeshEnvelope decoded;
        ASSERT_TRUE(SCE::Mesh::decodeEnvelope(expected.data(), expected.size(), decoded));
        ASSERT_TRUE(decoded.instance.has_value());
        EXPECT_EQ(*decoded.instance, instance);
        EXPECT_EQ(env, decoded);
    }
}

TEST(MeshEnvelopeCodecTest, AnInstancePastItsBoundIsNoEnvelope) {
    // The bound is the wire's, 64 bytes: an envelope that names a longer
    // instance is not written, and one read is no envelope. Red if the bound
    // is not held on either half.
    MeshEnvelope env = phoneEnvelope();
    env.instance = std::string(65, 'x');
    EXPECT_TRUE(SCE::Mesh::encodeEnvelope(env).empty());
    const auto past = phoneBytesOf(std::string(65, 'x'));
    MeshEnvelope refused;
    EXPECT_FALSE(SCE::Mesh::decodeEnvelope(past.data(), past.size(), refused));
}

// ── Whom the sender quotes (docs/adr/0194, the amendment of 2026-12-27) ──

TEST(MeshEnvelopeCodecTest, AQuoteIsKeys23And24AsARustGateWritesIt) {
    // The subject and its issuer after every other entry, as the Rust codec's
    // test of the two keys writes them
    // (backends/rust/forge-conformance/tests/forge_cbor_codec.rs,
    // `a_quote_is_keys_23_and_24_of_the_mesh_envelope_and_absent_from_every_other`),
    // and read back. Red if this core drops a half, or numbers a key otherwise.
    MeshEnvelope env = phoneEnvelope();
    env.quoted_subject = "7";
    env.quoted_issuer = "https://id.example";
    std::vector<uint8_t> expected = phoneBytes();
    expected[0] = 0xA8;
    for (const uint8_t byte :
         {uint8_t{0x17}, uint8_t{0x61}, uint8_t{'7'}, uint8_t{0x18}, uint8_t{0x18}, uint8_t{0x72}}) {
        expected.push_back(byte);
    }
    expected.insert(expected.end(), env.quoted_issuer->begin(), env.quoted_issuer->end());
    EXPECT_EQ(SCE::Mesh::encodeEnvelope(env), expected);
    MeshEnvelope decoded;
    ASSERT_TRUE(SCE::Mesh::decodeEnvelope(expected.data(), expected.size(), decoded));
    EXPECT_EQ(decoded.quoted_subject, env.quoted_subject);
    EXPECT_EQ(decoded.quoted_issuer, env.quoted_issuer);
    EXPECT_EQ(env, decoded);
}

TEST(MeshEnvelopeCodecTest, AQuotePastItsBoundIsNoEnvelope) {
    // 256 bytes of a subject and 1024 of an issuer: an envelope that names a
    // longer one is not written. Red if a bound is not held.
    MeshEnvelope env = phoneEnvelope();
    env.quoted_subject = std::string(256, 'x');
    env.quoted_issuer = std::string(1024, 'x');
    EXPECT_FALSE(SCE::Mesh::encodeEnvelope(env).empty());
    env.quoted_subject = std::string(257, 'x');
    EXPECT_TRUE(SCE::Mesh::encodeEnvelope(env).empty());
    env.quoted_subject = "7";
    env.quoted_issuer = std::string(1025, 'x');
    EXPECT_TRUE(SCE::Mesh::encodeEnvelope(env).empty());
}

// ── A causal route's tag (SCE_MESH.md, section 10.12) ─────────────────

namespace {

/// The `causalVector` the Rust core's golden is written for
/// (backends/rust/mesh/src/causal.rs,
/// `a_tag_is_written_as_keys_19_and_20_and_read_back`): id 07..07, source
/// "list", an empty type, pattern 23, no payload, epoch 0 and one entry.
MeshEnvelope causalVectorEnvelope() {
    MeshEnvelope env{};
    env.id.fill(7);
    env.source = "list";
    env.type = "";
    env.pattern = PatternKind::CausalVector;
    env.datacontenttype = PayloadCodec::None;
    env.causal_epoch = 0;
    SCE::Mesh::CausalEntry entry;
    entry.hi = 1;
    entry.lo = 2;
    entry.seq = 3;
    env.causal_vector = std::vector<SCE::Mesh::CausalEntry>{entry};
    return env;
}

}  // namespace

TEST(MeshEnvelopeCodecTest, CausalTagIsWrittenAsKeys19And20AndReadBack) {
    // The wire. A tag is keys 19 and 20, the highest keys of an envelope with
    // no instance, so it ends the map: the epoch, then an array of one map per
    // entry, its keys as text in RFC 8949 order (`hi`, `lo`, `seq`). The same
    // bytes as the Rust core's golden. Red if this core numbers either key
    // otherwise, writes an entry's fields in another order, or drops the tag
    // on either half of the codec.
    const MeshEnvelope env = causalVectorEnvelope();
    const auto bytes = SCE::Mesh::encodeEnvelope(env);
    ASSERT_FALSE(bytes.empty());
    // Six required entries and the two of the tag.
    EXPECT_EQ(bytes[0], 0xA8);
    const std::vector<uint8_t> tail = {
        0x13, 0x00,                   // key 19, epoch 0
        0x14, 0x81,                   // key 20, an array of one
        0xA3,                         // a map of three
        0x62, 'h',  'i', 0x01,        // "hi": 1
        0x62, 'l',  'o', 0x02,        // "lo": 2
        0x63, 's',  'e', 'q',  0x03,  // "seq": 3
    };
    ASSERT_GE(bytes.size(), tail.size());
    EXPECT_TRUE(std::equal(tail.begin(), tail.end(), bytes.end() - static_cast<std::ptrdiff_t>(tail.size())));

    MeshEnvelope decoded;
    ASSERT_TRUE(SCE::Mesh::decodeEnvelope(bytes.data(), bytes.size(), decoded));
    EXPECT_EQ(decoded.causal_epoch, std::optional<std::uint64_t>(0));
    ASSERT_TRUE(decoded.causal_vector.has_value());
    EXPECT_EQ(*decoded.causal_vector, *env.causal_vector);
    EXPECT_EQ(env, decoded);
}

TEST(MeshEnvelopeCodecTest, CausalPartnerIsWrittenAsKey22AndReadBack) {
    // The wire of the repair partner a vector names (docs/adr/0085, section
    // 3.4): key 22, a byte string of the replica's 16 bytes, after the tag and
    // so last in the map. The same bytes as the Rust core's golden
    // (backends/rust/mesh/src/causal.rs,
    // `a_partner_is_written_as_key_22_and_read_back`). Red if this core numbers
    // the key otherwise, writes the identity in another form, or drops it on
    // either half of the codec.
    MeshEnvelope env = causalVectorEnvelope();
    std::array<uint8_t, 16> partner{};
    partner.fill(0xAB);
    env.causal_partner = partner;
    const auto bytes = SCE::Mesh::encodeEnvelope(env);
    ASSERT_FALSE(bytes.empty());
    // Six required entries, the two of the tag and the partner.
    EXPECT_EQ(bytes[0], 0xA9);
    std::vector<uint8_t> tail(18, 0xAB);
    tail[0] = 0x16;  // key 22
    tail[1] = 0x50;  // a byte string of 16
    ASSERT_GE(bytes.size(), tail.size());
    EXPECT_TRUE(std::equal(tail.begin(), tail.end(), bytes.end() - static_cast<std::ptrdiff_t>(tail.size())));

    MeshEnvelope decoded;
    ASSERT_TRUE(SCE::Mesh::decodeEnvelope(bytes.data(), bytes.size(), decoded));
    EXPECT_EQ(decoded.causal_partner, (std::optional<std::array<uint8_t, 16>>(partner)));
    EXPECT_EQ(env, decoded);
    const auto replica = SCE::Mesh::envelopeCausalPartner(decoded);
    ASSERT_TRUE(replica.has_value());
    EXPECT_EQ(replica->id, partner);
}

TEST(MeshEnvelopeCodecTest, CausalVectorPastItsBoundIsNotWritten) {
    // A vector holds at most 64 entries, one per replica of a view. One past
    // the bound has no generated value, so nothing is written, as every
    // decoder refuses it; it is never cut to the bound. Red if the bound of
    // the list is not held.
    MeshEnvelope env = causalVectorEnvelope();
    env.causal_vector = std::vector<SCE::Mesh::CausalEntry>(65);
    EXPECT_TRUE(SCE::Mesh::encodeEnvelope(env).empty());
    env.causal_vector = std::vector<SCE::Mesh::CausalEntry>(64);
    EXPECT_FALSE(SCE::Mesh::encodeEnvelope(env).empty());
}
