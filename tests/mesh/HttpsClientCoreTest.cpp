// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The core of the client of the https binding (docs/adr/0181, D7;
// sce/include/mesh/transports/HttpsClientCore.h) over its inputs and the
// effects each gives: no thread, no clock and no transport, so each case is a
// trace the core is held to step by step. The runs of the Rust core's own
// tests are replayed by HttpsClientCoreCorpusTest.cpp; the cases here hold
// what the C++ core keeps of its own (row 10 for a refused name, a bearer
// token drawn for each exchange) and the C++ API besides. The
// client it is the core of is held to the wire by HttpsClientTest.cpp.

#include "mesh/transports/HttpsClientCore.h"
#include "mesh/MeshEnvelope.h"
#include "mesh/MeshEnvelopeCodec.h"
#include "mesh/transports/HttpsClient.h"

#include <gtest/gtest.h>

#include <array>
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
using Https::Message;
using Https::Task;
using Https::Wait;

constexpr const char *kUrl = "https://cloud.example/sce-mesh/1/edge";
constexpr const char *kEpochA = "0123456789abcdef0123456789abcdef";
constexpr const char *kEpochB = "fedcba9876543210fedcba9876543210";

/// A binding with no authenticator of its own (`mtls`), none of the C++
/// client's own behaviours and no signatures.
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

/// The bytes a message of `env` is.
Message bytes(const MeshEnvelope &env) {
    return SCE::Mesh::encodeEnvelope(env);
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

/// An answer of `status` with the one field `name`: `value`.
HttpsExchange with(std::uint16_t status, const char *name, const std::string &value) {
    std::vector<HttpsHeader> headers;
    headers.emplace_back(name, value);
    return HttpsExchange::response(status, std::move(headers), {});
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

/// Whether `effect` asks `lane` to wait `duration`, as `kind` says.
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

/// The names of the fields of the request `effect` asks carried, in order.
std::vector<std::string> names(const Effect &effect) {
    std::vector<std::string> named;
    for (const auto &header : effect.task.request.headers) {
        named.push_back(header.first);
    }
    return named;
}

/// What was drawn for a request: `nonce`, at a fixed moment.
Https::Drawn drawnWith(const std::string &nonce) {
    Https::Drawn drawn;
    drawn.nonce = nonce;
    drawn.moment = 1800000000s;
    return drawn;
}

/// A core of `settings` whose first poll is in flight.
ClientCore polling(CoreSettings settings) {
    ClientCore core(std::move(settings));
    const auto started = core.step(Input::started());
    EXPECT_EQ(started.size(), 1u);
    const auto woken = core.step(Input::woken(Lane::Poll));
    EXPECT_EQ(woken.size(), 1u);
    EXPECT_TRUE(!woken.empty() && asks(woken[0], Lane::Poll, Task::Kind::Carry));
    return core;
}

/// Queue each of `mail` and wake the send lane, so that a send carrying them
/// is in flight; the effects of the wake.
std::vector<Effect> sending(ClientCore &core, const std::vector<MeshEnvelope> &mail) {
    for (const auto &env : mail) {
        (void)core.step(Input::transmitted(bytes(env)));
    }
    return core.step(Input::woken(Lane::Send));
}

// The first poll is made after a wait of no time, held, carrying the fields
// of the mailbox in the Rust core's order and nothing else. Red if start
// carries at once, or begin adds a field (an `Accept`) or orders them
// otherwise.
TEST(HttpsClientCore, StartingWaitsNoTimeThenCarriesAHeldPollWithTheMailboxFieldsInOrder) {
    ClientCore core(plain());
    auto effects = core.step(Input::started());
    ASSERT_EQ(effects.size(), 1u);
    EXPECT_TRUE(waits(effects[0], Lane::Poll, Wait::Kind::For, 0ms));
    effects = core.step(Input::woken(Lane::Poll));
    ASSERT_EQ(effects.size(), 1u);
    ASSERT_TRUE(asks(effects[0], Lane::Poll, Task::Kind::Carry));
    const auto &request = effects[0].task.request;
    EXPECT_EQ(request.url, kUrl);
    const std::vector<std::string> expected = {"Content-Type", Https::kAckHeader, Https::kHoldHeader};
    EXPECT_EQ(names(effects[0]), expected);
    EXPECT_EQ(field(effects[0], "Content-Type"), Https::kContentType);
    EXPECT_EQ(field(effects[0], Https::kAckHeader), "0");
    EXPECT_EQ(field(effects[0], Https::kHoldHeader), "25000");
    EXPECT_TRUE(request.body.empty());
    EXPECT_EQ(request.timeout.count(), (25000ms + Https::kExchangeGrace).count());
    EXPECT_FALSE(core.ready());
}

TEST(HttpsClientCore, AnInputNoLaneWaitsForGivesNothing) {
    ClientCore core(plain());
    EXPECT_TRUE(core.step(Input::answered(Lane::Poll, ok(kEpochA, 0, {}))).empty());
    EXPECT_TRUE(core.step(Input::woken(Lane::Send)).empty());
    EXPECT_TRUE(core.step(Input::woken(Lane::Poll)).empty());
    EXPECT_TRUE(core.step(Input::drew(Lane::Poll, Https::Drawn{})).empty());
    EXPECT_TRUE(core.step(Input::signedWith(Lane::Poll, std::vector<HttpsHeader>{})).empty());
    EXPECT_EQ(core.epoch(), "");
    EXPECT_EQ(core.acknowledged(), 0u);
}

TEST(HttpsClientCore, InstallSendsItsFixedAuthorizationLast) {
    CoreSettings settings = plain();
    settings.authorization = "SCE-Install c2VjcmV0";
    ClientCore core(std::move(settings));
    (void)core.step(Input::started());
    const auto effects = core.step(Input::woken(Lane::Poll));
    ASSERT_EQ(effects.size(), 1u);
    ASSERT_TRUE(asks(effects[0], Lane::Poll, Task::Kind::Carry));
    EXPECT_EQ(field(effects[0], "Authorization"), "SCE-Install c2VjcmV0");
    EXPECT_EQ(names(effects[0]).back(), "Authorization");
}

// The C++ client's own (docs/adr/0181, D7): a bearer token is drawn for each
// exchange, so a token the host renews is used at once. Red if begin draws
// no token, or keeps the one of an earlier exchange.
TEST(HttpsClientCore, BearerDrawsItsTokenBeforeEachExchange) {
    CoreSettings settings = plain();
    settings.bearer = true;
    ClientCore core(std::move(settings));
    (void)core.step(Input::started());
    auto effects = core.step(Input::woken(Lane::Poll));
    ASSERT_EQ(effects.size(), 1u);
    ASSERT_TRUE(asks(effects[0], Lane::Poll, Task::Kind::Draw));
    EXPECT_FALSE(effects[0].task.nonce);

    Https::Drawn drawn;
    drawn.moment = 1800000000s;
    drawn.authorization = "Bearer first";
    effects = core.step(Input::drew(Lane::Poll, drawn));
    ASSERT_EQ(effects.size(), 1u);
    ASSERT_TRUE(asks(effects[0], Lane::Poll, Task::Kind::Carry));
    EXPECT_EQ(field(effects[0], "Authorization"), "Bearer first");
    EXPECT_EQ(field(effects[0], Https::Signatures::kNonceHeader), "<none>");

    // The next exchange draws again, so a token the host renewed is used.
    effects = core.step(Input::answered(Lane::Poll, ok(kEpochA, 0, {})));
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
    (void)core.step(Input::started());
    auto effects = core.step(Input::woken(Lane::Poll));
    ASSERT_EQ(effects.size(), 1u);
    ASSERT_TRUE(asks(effects[0], Lane::Poll, Task::Kind::Draw));
    EXPECT_TRUE(effects[0].task.nonce);

    effects = core.step(Input::drew(Lane::Poll, drawnWith("bm9uY2U")));
    ASSERT_EQ(effects.size(), 1u);
    ASSERT_TRUE(asks(effects[0], Lane::Poll, Task::Kind::Carry));
    EXPECT_EQ(field(effects[0], Https::Signatures::kNonceHeader), "bm9uY2U");
}

// A request no nonce could be drawn for ends as a failure at the transport:
// counted as no response, and, the client not being ready, told nothing.
TEST(HttpsClientCore, ARequestNoNonceCouldBeDrawnForIsAFailureAtTheTransport) {
    CoreSettings settings = plain();
    settings.verify = std::vector<Https::Signatures::TrustedKey>{};
    ClientCore core(std::move(settings));
    (void)core.step(Input::started());
    (void)core.step(Input::woken(Lane::Poll));
    const auto effects = core.step(Input::drew(Lane::Poll, std::nullopt));
    ASSERT_EQ(effects.size(), 2u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::NoResponse));
    EXPECT_TRUE(waits(effects[1], Lane::Poll, Wait::Kind::For, 250ms));
}

// A `200` hands on each envelope of its mailbox once, as the bytes it came
// as. Red if takeMailbox decodes, or hands on what an earlier answer did.
TEST(HttpsClientCore, ATwoHundredHandsOnItsMailboxOnceAsItsBytes) {
    ClientCore core = polling(plain());
    const std::vector<MeshEnvelope> mail{envelope("alpha", 1), envelope("beta", 2)};
    auto effects = core.step(Input::answered(Lane::Poll, ok(kEpochA, 1, mail)));
    ASSERT_EQ(effects.size(), 5u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::Ok));
    EXPECT_TRUE(tells(effects[1], LinkEvent::Kind::Ready));
    ASSERT_TRUE(tells(effects[2], LinkEvent::Kind::Received));
    EXPECT_EQ(effects[2].event.message, bytes(mail[0]));
    ASSERT_TRUE(tells(effects[3], LinkEvent::Kind::Received));
    EXPECT_EQ(effects[3].event.message, bytes(mail[1]));
    ASSERT_TRUE(asks(effects[4], Lane::Poll, Task::Kind::Carry));
    EXPECT_EQ(field(effects[4], Https::kAckHeader), "2");
    EXPECT_EQ(field(effects[4], Https::kEpochHeader), kEpochA);
    EXPECT_TRUE(core.ready());
    EXPECT_EQ(core.acknowledged(), 2u);
    EXPECT_EQ(core.epoch(), kEpochA);

    // The same mailbox carried again, its response having been lost, is
    // taken in once, and a client already ready is not told so again.
    effects = core.step(Input::answered(Lane::Poll, ok(kEpochA, 1, mail)));
    ASSERT_EQ(effects.size(), 2u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::Ok));
    EXPECT_TRUE(asks(effects[1], Lane::Poll, Task::Kind::Carry));
    EXPECT_EQ(core.acknowledged(), 2u);
}

// A failure at the transport interrupts a ready client once, in the words of
// the failure's kind, and the lane waits its backoff. Red if a client not
// ready is told, or the words are the adapter's for a named kind.
TEST(HttpsClientCore, AFailureInterruptsAReadyClientOnceInTheWordsOfItsKind) {
    ClientCore core = polling(plain());
    (void)core.step(Input::answered(Lane::Poll, ok(kEpochA, 0, {})));
    ASSERT_TRUE(core.ready());
    auto effects =
        core.step(Input::answered(Lane::Poll, HttpsExchange::failed(HttpsExchange::Failure::Connect, "refused")));
    ASSERT_EQ(effects.size(), 3u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::NoResponse));
    ASSERT_TRUE(tells(effects[1], LinkEvent::Kind::Interrupted));
    EXPECT_EQ(effects[1].event.words, "no connection could be opened");
    EXPECT_TRUE(waits(effects[2], Lane::Poll, Wait::Kind::For, 250ms));
    EXPECT_FALSE(core.ready());

    effects = core.step(Input::woken(Lane::Poll));
    ASSERT_EQ(effects.size(), 1u);
    ASSERT_TRUE(asks(effects[0], Lane::Poll, Task::Kind::Carry));

    // The backoff doubles, and a client not ready is not told so again.
    effects = core.step(Input::answered(Lane::Poll, HttpsExchange::failed(HttpsExchange::Failure::Other, "reset")));
    ASSERT_EQ(effects.size(), 2u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::NoResponse));
    EXPECT_TRUE(waits(effects[1], Lane::Poll, Wait::Kind::For, 500ms));
}

// The C++ client's own (docs/adr/0181, D7): a `401` that refused the name is
// row 10 once per run of refusals when CoreSettings::tellsRefusedName says
// so, and nothing when it does not; readiness stands. Red if refuse tells
// each refusal, or tells one with the setting off.
TEST(HttpsClientCore, ARefusedNameIsRowTenOncePerRunWhenTheClientTellsIt) {
    CoreSettings settings = plain();
    settings.tellsRefusedName = true;
    ClientCore core = polling(std::move(settings));
    (void)core.step(Input::answered(Lane::Poll, ok(kEpochA, 0, {})));
    ASSERT_TRUE(core.ready());

    auto effects = core.step(Input::answered(Lane::Poll, bare(401)));
    ASSERT_EQ(effects.size(), 3u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::Unauthorized));
    ASSERT_TRUE(tells(effects[1], LinkEvent::Kind::Fault));
    EXPECT_EQ(effects[1].event.error.reason, ReasonCode::Unauthorized);
    EXPECT_EQ(effects[1].event.error.transport_status.value_or(""), "401");
    EXPECT_TRUE(waits(effects[2], Lane::Poll, Wait::Kind::For, 250ms));
    EXPECT_TRUE(core.ready());

    (void)core.step(Input::woken(Lane::Poll));
    effects = core.step(Input::answered(Lane::Poll, bare(401)));
    ASSERT_EQ(effects.size(), 2u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::Unauthorized));
    EXPECT_TRUE(waits(effects[1], Lane::Poll, Wait::Kind::For, 500ms));

    ClientCore rust = polling(plain());
    effects = rust.step(Input::answered(Lane::Poll, bare(401)));
    ASSERT_EQ(effects.size(), 2u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::Unauthorized));
    EXPECT_TRUE(waits(effects[1], Lane::Poll, Wait::Kind::For, 250ms));
}

TEST(HttpsClientCore, ANewIncarnationTellsTheRouterItsMailboxRestarted) {
    ClientCore core = polling(plain());
    auto effects = core.step(Input::answered(Lane::Poll, ok(kEpochA, 1, {envelope("alpha", 1)})));
    // The first incarnation the client learns replaces none.
    ASSERT_EQ(effects.size(), 4u);
    EXPECT_TRUE(tells(effects[1], LinkEvent::Kind::Ready));
    EXPECT_TRUE(tells(effects[2], LinkEvent::Kind::Received));

    effects = core.step(Input::answered(Lane::Poll, ok(kEpochB, 1, {envelope("beta", 2)})));
    ASSERT_EQ(effects.size(), 4u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::Ok));
    EXPECT_TRUE(tells(effects[1], LinkEvent::Kind::Restarted));
    ASSERT_TRUE(tells(effects[2], LinkEvent::Kind::Received));
    EXPECT_EQ(effects[2].event.message, bytes(envelope("beta", 2)));
    ASSERT_TRUE(asks(effects[3], Lane::Poll, Task::Kind::Carry));
    EXPECT_EQ(field(effects[3], Https::kAckHeader), "1");
    EXPECT_EQ(field(effects[3], Https::kEpochHeader), kEpochB);
    EXPECT_EQ(core.epoch(), kEpochB);
    EXPECT_EQ(core.acknowledged(), 1u);
}

// What the router sends together is carried together, up to the binding's
// `max_body_bytes`, and an envelope larger than the bound alone. Red if
// takeOutbox counts envelopes, or passes its bound.
TEST(HttpsClientCore, WhatTheRouterSendsTogetherIsCarriedTogetherUpToTheBound) {
    const MeshEnvelope one = envelope("one", 1);
    const MeshEnvelope two = envelope("two", 2);
    const MeshEnvelope three = envelope("three", 3);
    {
        ClientCore core = polling(plain());
        // The send lane waits no time, so the router goes on first.
        auto effects = core.step(Input::transmitted(bytes(one)));
        ASSERT_EQ(effects.size(), 1u);
        EXPECT_TRUE(waits(effects[0], Lane::Send, Wait::Kind::For, 0ms));
        EXPECT_TRUE(core.step(Input::transmitted(bytes(two))).empty());
        EXPECT_EQ(core.outboxSize(), 2u);

        effects = core.step(Input::woken(Lane::Send));
        ASSERT_EQ(effects.size(), 1u);
        ASSERT_TRUE(asks(effects[0], Lane::Send, Task::Kind::Carry));
        EXPECT_EQ(effects[0].task.request.body, Https::encodeBody({one, two}));
        EXPECT_EQ(field(effects[0], Https::kHoldHeader), "0");
        EXPECT_EQ(effects[0].task.request.timeout.count(), Https::kExchangeGrace.count());
        EXPECT_EQ(core.outboxSize(), 0u);

        // An empty outbox leaves the lane idle, and the next envelope wakes it.
        effects = core.step(Input::answered(Lane::Send, ok(kEpochA, 0, {})));
        ASSERT_EQ(effects.size(), 2u);
        EXPECT_TRUE(counts(effects[0], ExchangeOutcome::Ok));
        EXPECT_TRUE(tells(effects[1], LinkEvent::Kind::Ready));
        effects = core.step(Input::transmitted(bytes(three)));
        ASSERT_EQ(effects.size(), 1u);
        EXPECT_TRUE(waits(effects[0], Lane::Send, Wait::Kind::For, 0ms));
    }
    {
        CoreSettings settings = plain();
        settings.maxBodyBytes = bytes(one).size() + 1;
        ClientCore core = polling(std::move(settings));
        auto effects = sending(core, {one, two});
        ASSERT_EQ(effects.size(), 1u);
        EXPECT_EQ(effects[0].task.request.body, bytes(one));
        EXPECT_EQ(core.outboxSize(), 1u);
        effects = core.step(Input::answered(Lane::Send, ok(kEpochA, 0, {})));
        ASSERT_EQ(effects.size(), 3u);
        ASSERT_TRUE(asks(effects[2], Lane::Send, Task::Kind::Carry));
        EXPECT_EQ(effects[2].task.request.body, bytes(two));
    }
}

// docs/adr/0181, D13 (RFC 9110 section 15.5.14): a `413` of several
// envelopes says the body was larger than the server takes, not that they
// are refused: each goes again at once, first, in an exchange of its own, and
// what was sent meanwhile waits behind them. Red if the core hands them back,
// or carries them together again.
TEST(HttpsClientCore, ABodyTooLargeGoesAgainOneEnvelopeToAnExchange) {
    ClientCore core = polling(plain());
    const std::vector<MeshEnvelope> mail{envelope("e1", 1), envelope("e2", 2)};
    (void)sending(core, mail);
    const MeshEnvelope third = envelope("e3", 3);
    EXPECT_TRUE(core.step(Input::transmitted(bytes(third))).empty());
    auto effects = core.step(Input::answered(Lane::Send, bare(413)));
    ASSERT_EQ(effects.size(), 2u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::PayloadTooLarge));
    ASSERT_TRUE(asks(effects[1], Lane::Send, Task::Kind::Carry));
    EXPECT_EQ(effects[1].task.request.body, bytes(mail[0]));
    effects = core.step(Input::answered(Lane::Send, ok(kEpochA, 0, {})));
    ASSERT_FALSE(effects.empty());
    ASSERT_TRUE(asks(effects.back(), Lane::Send, Task::Kind::Carry));
    EXPECT_EQ(effects.back().task.request.body, bytes(mail[1]));
    effects = core.step(Input::answered(Lane::Send, ok(kEpochA, 0, {})));
    ASSERT_FALSE(effects.empty());
    ASSERT_TRUE(asks(effects.back(), Lane::Send, Task::Kind::Carry));
    EXPECT_EQ(effects.back().task.request.body, bytes(third)) << "what waited behind them";
}

// docs/adr/0181, D13 (RFC 9110 section 15.5.14): a `413` of one envelope,
// alone after a split or alone from the first, is final: it is told refused
// with the attempts it was transmitted with, and the lane waits its backoff.
// Red if a `413` of one envelope hands it back to be sent again.
TEST(HttpsClientCore, ABodyTooLargeOfOneEnvelopeIsRefused) {
    ClientCore core = polling(plain());
    const MeshEnvelope one = envelope("one", 1);
    const SCE::Mesh::RetryAttempts tried{1, 10ms};
    (void)core.step(Input::transmitted(bytes(one), tried));
    (void)core.step(Input::woken(Lane::Send));
    const auto effects = core.step(Input::answered(Lane::Send, bare(413)));
    ASSERT_EQ(effects.size(), 3u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::PayloadTooLarge));
    ASSERT_TRUE(tells(effects[1], LinkEvent::Kind::Refused));
    EXPECT_EQ(effects[1].event.message, bytes(one));
    EXPECT_TRUE(effects[1].event.attempts == tried);
    EXPECT_EQ(effects[1].event.status, 413);
    EXPECT_EQ(effects[1].event.words, "HTTP 413");
    EXPECT_TRUE(waits(effects[2], Lane::Send, Wait::Kind::For, 250ms));
    EXPECT_EQ(core.outboxSize(), 0u);
}

// docs/adr/0181, D13 (RFC 9110 section 15.5): a status of no other class is
// the server's final answer, so what the request carried is told refused,
// oldest first, each with the attempts it was transmitted with, and the lane
// waits its backoff; a `501` and a `412` of an exchange that named no
// incarnation are among them. Readiness stands. Red if takeOutcome hands a
// final answer back to be sent again, or refuse drops the attempts.
TEST(HttpsClientCore, AFinalStatusRefusesWhatWasCarriedWithItsAttempts) {
    ClientCore core = polling(plain());
    (void)core.step(Input::answered(Lane::Poll, ok(kEpochA, 0, {})));
    ASSERT_TRUE(core.ready());
    const MeshEnvelope one = envelope("one", 1);
    const MeshEnvelope two = envelope("two", 2);
    const SCE::Mesh::RetryAttempts tried{2, 20ms};
    (void)core.step(Input::transmitted(bytes(one), tried));
    (void)core.step(Input::transmitted(bytes(two)));
    (void)core.step(Input::woken(Lane::Send));
    auto effects = core.step(Input::answered(Lane::Send, bare(404)));
    ASSERT_EQ(effects.size(), 4u);
    EXPECT_TRUE(counts(effects[0], SCE::Metrics::exchangeOutcomeOf(404)));
    ASSERT_TRUE(tells(effects[1], LinkEvent::Kind::Refused));
    EXPECT_EQ(effects[1].event.message, bytes(one));
    EXPECT_TRUE(effects[1].event.attempts == tried);
    EXPECT_EQ(effects[1].event.status, 404);
    ASSERT_TRUE(tells(effects[2], LinkEvent::Kind::Refused));
    EXPECT_EQ(effects[2].event.message, bytes(two));
    EXPECT_TRUE(effects[2].event.attempts == SCE::Mesh::RetryAttempts{});
    EXPECT_TRUE(waits(effects[3], Lane::Send, Wait::Kind::For, 250ms));

    const std::array<std::pair<std::uint16_t, std::chrono::milliseconds>, 2> finals = {{{501, 500ms}, {412, 1000ms}}};
    for (const auto &[status, wait] : finals) {
        SCOPED_TRACE("status " + std::to_string(status));
        (void)core.step(Input::transmitted(bytes(envelope("three", 3))));
        (void)core.step(Input::woken(Lane::Send));
        effects = core.step(Input::answered(Lane::Send, bare(status)));
        ASSERT_EQ(effects.size(), 3u);
        ASSERT_TRUE(tells(effects[1], LinkEvent::Kind::Refused));
        EXPECT_EQ(effects[1].event.status, status);
        EXPECT_TRUE(waits(effects[2], Lane::Send, Wait::Kind::For, wait));
    }
    EXPECT_TRUE(core.ready()) << "the server answered";
}

// docs/adr/0181, D13 (RFC 9110 section 15.5.2): a `401` refused the
// credential the request was made with. What it carried goes again once,
// after the lane's backoff, that send counted as an attempt; a second refusal
// of it is final, with the attempts counted so far. What was sent between
// them goes with the second exchange and has its own one retry left. Red if a
// refusal of the credential hands what was carried back, refuses it at once,
// or sends it again without counting the send.
TEST(HttpsClientCore, ARefusedCredentialGoesAgainOnceCountedAndThenIsRefused) {
    ClientCore core = polling(plain());
    (void)core.step(Input::answered(Lane::Poll, ok(kEpochA, 0, {})));
    const MeshEnvelope nine = envelope("nine", 9);
    const MeshEnvelope ten = envelope("ten", 10);
    (void)core.step(Input::transmitted(bytes(nine)));
    auto effects = core.step(Input::woken(Lane::Send));
    ASSERT_EQ(effects.size(), 1u);
    ASSERT_TRUE(asks(effects[0], Lane::Send, Task::Kind::Carry));

    effects = core.step(Input::answered(Lane::Send, bare(401)));
    ASSERT_EQ(effects.size(), 2u) << "again once, after the backoff";
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::Unauthorized));
    EXPECT_TRUE(waits(effects[1], Lane::Send, Wait::Kind::For, 250ms));
    EXPECT_EQ(core.outboxSize(), 1u);

    EXPECT_TRUE(core.step(Input::transmitted(bytes(ten))).empty());
    effects = core.step(Input::woken(Lane::Send));
    ASSERT_EQ(effects.size(), 1u);
    EXPECT_EQ(effects[0].task.request.body, Https::encodeBody({nine, ten}));

    effects = core.step(Input::answered(Lane::Send, bare(401)));
    ASSERT_EQ(effects.size(), 3u);
    ASSERT_TRUE(tells(effects[1], LinkEvent::Kind::Refused)) << "refused again: final";
    EXPECT_EQ(effects[1].event.message, bytes(nine));
    EXPECT_TRUE(effects[1].event.attempts == (SCE::Mesh::RetryAttempts{1, std::nullopt})) << "its retry counted";
    EXPECT_EQ(effects[1].event.status, 401);
    EXPECT_TRUE(waits(effects[2], Lane::Send, Wait::Kind::For, 500ms));

    effects = core.step(Input::woken(Lane::Send));
    ASSERT_EQ(effects.size(), 1u);
    EXPECT_EQ(effects[0].task.request.body, bytes(ten));
    effects = core.step(Input::answered(Lane::Send, bare(401)));
    ASSERT_EQ(effects.size(), 3u);
    ASSERT_TRUE(tells(effects[1], LinkEvent::Kind::Refused));
    EXPECT_EQ(effects[1].event.message, bytes(ten));
    EXPECT_TRUE(effects[1].event.attempts == (SCE::Mesh::RetryAttempts{1, std::nullopt}));
    EXPECT_TRUE(core.ready()) << "the server answered";
}

// docs/adr/0181, D12: what no answered exchange took, a status the server
// may answer otherwise later (`408`) among them, is told not sent, each with
// the attempts it was transmitted with, and what a shed puts back keeps them;
// the router counts on from them. The lane's backoff is the one the shell
// gave, spread when it says so. Red if handBack or putBack drops the
// attempts, or the core holds back a status to retry.
TEST(HttpsClientCore, WhatIsHandedBackKeepsTheAttemptsItWasTransmittedWith) {
    CoreSettings settings = plain();
    settings.backoff.initial = 100ms;
    settings.backoff.jitter = true;
    ClientCore core = polling(std::move(settings));

    const MeshEnvelope one = envelope("one", 1);
    const MeshEnvelope two = envelope("two", 2);
    const SCE::Mesh::RetryAttempts tried{2, 20ms};
    (void)core.step(Input::transmitted(bytes(one), tried));
    (void)core.step(Input::transmitted(bytes(two)));
    auto effects = core.step(Input::woken(Lane::Send));
    ASSERT_EQ(effects.size(), 1u);
    ASSERT_TRUE(asks(effects[0], Lane::Send, Task::Kind::Carry));

    effects = core.step(Input::answered(Lane::Send, bare(503)));
    ASSERT_EQ(effects.size(), 2u);
    EXPECT_TRUE(waits(effects[1], Lane::Send, Wait::Kind::Spread, 100ms));
    EXPECT_EQ(core.outboxSize(), 2u);
    effects = core.step(Input::woken(Lane::Send));
    ASSERT_EQ(effects.size(), 1u);
    ASSERT_TRUE(asks(effects[0], Lane::Send, Task::Kind::Carry));

    effects = core.step(Input::answered(Lane::Send, bare(408)));
    ASSERT_EQ(effects.size(), 4u);
    EXPECT_TRUE(counts(effects[0], SCE::Metrics::exchangeOutcomeOf(408)));
    ASSERT_TRUE(tells(effects[1], LinkEvent::Kind::Unsent));
    EXPECT_EQ(effects[1].event.message, bytes(one));
    EXPECT_TRUE(effects[1].event.attempts == tried);
    EXPECT_EQ(effects[1].event.words, "HTTP 408");
    ASSERT_TRUE(tells(effects[2], LinkEvent::Kind::Unsent));
    EXPECT_EQ(effects[2].event.message, bytes(two));
    EXPECT_TRUE(effects[2].event.attempts == SCE::Mesh::RetryAttempts{});
    EXPECT_TRUE(waits(effects[3], Lane::Send, Wait::Kind::Spread, 200ms));
    EXPECT_EQ(core.outboxSize(), 0u);
}

// Load shed is waited out as long as it asks, a delay from now or a moment,
// and what was carried goes again first. Red if a dated `Retry-After` is read
// as a delay, or the shed send is told not sent.
TEST(HttpsClientCore, AShedSendWaitsAsLongAsItWasAsked) {
    {
        ClientCore core = polling(plain());
        (void)sending(core, {envelope("one", 1)});
        const auto effects = core.step(Input::answered(Lane::Send, with(429, "Retry-After", "3")));
        ASSERT_EQ(effects.size(), 2u);
        EXPECT_TRUE(counts(effects[0], ExchangeOutcome::TooManyRequests));
        EXPECT_TRUE(waits(effects[1], Lane::Send, Wait::Kind::For, 3000ms));
        EXPECT_EQ(core.outboxSize(), 1u);
    }
    {
        ClientCore core = polling(plain());
        (void)sending(core, {envelope("one", 1)});
        const auto effects =
            core.step(Input::answered(Lane::Send, with(503, "Retry-After", "Sun, 06 Nov 1994 08:49:37 GMT")));
        ASSERT_EQ(effects.size(), 2u);
        EXPECT_TRUE(counts(effects[0], ExchangeOutcome::ServiceUnavailable));
        EXPECT_TRUE(waits(effects[1], Lane::Send, Wait::Kind::Until, std::chrono::milliseconds(784111777000)));
        EXPECT_EQ(core.outboxSize(), 1u);
    }
}

// The C++ client's own of a request's deadline (SCE_MESH.md section 22.4): a
// `bearer` client draws its token with the moment, and once. Red if the core
// carries a request past its deadline, or asks for a second draw.
TEST(HttpsClientCore, ABearerClientWithdrawsARequestPastItsDeadlineAndDrawsOnce) {
    CoreSettings settings = plain();
    settings.bearer = true;
    ClientCore core(std::move(settings));
    MeshEnvelope late = envelope("late", 1);
    late.deadline_unix_ms = 1800000000000;
    MeshEnvelope due = envelope("due", 2);
    due.deadline_unix_ms = 1800000000001;
    auto effects = sending(core, {late, due});
    ASSERT_EQ(effects.size(), 1u);
    ASSERT_TRUE(asks(effects[0], Lane::Send, Task::Kind::Draw));
    EXPECT_FALSE(effects[0].task.nonce);

    Https::Drawn drawn;
    drawn.moment = 1800000000s;
    drawn.authorization = "Bearer first";
    effects = core.step(Input::drew(Lane::Send, drawn));
    ASSERT_EQ(effects.size(), 2u);
    ASSERT_TRUE(tells(effects[0], LinkEvent::Kind::Expired));
    EXPECT_EQ(effects[0].event.message, bytes(late));
    ASSERT_TRUE(asks(effects[1], Lane::Send, Task::Kind::Carry));
    EXPECT_EQ(effects[1].task.request.body, bytes(due));
    EXPECT_EQ(field(effects[1], "Authorization"), "Bearer first");
}

// As many envelopes as a client carries at once may be left out by its server
// and no more (docs/adr/0248, D5): the lane then carries nothing new until one
// is due. The runs of the corpus leave it out for its size. Red if the core
// counts what an exchange carries and not what was left out, or if what is
// kept to be carried again is not counted among what waits.
TEST(HttpsClientCore, NoMoreIsLeftOutThanTheBound) {
    ClientCore core = polling(plain());
    const auto most = Https::kPartialMost;
    auto effects = sending(core, std::vector<MeshEnvelope>(most + 1, envelope("one", 1)));
    ASSERT_EQ(effects.size(), 1u);
    ASSERT_TRUE(asks(effects[0], Lane::Send, Task::Kind::Carry));
    const std::size_t length = bytes(envelope("one", 1)).size();
    EXPECT_EQ(effects[0].task.request.body.size(), most * length);
    EXPECT_EQ(field(effects[0], Https::kPartialHeader), "1");

    HttpsExchange answer = ok(kEpochA, 0, {});
    answer.headers.emplace_back(Https::kUntakenHeader, "0-" + std::to_string(most - 1) + ";after=1000");
    effects = core.step(Input::answered(Lane::Send, answer));
    ASSERT_FALSE(effects.empty());
    EXPECT_TRUE(asks(effects.back(), Lane::Send, Task::Kind::Draw));
    EXPECT_EQ(core.outboxSize(), most + 1);
    effects = core.step(Input::drew(Lane::Send, drawnWith("n1")));
    ASSERT_EQ(effects.size(), 1u) << "what is new waits";
    EXPECT_TRUE(waits(effects[0], Lane::Send, Wait::Kind::Until, std::chrono::milliseconds(1800000001000)));

    effects = core.step(Input::woken(Lane::Send));
    ASSERT_EQ(effects.size(), 1u);
    Https::Drawn due = drawnWith("n2");
    due.moment += 1s;
    effects = core.step(Input::drew(Lane::Send, due));
    ASSERT_EQ(effects.size(), 1u);
    ASSERT_TRUE(asks(effects[0], Lane::Send, Task::Kind::Carry));
    EXPECT_EQ(effects[0].task.request.body.size(), most * length);
}

// A stop hands back what waits, tells the server lost, ends each lane with no
// exchange begun at once and the others once their exchange ended, and hands
// back what is sent after it. Red if stop lets the outbox go untold, or ends
// a lane whose exchange is in flight.
TEST(HttpsClientCore, StoppingHandsBackTheOutboxAndTellsTheServerLost) {
    ClientCore core = polling(plain());
    const MeshEnvelope one = envelope("one", 1);
    (void)core.step(Input::transmitted(bytes(one)));
    auto effects = core.step(Input::stop());
    ASSERT_EQ(effects.size(), 3u);
    ASSERT_TRUE(tells(effects[0], LinkEvent::Kind::Unsent));
    EXPECT_EQ(effects[0].event.message, bytes(one));
    EXPECT_EQ(effects[0].event.words, "the HTTPS client stopped");
    ASSERT_TRUE(tells(effects[1], LinkEvent::Kind::Lost));
    EXPECT_EQ(effects[1].event.words, "the HTTPS client stopped");
    EXPECT_TRUE(asks(effects[2], Lane::Send, Task::Kind::Stop));
    EXPECT_TRUE(core.stopped());
    EXPECT_EQ(core.outboxSize(), 0u);

    // The poll in flight ends the lane when it is answered, taking nothing in.
    effects = core.step(Input::answered(Lane::Poll, ok(kEpochA, 1, {envelope("alpha", 1)})));
    ASSERT_EQ(effects.size(), 2u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::Ok));
    EXPECT_TRUE(asks(effects[1], Lane::Poll, Task::Kind::Stop));
    EXPECT_EQ(core.acknowledged(), 0u);

    // A stopped core hands back what it is sent, and takes nothing more.
    effects = core.step(Input::transmitted(bytes(envelope("two", 2))));
    ASSERT_EQ(effects.size(), 1u);
    EXPECT_TRUE(tells(effects[0], LinkEvent::Kind::Unsent));
    EXPECT_TRUE(core.step(Input::stop()).empty());
    EXPECT_TRUE(core.step(Input::woken(Lane::Send)).empty());
    EXPECT_TRUE(core.step(Input::started()).empty());
}

// ── An instance of an open machine (docs/adr/0113, D4 and D5) ──

/// An instance's binding.
CoreSettings instance() {
    CoreSettings settings = plain();
    settings.instance = true;
    return settings;
}

/// An answer to a join that offers `incarnation`.
HttpsExchange offer(std::uint64_t incarnation) {
    return with(200, Https::kETagHeader, Https::entityTag(incarnation));
}

// An instance joins first, with a nonce whatever the binding, carrying
// nothing, asking for no hold and naming no incarnation, while what it is
// sent waits; it takes the incarnation offered and makes every exchange under
// it with its mark. Red if begin carries before the join, or a later exchange
// names no incarnation or mark.
TEST(HttpsClientCore, AnInstanceJoinsFirstAndCarriesUnderTheIncarnationOffered) {
    ClientCore core(instance());
    (void)core.step(Input::started());
    auto effects = core.step(Input::woken(Lane::Poll));
    ASSERT_EQ(effects.size(), 1u);
    ASSERT_TRUE(asks(effects[0], Lane::Poll, Task::Kind::Draw));
    EXPECT_TRUE(effects[0].task.nonce);

    const MeshEnvelope one = envelope("one", 1);
    effects = core.step(Input::transmitted(bytes(one)));
    ASSERT_EQ(effects.size(), 1u);
    EXPECT_TRUE(waits(effects[0], Lane::Send, Wait::Kind::For, 0ms));
    EXPECT_TRUE(core.step(Input::woken(Lane::Send)).empty());
    EXPECT_EQ(core.outboxSize(), 1u);

    effects = core.step(Input::drew(Lane::Poll, drawnWith("j1")));
    ASSERT_EQ(effects.size(), 1u);
    ASSERT_TRUE(asks(effects[0], Lane::Poll, Task::Kind::Carry));
    EXPECT_EQ(field(effects[0], Https::kHoldHeader), "0");
    EXPECT_EQ(field(effects[0], Https::kIfMatchHeader), "<none>");
    EXPECT_EQ(field(effects[0], Https::Signatures::kNonceHeader), "j1");
    EXPECT_TRUE(effects[0].task.request.body.empty());

    effects = core.step(Input::answered(Lane::Poll, offer(7)));
    ASSERT_EQ(effects.size(), 3u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::Ok));
    EXPECT_TRUE(waits(effects[1], Lane::Send, Wait::Kind::For, 0ms));
    ASSERT_TRUE(asks(effects[2], Lane::Poll, Task::Kind::Carry));
    EXPECT_EQ(field(effects[2], Https::kIfMatchHeader), "\"7\"");
    EXPECT_EQ(field(effects[2], Https::kMarkHeader), "1");
    EXPECT_EQ(field(effects[2], Https::kHoldHeader), "25000");

    effects = core.step(Input::woken(Lane::Send));
    ASSERT_EQ(effects.size(), 1u);
    ASSERT_TRUE(asks(effects[0], Lane::Send, Task::Kind::Carry));
    EXPECT_EQ(field(effects[0], Https::kIfMatchHeader), "\"7\"");
    EXPECT_EQ(effects[0].task.request.body, bytes(one));
}

// A join made again carries the nonce of the first, so that an answer lost
// and asked for again is the same offer. Red if takeDrawn takes the new one.
TEST(HttpsClientCore, AJoinRepeatedCarriesTheNonceOfTheFirst) {
    ClientCore core(instance());
    (void)core.step(Input::started());
    (void)core.step(Input::woken(Lane::Poll));
    (void)core.step(Input::drew(Lane::Poll, drawnWith("j1")));
    auto effects = core.step(Input::answered(Lane::Poll, HttpsExchange::failed(HttpsExchange::Failure::Timeout, "")));
    ASSERT_EQ(effects.size(), 2u);
    EXPECT_TRUE(waits(effects[1], Lane::Poll, Wait::Kind::For, 250ms));
    (void)core.step(Input::woken(Lane::Poll));
    effects = core.step(Input::drew(Lane::Poll, drawnWith("j2")));
    ASSERT_EQ(effects.size(), 1u);
    EXPECT_EQ(field(effects[0], Https::Signatures::kNonceHeader), "j1");
}

// A fence of the incarnation the instance holds tells what the server had not
// acknowledged, carries none of it again, and the instance joins anew under a
// nonce of its own. Red if takeFence leaves the incarnation, puts the fenced
// envelope back, or the next join carries the old nonce.
TEST(HttpsClientCore, AFenceTellsWhatWasNotAcknowledgedAndTheInstanceJoinsAnew) {
    ClientCore core(instance());
    (void)core.step(Input::started());
    (void)core.step(Input::woken(Lane::Poll));
    (void)core.step(Input::drew(Lane::Poll, drawnWith("j1")));
    (void)core.step(Input::answered(Lane::Poll, offer(7)));

    const MeshEnvelope one = envelope("one", 1);
    const auto send = sending(core, {one});
    ASSERT_EQ(send.size(), 1u);
    ASSERT_TRUE(asks(send[0], Lane::Send, Task::Kind::Carry));
    auto effects = core.step(Input::answered(Lane::Send, bare(412)));
    ASSERT_EQ(effects.size(), 2u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::PreconditionFailed));
    ASSERT_TRUE(tells(effects[1], LinkEvent::Kind::Fenced));
    ASSERT_EQ(effects[1].event.messages.size(), 1u);
    EXPECT_EQ(effects[1].event.messages[0], bytes(one));
    EXPECT_EQ(core.outboxSize(), 0u);

    effects = core.step(Input::answered(Lane::Poll, HttpsExchange::failed(HttpsExchange::Failure::Connect, "")));
    ASSERT_EQ(effects.size(), 2u);
    (void)core.step(Input::woken(Lane::Poll));
    effects = core.step(Input::drew(Lane::Poll, drawnWith("j2")));
    ASSERT_EQ(effects.size(), 1u);
    ASSERT_TRUE(asks(effects[0], Lane::Poll, Task::Kind::Carry));
    EXPECT_EQ(field(effects[0], Https::kIfMatchHeader), "<none>");
    EXPECT_EQ(field(effects[0], Https::Signatures::kNonceHeader), "j2");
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
    drawn.moment = 1800000000s;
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
    EXPECT_TRUE(waits(effects[0], Lane::Poll, Wait::Kind::For, 0ms));
    effects = core.step(Input::woken(Lane::Poll));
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

    effects = core.step(Input::answered(Lane::Poll, okGiving(fresh(5))));
    ASSERT_EQ(effects.size(), 3u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::Ok));
    EXPECT_TRUE(tells(effects[1], LinkEvent::Kind::Ready));
    ASSERT_TRUE(asks(effects[2], Lane::Poll, Task::Kind::Draw));
    carry = drawnAndSigned(core, Lane::Poll);
    EXPECT_EQ(field(carry, Https::kFreshHeader), fresh(5));

    // An answer that arrives late puts back no value a later one replaced.
    effects = core.step(Input::answered(Lane::Poll, okGiving(fresh(4))));
    ASSERT_EQ(effects.size(), 2u);
    carry = drawnAndSigned(core, Lane::Poll);
    EXPECT_EQ(field(carry, Https::kFreshHeader), fresh(5));
}

TEST(HttpsClientCore, ARefusalForFreshnessIsSignedAgainAtOnceWithTheValueItGives) {
    DigestOnly crypto;
    ClientCore core(signing(crypto));
    (void)core.step(Input::started());
    (void)core.step(Input::woken(Lane::Poll));
    (void)drawnAndSigned(core, Lane::Poll);

    // A value other than the one refused: the lane signs again at once, and
    // the server is told nothing of a name refused.
    auto effects = core.step(Input::answered(Lane::Poll, refusalGiving(fresh(5))));
    ASSERT_EQ(effects.size(), 2u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::Unauthorized));
    ASSERT_TRUE(asks(effects[1], Lane::Poll, Task::Kind::Draw));
    Effect carry = drawnAndSigned(core, Lane::Poll);
    EXPECT_EQ(field(carry, Https::kFreshHeader), fresh(5));

    // The value refused is the one held: the lane waits its backoff.
    effects = core.step(Input::answered(Lane::Poll, refusalGiving(fresh(5))));
    ASSERT_EQ(effects.size(), 2u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::Unauthorized));
    EXPECT_TRUE(waits(effects[1], Lane::Poll, Wait::Kind::For, 250ms));

    // Another value of the same step is the server's present one under a key
    // it drew again: taken, and signed at once.
    effects = core.step(Input::woken(Lane::Poll));
    ASSERT_EQ(effects.size(), 1u);
    (void)drawnAndSigned(core, Lane::Poll);
    effects = core.step(Input::answered(Lane::Poll, refusalGiving(fresh(5, 'B'))));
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
    auto effects = core.step(Input::transmitted(bytes(one)));
    ASSERT_EQ(effects.size(), 1u);
    effects = core.step(Input::woken(Lane::Send));
    ASSERT_EQ(effects.size(), 1u);
    ASSERT_TRUE(asks(effects[0], Lane::Send, Task::Kind::Draw));
    Effect carry = drawnAndSigned(core, Lane::Send);
    EXPECT_EQ(carry.task.request.body, Https::encodeBody({one}));
    EXPECT_TRUE(core.step(Input::transmitted(bytes(two))).empty());

    effects = core.step(Input::answered(Lane::Send, refusalGiving(fresh(7))));
    ASSERT_EQ(effects.size(), 2u);
    EXPECT_TRUE(counts(effects[0], ExchangeOutcome::Unauthorized));
    ASSERT_TRUE(asks(effects[1], Lane::Send, Task::Kind::Draw));
    EXPECT_EQ(core.outboxSize(), 0u);
    carry = drawnAndSigned(core, Lane::Send);
    EXPECT_EQ(carry.task.request.body, Https::encodeBody({one, two}));
    EXPECT_EQ(field(carry, Https::kFreshHeader), fresh(7));
}

// Row 10 for the refused name is the C++ client's own (docs/adr/0181, D7),
// told when CoreSettings::tellsRefusedName says so.
TEST(HttpsClientCore, ARefusalThatGivesNoValueOfTheProfileRefusesTheName) {
    DigestOnly crypto;
    CoreSettings settings = signing(crypto);
    settings.tellsRefusedName = true;
    ClientCore core(std::move(settings));
    (void)core.step(Input::started());
    (void)core.step(Input::woken(Lane::Poll));
    (void)drawnAndSigned(core, Lane::Poll);
    std::vector<HttpsHeader> headers;
    headers.emplace_back(Https::kFreshHeader, "5");
    auto effects = core.step(Input::answered(Lane::Poll, HttpsExchange::response(401, std::move(headers), {})));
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
    CoreSettings settings = plain();
    settings.tellsRefusedName = true;
    ClientCore core = polling(std::move(settings));
    auto effects = core.step(Input::answered(Lane::Poll, okGiving(fresh(5))));
    ASSERT_EQ(effects.size(), 3u);
    ASSERT_TRUE(asks(effects[2], Lane::Poll, Task::Kind::Carry));
    EXPECT_EQ(field(effects[2], Https::kFreshHeader), "<none>");

    // A refusal that gives a value is a refusal of the name to it.
    effects = core.step(Input::answered(Lane::Poll, refusalGiving(fresh(6))));
    ASSERT_EQ(effects.size(), 3u);
    EXPECT_TRUE(tells(effects[1], LinkEvent::Kind::Fault));
    EXPECT_TRUE(waits(effects[2], Lane::Poll, Wait::Kind::For, 250ms));
}

}  // namespace
