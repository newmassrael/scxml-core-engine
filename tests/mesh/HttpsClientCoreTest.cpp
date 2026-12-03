// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The core of the client of the https binding (docs/adr/0181, D7;
// sce/include/mesh/transports/HttpsClientCore.h) over its inputs and the
// effects each gives: no thread, no clock and no transport, so each case is a
// trace the core is held to step by step. The client it is the core of is held
// to the wire by HttpsClientTest.cpp.

#include "mesh/transports/HttpsClientCore.h"
#include "mesh/MeshEnvelope.h"
#include "mesh/transports/HttpsClient.h"

#include <gtest/gtest.h>

#include <chrono>
#include <cstddef>
#include <cstdint>
#include <optional>
#include <string>
#include <utility>
#include <vector>

namespace {

using namespace std::chrono_literals;
using SCE::Mesh::HttpsExchange;
using SCE::Mesh::HttpsHeader;
using SCE::Mesh::MeshEnvelope;
using SCE::Mesh::ReasonCode;
using SCE::Metrics::ExchangeOutcome;
namespace Https = SCE::Mesh::Https;
using Https::ClientCore;
using Https::CoreSettings;
using Https::Effect;
using Https::Input;
using Https::Lane;
using Https::LinkEvent;
using Https::Task;
using Https::Wait;

constexpr const char *kUrl = "https://cloud.example/sce-mesh/1/edge";
constexpr const char *kEpochA = "0123456789abcdef0123456789abcdef";
constexpr const char *kEpochB = "fedcba9876543210fedcba9876543210";

/// A binding with no authenticator of its own (`mtls`), no retry policy and
/// no signatures.
CoreSettings plain() {
    CoreSettings settings;
    settings.url = kUrl;
    settings.targetUri = kUrl;
    settings.target = "cloud";
    return settings;
}

MeshEnvelope envelope(const std::string &type, std::uint8_t tag) {
    MeshEnvelope env;
    env.id[0] = tag;
    env.id[15] = 0x7a;
    env.source = "cloud";
    env.type = type;
    return env;
}

/// The moment every answer of these cases came at.
std::chrono::system_clock::time_point at() {
    return std::chrono::system_clock::time_point(std::chrono::seconds(1800000000));
}

/// A `200` of the incarnation `epoch` carrying `mail`, the first of it
/// numbered `first`.
HttpsExchange ok(const std::string &epoch, std::uint64_t first, const std::vector<MeshEnvelope> &mail) {
    std::vector<HttpsHeader> headers;
    headers.emplace_back(Https::kEpochHeader, epoch);
    if (mail.empty()) {
        return HttpsExchange::response(200, std::move(headers), {});
    }
    headers.emplace_back(Https::kFirstHeader, std::to_string(first));
    return HttpsExchange::response(200, std::move(headers), Https::encodeBody(mail));
}

/// An answer of `status` with no field and no body.
HttpsExchange bare(std::uint16_t status) {
    return HttpsExchange::response(status, {}, {});
}

bool asks(const Effect &effect, Lane lane, Task::Kind kind) {
    return effect.kind == Effect::Kind::Ask && effect.lane == lane && effect.task.kind == kind;
}

bool tells(const Effect &effect, LinkEvent::Kind kind) {
    return effect.kind == Effect::Kind::Tell && effect.event.kind == kind;
}

bool counts(const Effect &effect, ExchangeOutcome outcome) {
    return effect.kind == Effect::Kind::Count && effect.outcome == outcome;
}

/// Whether `effect` asks `lane` to wait `duration`, spread or not as `kind`
/// says.
bool waits(const Effect &effect, Lane lane, Wait::Kind kind, std::chrono::milliseconds duration) {
    Wait expected;
    expected.kind = kind;
    expected.duration = duration;
    return asks(effect, lane, Task::Kind::Wake) && effect.task.wait == expected;
}

/// The value of the field `name` of the request `effect` asks carried, or
/// "<none>".
std::string field(const Effect &effect, const char *name) {
    return Https::headerValue(effect.task.request.headers, name).value_or("<none>");
}

/// A core of `settings` whose first poll is in flight.
ClientCore polling(CoreSettings settings) {
    ClientCore core(std::move(settings));
    const auto effects = core.step(Input::started());
    EXPECT_EQ(effects.size(), 1u);
    return core;
}

/// Queue each of `mail` and wake the send lane, so that a send carrying them
/// is in flight; the effects of the wake.
std::vector<Effect> sending(ClientCore &core, const std::vector<MeshEnvelope> &mail) {
    for (const auto &env : mail) {
        (void)core.step(Input::transmitted(env));
    }
    return core.step(Input::woken(Lane::Send));
}

TEST(HttpsClientCore, StartingCarriesAHeldPollWithTheMailboxFields) {
    ClientCore core(plain());
    const auto effects = core.step(Input::started());
    ASSERT_EQ(effects.size(), 1u);
    ASSERT_TRUE(asks(effects[0], Lane::Poll, Task::Kind::Carry));
    const auto &request = effects[0].task.request;
    EXPECT_EQ(request.url, kUrl);
    EXPECT_EQ(field(effects[0], "Content-Type"), Https::kContentType);
    EXPECT_EQ(field(effects[0], Https::kAckHeader), "0");
    EXPECT_EQ(field(effects[0], Https::kHoldHeader), "25000");
    EXPECT_EQ(field(effects[0], Https::kEpochHeader), "<none>");
    EXPECT_EQ(field(effects[0], "Authorization"), "<none>");
    EXPECT_TRUE(request.body.empty());
    EXPECT_EQ(request.timeout.count(), (25000ms + Https::kExchangeGrace).count());
    EXPECT_FALSE(core.ready());
}

TEST(HttpsClientCore, AnInputNoLaneWaitsForGivesNothing) {
    ClientCore core(plain());
    EXPECT_TRUE(core.step(Input::answered(Lane::Poll, ok(kEpochA, 0, {}), at())).empty());
    EXPECT_TRUE(core.step(Input::woken(Lane::Send)).empty());
    EXPECT_TRUE(core.step(Input::drew(Lane::Poll, Https::Drawn{})).empty());
    EXPECT_TRUE(core.step(Input::signedWith(Lane::Poll, std::vector<HttpsHeader>{})).empty());
    EXPECT_EQ(core.epoch(), "");
    EXPECT_EQ(core.acknowledged(), 0u);
}

TEST(HttpsClientCore, InstallSendsItsFixedAuthorization) {
    CoreSettings settings = plain();
    settings.authorization = "SCE-Install c2VjcmV0";
    ClientCore core(std::move(settings));
    const auto effects = core.step(Input::started());
    ASSERT_EQ(effects.size(), 1u);
    ASSERT_TRUE(asks(effects[0], Lane::Poll, Task::Kind::Carry));
    EXPECT_EQ(field(effects[0], "Authorization"), "SCE-Install c2VjcmV0");
}

TEST(HttpsClientCore, BearerDrawsItsTokenBeforeEachExchange) {
    CoreSettings settings = plain();
    settings.bearer = true;
    ClientCore core(std::move(settings));
    auto effects = core.step(Input::started());
    ASSERT_EQ(effects.size(), 1u);
    ASSERT_TRUE(asks(effects[0], Lane::Poll, Task::Kind::Draw));
    EXPECT_FALSE(effects[0].task.nonce);

    Https::Drawn drawn;
    drawn.moment = 1800000000;
    drawn.authorization = "Bearer first";
    effects = core.step(Input::drew(Lane::Poll, drawn));
    ASSERT_EQ(effects.size(), 1u);
    ASSERT_TRUE(asks(effects[0], Lane::Poll, Task::Kind::Carry));
    EXPECT_EQ(field(effects[0], "Authorization"), "Bearer first");
    EXPECT_EQ(field(effects[0], Https::Signatures::kNonceHeader), "<none>");

    // The next exchange draws again, so a token the host renewed is used.
    effects = core.step(Input::answered(Lane::Poll, ok(kEpochA, 0, {}), at()));
    ASSERT_EQ(effects.size(), 3u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::Ok));
    EXPECT_TRUE(tells(effects[1], LinkEvent::Kind::Ready));
    ASSERT_TRUE(asks(effects[2], Lane::Poll, Task::Kind::Draw));

    // A host that gives no token now sends the exchange without one.
    effects = core.step(Input::drew(Lane::Poll, Https::Drawn{}));
    ASSERT_EQ(effects.size(), 1u);
    ASSERT_TRUE(asks(effects[0], Lane::Poll, Task::Kind::Carry));
    EXPECT_EQ(field(effects[0], "Authorization"), "<none>");
    EXPECT_EQ(field(effects[0], Https::kEpochHeader), kEpochA);
}

TEST(HttpsClientCore, AClientThatVerifiesDrawsANonceForEachExchange) {
    CoreSettings settings = plain();
    settings.verify = std::vector<Https::Signatures::TrustedKey>{};
    ClientCore core(std::move(settings));
    auto effects = core.step(Input::started());
    ASSERT_EQ(effects.size(), 1u);
    ASSERT_TRUE(asks(effects[0], Lane::Poll, Task::Kind::Draw));
    EXPECT_TRUE(effects[0].task.nonce);

    Https::Drawn drawn;
    drawn.nonce = "bm9uY2U";
    effects = core.step(Input::drew(Lane::Poll, drawn));
    ASSERT_EQ(effects.size(), 1u);
    ASSERT_TRUE(asks(effects[0], Lane::Poll, Task::Kind::Carry));
    EXPECT_EQ(field(effects[0], Https::Signatures::kNonceHeader), "bm9uY2U");
}

TEST(HttpsClientCore, APollWithNoNonceDrawnWaitsTheBackoff) {
    CoreSettings settings = plain();
    settings.verify = std::vector<Https::Signatures::TrustedKey>{};
    ClientCore core(std::move(settings));
    (void)core.step(Input::started());
    const auto effects = core.step(Input::drew(Lane::Poll, std::nullopt));
    ASSERT_EQ(effects.size(), 1u);
    EXPECT_TRUE(waits(effects[0], Lane::Poll, Wait::Kind::For, 250ms));
}

TEST(HttpsClientCore, ATwoHundredTakesTheMailboxInAndPollsAgain) {
    ClientCore core = polling(plain());
    const std::vector<MeshEnvelope> mail{envelope("alpha", 1), envelope("beta", 2)};
    auto effects = core.step(Input::answered(Lane::Poll, ok(kEpochA, 1, mail), at()));
    ASSERT_EQ(effects.size(), 5u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::Ok));
    EXPECT_TRUE(tells(effects[1], LinkEvent::Kind::Ready));
    ASSERT_TRUE(tells(effects[2], LinkEvent::Kind::Receive));
    EXPECT_EQ(effects[2].event.envelope.type, "alpha");
    ASSERT_TRUE(tells(effects[3], LinkEvent::Kind::Receive));
    EXPECT_EQ(effects[3].event.envelope.type, "beta");
    ASSERT_TRUE(asks(effects[4], Lane::Poll, Task::Kind::Carry));
    EXPECT_EQ(field(effects[4], Https::kAckHeader), "2");
    EXPECT_EQ(field(effects[4], Https::kEpochHeader), kEpochA);
    EXPECT_TRUE(core.ready());
    EXPECT_EQ(core.acknowledged(), 2u);
    EXPECT_EQ(core.epoch(), kEpochA);

    // The same mailbox carried again, its response having been lost, is
    // taken in once, and a client already ready is not told so again.
    effects = core.step(Input::answered(Lane::Poll, ok(kEpochA, 1, mail), at()));
    ASSERT_EQ(effects.size(), 2u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::Ok));
    EXPECT_TRUE(asks(effects[1], Lane::Poll, Task::Kind::Carry));
    EXPECT_EQ(core.acknowledged(), 2u);
}

TEST(HttpsClientCore, AFailureAtTheTransportEndsReadinessOnceAndWaitsTheBackoff) {
    ClientCore core = polling(plain());
    auto effects =
        core.step(Input::answered(Lane::Poll, HttpsExchange::failed(HttpsExchange::Failure::Connect, "refused"), at()));
    ASSERT_EQ(effects.size(), 3u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::NoResponse));
    ASSERT_TRUE(tells(effects[1], LinkEvent::Kind::NotReady));
    EXPECT_EQ(effects[1].event.error.reason, ReasonCode::TransportUnavailable);
    EXPECT_EQ(effects[1].event.error.detail.value_or(""), "no response (connect): refused");
    EXPECT_EQ(effects[1].event.error.target.value_or(""), "cloud");
    EXPECT_TRUE(waits(effects[2], Lane::Poll, Wait::Kind::For, 250ms));
    EXPECT_FALSE(core.ready());

    effects = core.step(Input::woken(Lane::Poll));
    ASSERT_EQ(effects.size(), 1u);
    ASSERT_TRUE(asks(effects[0], Lane::Poll, Task::Kind::Carry));

    // The backoff doubles, and a client not ready is not told so again.
    effects = core.step(Input::answered(Lane::Poll, HttpsExchange::failed(HttpsExchange::Failure::Timeout, ""), at()));
    ASSERT_EQ(effects.size(), 2u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::NoResponse));
    EXPECT_TRUE(waits(effects[1], Lane::Poll, Wait::Kind::For, 500ms));
}

TEST(HttpsClientCore, ARefusedNameIsToldOncePerRunAndLeavesReadiness) {
    ClientCore core = polling(plain());
    (void)core.step(Input::answered(Lane::Poll, ok(kEpochA, 0, {}), at()));
    ASSERT_TRUE(core.ready());

    auto effects = core.step(Input::answered(Lane::Poll, bare(401), at()));
    ASSERT_EQ(effects.size(), 3u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::Unauthorized));
    ASSERT_TRUE(tells(effects[1], LinkEvent::Kind::Fault));
    EXPECT_EQ(effects[1].event.error.reason, ReasonCode::Unauthorized);
    EXPECT_EQ(effects[1].event.error.transport_status.value_or(""), "401");
    EXPECT_TRUE(waits(effects[2], Lane::Poll, Wait::Kind::For, 250ms));
    EXPECT_TRUE(core.ready());

    (void)core.step(Input::woken(Lane::Poll));
    effects = core.step(Input::answered(Lane::Poll, bare(401), at()));
    ASSERT_EQ(effects.size(), 2u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::Unauthorized));
    EXPECT_TRUE(waits(effects[1], Lane::Poll, Wait::Kind::For, 500ms));
}

TEST(HttpsClientCore, ANewIncarnationTellsTheRouterItsMailboxRestarted) {
    ClientCore core = polling(plain());
    auto effects = core.step(Input::answered(Lane::Poll, ok(kEpochA, 1, {envelope("alpha", 1)}), at()));
    // The first incarnation the client learns replaces none.
    ASSERT_EQ(effects.size(), 4u);
    EXPECT_TRUE(tells(effects[1], LinkEvent::Kind::Ready));
    EXPECT_TRUE(tells(effects[2], LinkEvent::Kind::Receive));

    effects = core.step(Input::answered(Lane::Poll, ok(kEpochB, 1, {envelope("beta", 2)}), at()));
    ASSERT_EQ(effects.size(), 4u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::Ok));
    EXPECT_TRUE(tells(effects[1], LinkEvent::Kind::Restarted));
    ASSERT_TRUE(tells(effects[2], LinkEvent::Kind::Receive));
    EXPECT_EQ(effects[2].event.envelope.type, "beta");
    ASSERT_TRUE(asks(effects[3], Lane::Poll, Task::Kind::Carry));
    EXPECT_EQ(field(effects[3], Https::kAckHeader), "1");
    EXPECT_EQ(field(effects[3], Https::kEpochHeader), kEpochB);
    EXPECT_EQ(core.epoch(), kEpochB);
    EXPECT_EQ(core.acknowledged(), 1u);
}

TEST(HttpsClientCore, WhatTheRouterQueuesTogetherIsCarriedTogether) {
    ClientCore core = polling(plain());
    const MeshEnvelope one = envelope("one", 1);
    const MeshEnvelope two = envelope("two", 2);
    const MeshEnvelope three = envelope("three", 3);

    // The send lane waits no time, so the router goes on first.
    auto effects = core.step(Input::transmitted(one));
    ASSERT_EQ(effects.size(), 1u);
    EXPECT_TRUE(waits(effects[0], Lane::Send, Wait::Kind::For, 0ms));
    EXPECT_TRUE(core.step(Input::transmitted(two)).empty());
    EXPECT_EQ(core.outboxSize(), 2u);

    effects = core.step(Input::woken(Lane::Send));
    ASSERT_EQ(effects.size(), 1u);
    ASSERT_TRUE(asks(effects[0], Lane::Send, Task::Kind::Carry));
    EXPECT_EQ(effects[0].task.request.body, Https::encodeBody({one, two}));
    EXPECT_EQ(field(effects[0], Https::kHoldHeader), "0");
    EXPECT_EQ(effects[0].task.request.timeout.count(), Https::kExchangeGrace.count());
    EXPECT_EQ(core.outboxSize(), 0u);

    // What is queued while a send is in flight goes with the next one.
    EXPECT_TRUE(core.step(Input::transmitted(three)).empty());
    effects = core.step(Input::answered(Lane::Send, ok(kEpochA, 0, {}), at()));
    ASSERT_EQ(effects.size(), 3u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::Ok));
    EXPECT_TRUE(tells(effects[1], LinkEvent::Kind::Ready));
    ASSERT_TRUE(asks(effects[2], Lane::Send, Task::Kind::Carry));
    EXPECT_EQ(effects[2].task.request.body, Https::encodeBody({three}));

    // An empty outbox leaves the lane idle, and the next envelope wakes it.
    effects = core.step(Input::answered(Lane::Send, ok(kEpochA, 0, {}), at()));
    ASSERT_EQ(effects.size(), 1u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::Ok));
    effects = core.step(Input::transmitted(one));
    ASSERT_EQ(effects.size(), 1u);
    EXPECT_TRUE(waits(effects[0], Lane::Send, Wait::Kind::For, 0ms));
}

TEST(HttpsClientCore, ABodyTooBigIsCarriedAgainInHalves) {
    ClientCore core = polling(plain());
    const std::vector<MeshEnvelope> mail{envelope("e1", 1), envelope("e2", 2), envelope("e3", 3), envelope("e4", 4)};
    auto effects = sending(core, mail);
    ASSERT_EQ(effects.size(), 1u);
    EXPECT_EQ(effects[0].task.request.body, Https::encodeBody(mail));

    effects = core.step(Input::answered(Lane::Send, bare(413), at()));
    ASSERT_EQ(effects.size(), 2u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::PayloadTooLarge));
    ASSERT_TRUE(asks(effects[1], Lane::Send, Task::Kind::Carry));
    EXPECT_EQ(effects[1].task.request.body, Https::encodeBody({mail[0], mail[1]}));
    EXPECT_EQ(core.outboxSize(), 2u);

    effects = core.step(Input::answered(Lane::Send, bare(413), at()));
    ASSERT_EQ(effects.size(), 2u);
    ASSERT_TRUE(asks(effects[1], Lane::Send, Task::Kind::Carry));
    EXPECT_EQ(effects[1].task.request.body, Https::encodeBody({mail[0]}));

    // One envelope too big is not sent, and the next goes on.
    effects = core.step(Input::answered(Lane::Send, bare(413), at()));
    ASSERT_EQ(effects.size(), 3u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::PayloadTooLarge));
    ASSERT_TRUE(tells(effects[1], LinkEvent::Kind::Fault));
    EXPECT_EQ(effects[1].event.error.reason, ReasonCode::SendFailed);
    EXPECT_EQ(effects[1].event.error.transport_error.value_or(""), "HTTP 413");
    EXPECT_TRUE(effects[1].event.error.envelope_id == mail[0].id);
    ASSERT_TRUE(asks(effects[2], Lane::Send, Task::Kind::Carry));
    EXPECT_EQ(effects[2].task.request.body, Https::encodeBody({mail[1]}));

    // A send taken in carries a whole batch again.
    effects = core.step(Input::answered(Lane::Send, ok(kEpochA, 0, {}), at()));
    ASSERT_EQ(effects.size(), 3u);
    ASSERT_TRUE(asks(effects[2], Lane::Send, Task::Kind::Carry));
    EXPECT_EQ(effects[2].task.request.body, Https::encodeBody({mail[2], mail[3]}));
}

TEST(HttpsClientCore, WithoutARetryPolicyAnEnvelopeNotTakenIsToldNotSent) {
    ClientCore core = polling(plain());
    const MeshEnvelope one = envelope("one", 1);
    (void)sending(core, {one});
    const auto effects = core.step(Input::answered(Lane::Send, bare(500), at()));
    ASSERT_EQ(effects.size(), 2u);
    EXPECT_TRUE(counts(effects[0], SCE::Metrics::exchangeOutcomeOf(500)));
    ASSERT_TRUE(tells(effects[1], LinkEvent::Kind::Fault));
    EXPECT_EQ(effects[1].event.error.reason, ReasonCode::SendFailed);
    EXPECT_EQ(effects[1].event.error.transport_error.value_or(""), "HTTP 500");
    EXPECT_TRUE(effects[1].event.error.envelope_id == one.id);
    EXPECT_EQ(core.outboxSize(), 0u);
}

TEST(HttpsClientCore, TheRetryPolicySpreadsItsWaitsAndGivesUpAfterItsLastRetry) {
    CoreSettings settings = plain();
    Https::RetryPolicy policy;
    policy.max_retries = 1;
    policy.initial_backoff = 100ms;
    settings.retry = policy;
    ClientCore core = polling(std::move(settings));

    // A poll that failed waits on the policy's schedule, spread by its jitter.
    auto effects =
        core.step(Input::answered(Lane::Poll, HttpsExchange::failed(HttpsExchange::Failure::Connect, ""), at()));
    ASSERT_EQ(effects.size(), 3u);
    EXPECT_TRUE(waits(effects[2], Lane::Poll, Wait::Kind::Spread, 100ms));

    const MeshEnvelope one = envelope("one", 1);
    (void)sending(core, {one});
    effects = core.step(Input::answered(Lane::Send, bare(500), at()));
    ASSERT_EQ(effects.size(), 2u);
    EXPECT_TRUE(waits(effects[1], Lane::Send, Wait::Kind::Spread, 100ms));
    EXPECT_EQ(core.outboxSize(), 1u);

    effects = core.step(Input::woken(Lane::Send));
    ASSERT_EQ(effects.size(), 1u);
    ASSERT_TRUE(asks(effects[0], Lane::Send, Task::Kind::Carry));
    EXPECT_EQ(effects[0].task.request.body, Https::encodeBody({one}));

    effects = core.step(Input::answered(Lane::Send, bare(500), at()));
    ASSERT_EQ(effects.size(), 2u);
    ASSERT_TRUE(tells(effects[1], LinkEvent::Kind::Fault));
    EXPECT_EQ(effects[1].event.error.reason, ReasonCode::DeliveryExhausted);
    EXPECT_EQ(effects[1].event.error.attempts.value_or(0), 2);
    EXPECT_TRUE(effects[1].event.error.envelope_id == one.id);
    EXPECT_EQ(core.outboxSize(), 0u);
}

TEST(HttpsClientCore, AShedSendWaitsAsLongAsItWasAsked) {
    ClientCore core = polling(plain());
    (void)sending(core, {envelope("one", 1)});
    std::vector<HttpsHeader> headers;
    headers.emplace_back("Retry-After", "3");
    const auto effects =
        core.step(Input::answered(Lane::Send, HttpsExchange::response(429, std::move(headers), {}), at()));
    ASSERT_EQ(effects.size(), 2u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::TooManyRequests));
    EXPECT_TRUE(waits(effects[1], Lane::Send, Wait::Kind::For, 3000ms));
    EXPECT_EQ(core.outboxSize(), 1u);
}

TEST(HttpsClientCore, StoppingEndsBothLanesAndLetsTheOutboxGo) {
    ClientCore core = polling(plain());
    (void)core.step(Input::transmitted(envelope("one", 1)));
    auto effects = core.step(Input::stop());
    ASSERT_EQ(effects.size(), 2u);
    EXPECT_TRUE(asks(effects[0], Lane::Poll, Task::Kind::Stop));
    EXPECT_TRUE(asks(effects[1], Lane::Send, Task::Kind::Stop));
    EXPECT_TRUE(core.stopped());
    EXPECT_EQ(core.outboxSize(), 0u);

    // A stopped core takes nothing more.
    EXPECT_TRUE(core.step(Input::stop()).empty());
    EXPECT_TRUE(core.step(Input::transmitted(envelope("two", 2))).empty());
    EXPECT_EQ(core.outboxSize(), 0u);
    EXPECT_TRUE(core.step(Input::woken(Lane::Send)).empty());
    EXPECT_TRUE(core.step(Input::answered(Lane::Poll, ok(kEpochA, 0, {}), at())).empty());
    EXPECT_TRUE(core.step(Input::started()).empty());
}

// ── The freshness step (docs/adr/0117, D4) ──

/// The cryptography of a client that signs, as far as its core reads it: a
/// body's digest, here 32 zero bytes. The signature is the shell's, and
/// nothing else is asked of it.
class DigestOnly : public SCE::StandardHost::CoseCrypto {
public:
    using Bytes = SCE::StandardHost::Cose::Bytes;

    bool ready() override {
        return true;
    }

    std::optional<Bytes> ed25519PublicKey(const Bytes &) override {
        return std::nullopt;
    }

    std::optional<Bytes> ed25519Sign(const Bytes &, const Bytes &) override {
        return std::nullopt;
    }

    bool ed25519Verify(const Bytes &, const Bytes &, const Bytes &) override {
        return false;
    }

    std::optional<Bytes> aeadSeal(const Bytes &, const Bytes &, const Bytes &, const Bytes &) override {
        return std::nullopt;
    }

    std::optional<Bytes> aeadOpen(const Bytes &, const Bytes &, const Bytes &, const Bytes &) override {
        return std::nullopt;
    }

    std::optional<Bytes> hmacSha256(const Bytes &, const Bytes &) override {
        return std::nullopt;
    }

    std::optional<Bytes> sha256(const Bytes &) override {
        return Bytes(32, 0);
    }

    std::optional<Bytes> random(std::size_t) override {
        return std::nullopt;
    }

    bool sameSecret(const Bytes &a, const Bytes &b) override {
        return a == b;
    }

    void wipe(Bytes &bytes) override {
        bytes.assign(bytes.size(), 0);
    }

    std::optional<std::string> base64Url(const Bytes &) override {
        return std::nullopt;
    }
};

/// A binding under the `key` authenticator: every request is signed, and with
/// it the last value of the freshness step.
CoreSettings signing(DigestOnly &crypto) {
    CoreSettings settings = plain();
    settings.signs = true;
    settings.crypto = &crypto;
    return settings;
}

/// A value of the freshness step made for `step`, its tag of `letter`: two
/// letters, two values of one step.
std::string fresh(std::uint64_t step, char letter = 'A') {
    return std::to_string(step) + "." + std::string(42, letter) + "A";
}

/// A `200` of no mailbox that gives `value`.
HttpsExchange okGiving(const std::string &value) {
    std::vector<HttpsHeader> headers;
    headers.emplace_back(Https::kEpochHeader, kEpochA);
    headers.emplace_back(Https::kFreshHeader, value);
    return HttpsExchange::response(200, std::move(headers), {});
}

/// A refusal for freshness that gives `value`.
HttpsExchange refusalGiving(const std::string &value) {
    std::vector<HttpsHeader> headers;
    headers.emplace_back("WWW-Authenticate", "SCE-Signature error=\"use_fresh\"");
    headers.emplace_back(Https::kFreshHeader, value);
    return HttpsExchange::response(401, std::move(headers), {});
}

/// Draw and sign for the exchange `lane` began, which the core asked to draw
/// for; the effect signing gave, the carry of the signed request.
Effect drawnAndSigned(ClientCore &core, Lane lane) {
    Https::Drawn drawn;
    drawn.nonce = "bm9uY2U";
    drawn.moment = 1800000000;
    const auto sign = core.step(Input::drew(lane, drawn));
    EXPECT_EQ(sign.size(), 1u);
    EXPECT_TRUE(!sign.empty() && asks(sign[0], lane, Task::Kind::Sign));
    std::vector<HttpsHeader> fields;
    fields.emplace_back("Signature", "sce=:AA==:");
    const auto carry = core.step(Input::signedWith(lane, fields));
    EXPECT_EQ(carry.size(), 1u);
    return carry.empty() ? Effect{} : carry[0];
}

TEST(HttpsClientCore, ASigningClientSignsTheLatestValueItWasGiven) {
    DigestOnly crypto;
    ClientCore core(signing(crypto));
    auto effects = core.step(Input::started());
    ASSERT_EQ(effects.size(), 1u);
    ASSERT_TRUE(asks(effects[0], Lane::Poll, Task::Kind::Draw));
    EXPECT_TRUE(effects[0].task.nonce);

    // Before any value was given the request signs none.
    Effect carry = drawnAndSigned(core, Lane::Poll);
    ASSERT_TRUE(asks(carry, Lane::Poll, Task::Kind::Carry));
    EXPECT_EQ(field(carry, Https::kFreshHeader), "<none>");
    EXPECT_EQ(field(carry, Https::Signatures::kNonceHeader), "bm9uY2U");
    EXPECT_NE(field(carry, Https::Signatures::kContentDigestHeader), "<none>");
    EXPECT_EQ(field(carry, "Signature"), "sce=:AA==:");

    effects = core.step(Input::answered(Lane::Poll, okGiving(fresh(5)), at()));
    ASSERT_EQ(effects.size(), 3u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::Ok));
    EXPECT_TRUE(tells(effects[1], LinkEvent::Kind::Ready));
    ASSERT_TRUE(asks(effects[2], Lane::Poll, Task::Kind::Draw));
    carry = drawnAndSigned(core, Lane::Poll);
    EXPECT_EQ(field(carry, Https::kFreshHeader), fresh(5));

    // An answer that arrives late puts back no value a later one replaced.
    effects = core.step(Input::answered(Lane::Poll, okGiving(fresh(4)), at()));
    ASSERT_EQ(effects.size(), 2u);
    carry = drawnAndSigned(core, Lane::Poll);
    EXPECT_EQ(field(carry, Https::kFreshHeader), fresh(5));
}

TEST(HttpsClientCore, ARefusalForFreshnessIsSignedAgainAtOnceWithTheValueItGives) {
    DigestOnly crypto;
    ClientCore core(signing(crypto));
    (void)core.step(Input::started());
    (void)drawnAndSigned(core, Lane::Poll);

    // A value other than the one refused: the lane signs again at once, and
    // the server is told nothing of a name refused.
    auto effects = core.step(Input::answered(Lane::Poll, refusalGiving(fresh(5)), at()));
    ASSERT_EQ(effects.size(), 2u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::Unauthorized));
    ASSERT_TRUE(asks(effects[1], Lane::Poll, Task::Kind::Draw));
    Effect carry = drawnAndSigned(core, Lane::Poll);
    EXPECT_EQ(field(carry, Https::kFreshHeader), fresh(5));

    // The value refused is the one held: the lane waits its backoff.
    effects = core.step(Input::answered(Lane::Poll, refusalGiving(fresh(5)), at()));
    ASSERT_EQ(effects.size(), 2u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::Unauthorized));
    EXPECT_TRUE(waits(effects[1], Lane::Poll, Wait::Kind::For, 250ms));

    // Another value of the same step is the server's present one under a key
    // it drew again: taken, and signed at once.
    effects = core.step(Input::woken(Lane::Poll));
    ASSERT_EQ(effects.size(), 1u);
    (void)drawnAndSigned(core, Lane::Poll);
    effects = core.step(Input::answered(Lane::Poll, refusalGiving(fresh(5, 'B')), at()));
    ASSERT_EQ(effects.size(), 2u);
    ASSERT_TRUE(asks(effects[1], Lane::Poll, Task::Kind::Draw));
    carry = drawnAndSigned(core, Lane::Poll);
    EXPECT_EQ(field(carry, Https::kFreshHeader), fresh(5, 'B'));
}

TEST(HttpsClientCore, WhatARefusalForFreshnessLeftUntakenGoesAgainFirst) {
    DigestOnly crypto;
    ClientCore core(signing(crypto));
    (void)core.step(Input::started());
    const MeshEnvelope one = envelope("one", 1);
    const MeshEnvelope two = envelope("two", 2);
    auto effects = core.step(Input::transmitted(one));
    ASSERT_EQ(effects.size(), 1u);
    effects = core.step(Input::woken(Lane::Send));
    ASSERT_EQ(effects.size(), 1u);
    ASSERT_TRUE(asks(effects[0], Lane::Send, Task::Kind::Draw));
    Effect carry = drawnAndSigned(core, Lane::Send);
    EXPECT_EQ(carry.task.request.body, Https::encodeBody({one}));
    EXPECT_TRUE(core.step(Input::transmitted(two)).empty());

    effects = core.step(Input::answered(Lane::Send, refusalGiving(fresh(7)), at()));
    ASSERT_EQ(effects.size(), 2u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::Unauthorized));
    ASSERT_TRUE(asks(effects[1], Lane::Send, Task::Kind::Draw));
    EXPECT_EQ(core.outboxSize(), 0u);
    carry = drawnAndSigned(core, Lane::Send);
    EXPECT_EQ(carry.task.request.body, Https::encodeBody({one, two}));
    EXPECT_EQ(field(carry, Https::kFreshHeader), fresh(7));
}

TEST(HttpsClientCore, ARefusalThatGivesNoValueOfTheProfileRefusesTheName) {
    DigestOnly crypto;
    ClientCore core(signing(crypto));
    (void)core.step(Input::started());
    (void)drawnAndSigned(core, Lane::Poll);
    std::vector<HttpsHeader> headers;
    headers.emplace_back(Https::kFreshHeader, "5");
    auto effects = core.step(Input::answered(Lane::Poll, HttpsExchange::response(401, std::move(headers), {}), at()));
    ASSERT_EQ(effects.size(), 3u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::Unauthorized));
    ASSERT_TRUE(tells(effects[1], LinkEvent::Kind::Fault));
    EXPECT_EQ(effects[1].event.error.reason, ReasonCode::Unauthorized);
    EXPECT_TRUE(waits(effects[2], Lane::Poll, Wait::Kind::For, 250ms));

    // Nothing was taken: the next request signs no value.
    effects = core.step(Input::woken(Lane::Poll));
    ASSERT_EQ(effects.size(), 1u);
    const Effect carry = drawnAndSigned(core, Lane::Poll);
    EXPECT_EQ(field(carry, Https::kFreshHeader), "<none>");
}

TEST(HttpsClientCore, AClientThatDoesNotSignTakesNoValue) {
    ClientCore core = polling(plain());
    auto effects = core.step(Input::answered(Lane::Poll, okGiving(fresh(5)), at()));
    ASSERT_EQ(effects.size(), 3u);
    ASSERT_TRUE(asks(effects[2], Lane::Poll, Task::Kind::Carry));
    EXPECT_EQ(field(effects[2], Https::kFreshHeader), "<none>");

    // A refusal that gives a value is a refusal of the name to it.
    effects = core.step(Input::answered(Lane::Poll, refusalGiving(fresh(6)), at()));
    ASSERT_EQ(effects.size(), 3u);
    EXPECT_TRUE(tells(effects[1], LinkEvent::Kind::Fault));
    EXPECT_TRUE(waits(effects[2], Lane::Poll, Wait::Kind::For, 250ms));
}

}  // namespace
