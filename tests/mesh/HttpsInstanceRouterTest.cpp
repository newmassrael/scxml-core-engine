// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The generated C++ router of an instance of an open machine (docs/adr/0181,
// D3, D8 and D9), with its https client over a transport whose server a test
// scripts. One source, compiled against the router generated for `phone` from
// tests/mesh/https_instance/deploy_open.yaml and, with
// SCE_HTTPS_INSTANCE_CLOSED, from deploy_closed.yaml, where the phone runs
// once, and with SCE_HTTPS_INSTANCE_RETRY from deploy_retry.yaml, where it runs
// once under a retry policy.
//
// What it holds the router to, and the change that turns each red:
//
//   1. an open machine's router starts only under an instance id its host
//      gave, one the server would take (red if init() starts without one);
//   2. a fence and the restart of the next incarnation come back to back,
//      and what the fence ended is told as row 20 and never sent again (red
//      if onHttpsFenced keeps a request's correlation or keeps it among the
//      requests the restart sends again);
//   3. every envelope an instance sends names it (red if route_send hands
//      the client the envelope unstamped);
//   4. a machine that runs once refuses an instance id (red if init() starts
//      with one);
//   5. a send its server keeps refusing goes again under the binding's
//      retry policy, counted on from the attempts the client hands it back
//      with, and is row 3 after the last retry (red if the client's
//      hand-back reaches no retry layer, or the layer counts each hand-back
//      as a first failure, docs/adr/0181, D12);
//   6. a send its server answers finally is row 3 after one exchange, and
//      one refused for its credential after one counted retry (red if a
//      final answer or a second refusal of the credential is sent again,
//      docs/adr/0181, D13).

#include "phone_transport.h"

#include "MeshTestUtils.h"
#include "mesh/MeshEnvelopeCodec.h"
#include "mesh/transports/HttpsClient.h"

#include <gtest/gtest.h>

#include <atomic>
#include <chrono>
#include <cstddef>
#include <cstdint>
#include <functional>
#include <mutex>
#include <optional>
#include <string>
#include <thread>
#include <utility>
#include <vector>

namespace {

using namespace std::chrono_literals;
using SCE::Mesh::HttpsExchange;
using SCE::Mesh::HttpsRequest;
using SCE::Mesh::MeshEnvelope;
using SCE::Test::Mesh::TestSenderEngine;
namespace Https = SCE::Mesh::Https;
using Router = SCE::Generated::phone::TransportRouter<TestSenderEngine>;

/// A bearer token, and no installation secret.
class Token : public Https::Credentials {
public:
    std::optional<std::string> bearerToken(const Https::CredentialFor &) override {
        return std::string("token");
    }

    std::optional<Https::InstallSecret> loadInstallSecret(const Https::CredentialFor &) override {
        return std::nullopt;
    }

    bool storeInstallSecret(const Https::CredentialFor &, const Https::InstallSecret &) override {
        return false;
    }
};

/// The mailbox incarnation of the server before the fence, and the one the
/// next join opens.
constexpr const char *kFirstEpoch = "0123456789abcdef0123456789abcdef";
constexpr const char *kNextEpoch = "fedcba9876543210fedcba9876543210";

/// The server of one instance. The first join is offered incarnation 7 in
/// a mailbox of kFirstEpoch, every later one incarnation 8 in a mailbox of
/// kNextEpoch, which the client reads as a server that started again
/// (SCE_MESH.md section 22.4). A poll under an incarnation ends its hold soon
/// with nothing to say. A send waits until the test releases it; the first is
/// answered with the fence (`412`), every later one `200`.
class Server : public SCE::Mesh::HttpsTransport {
public:
    HttpsExchange exchange(const HttpsRequest &request) override {
        if (request.body.empty()) {
            return poll(request);
        }
        for (int i = 0; i < 400 && !released_.load(); ++i) {
            std::this_thread::sleep_for(5ms);
        }
        std::size_t sent = 0;
        {
            std::lock_guard<std::mutex> lock(mutex_);
            bodies_.push_back(request.body);
            sent = bodies_.size();
        }
        return HttpsExchange::response(static_cast<std::uint16_t>(sent == 1 ? 412 : 200), {}, {});
    }

    void release() {
        released_.store(true);
    }

    int joins() const {
        return joins_.load();
    }

    std::vector<std::vector<std::uint8_t>> bodies() const {
        std::lock_guard<std::mutex> lock(mutex_);
        return bodies_;
    }

    bool polledUnder(const std::string &tag) const {
        std::lock_guard<std::mutex> lock(mutex_);
        for (const std::string &under : polled_) {
            if (under == tag) {
                return true;
            }
        }
        return false;
    }

private:
    HttpsExchange poll(const HttpsRequest &request) {
        const std::optional<std::string> under = Https::headerValue(request.headers, "If-Match");
        if (!under) {
            const int join = joins_.fetch_add(1);
            return HttpsExchange::response(
                200,
                {{"ETag", join == 0 ? "\"7\"" : "\"8\""}, {Https::kEpochHeader, join == 0 ? kFirstEpoch : kNextEpoch}},
                {});
        }
        {
            std::lock_guard<std::mutex> lock(mutex_);
            polled_.push_back(*under);
        }
        for (int i = 0; i < 4; ++i) {
            if (request.cancellation != nullptr && request.cancellation->requested()) {
                return HttpsExchange::failed(HttpsExchange::Failure::Other, "cancelled");
            }
            std::this_thread::sleep_for(5ms);
        }
        return HttpsExchange::response(200, {{Https::kEpochHeader, *under == "\"7\"" ? kFirstEpoch : kNextEpoch}}, {});
    }

    mutable std::mutex mutex_;
    std::atomic<bool> released_{false};
    std::atomic<int> joins_{0};
    std::vector<std::vector<std::uint8_t>> bodies_;
    std::vector<std::string> polled_;
};

// What the routers that carry a send read of it: the router of a closed
// machine starts once and carries nothing, so its one test reads none of these.
#if !defined(SCE_HTTPS_INSTANCE_CLOSED)
/// Whether `done` holds within five seconds.
bool waitFor(const std::function<bool()> &done) {
    const auto until = std::chrono::steady_clock::now() + 5s;
    while (std::chrono::steady_clock::now() < until) {
        if (done()) {
            return true;
        }
        std::this_thread::sleep_for(5ms);
    }
    return done();
}

/// How many `error.communication` events the machine was told whose data
/// holds both `reason` and `field`.
std::size_t raised(TestSenderEngine &sender, const std::string &reason, const std::string &field) {
    std::lock_guard<std::mutex> lock(sender.received_.m);
    std::size_t count = 0;
    for (const auto &event : sender.received_.events) {
        if (event.type == "error.communication" && event.data.find(reason) != std::string::npos &&
            event.data.find(field) != std::string::npos) {
            ++count;
        }
    }
    return count;
}

/// The envelopes of a request body, each decoded.
std::vector<MeshEnvelope> envelopesOf(const std::vector<std::uint8_t> &body) {
    std::vector<std::pair<std::size_t, std::size_t>> items;
    std::size_t at = 0;
    EXPECT_TRUE(Https::splitCborSequence(body.data(), body.size(), items, at));
    std::vector<MeshEnvelope> envelopes;
    for (const auto &item : items) {
        MeshEnvelope env;
        EXPECT_TRUE(SCE::Mesh::decodeEnvelope(body.data() + item.first, item.second, env));
        envelopes.push_back(std::move(env));
    }
    return envelopes;
}
#endif

#if defined(SCE_HTTPS_INSTANCE_RETRY)

/// The server of a machine that runs once and whose sends it never takes:
/// the nth exchange that carries something is answered as `answer(n)` says,
/// from 1. A poll ends its hold soon with nothing to say.
class Refusing : public SCE::Mesh::HttpsTransport {
public:
    explicit Refusing(std::function<HttpsExchange(std::size_t)> answer) : answer_(std::move(answer)) {}

    HttpsExchange exchange(const HttpsRequest &request) override {
        if (request.body.empty()) {
            for (int i = 0; i < 4; ++i) {
                if (request.cancellation != nullptr && request.cancellation->requested()) {
                    return HttpsExchange::failed(HttpsExchange::Failure::Other, "cancelled");
                }
                std::this_thread::sleep_for(5ms);
            }
            return HttpsExchange::response(200, {{Https::kEpochHeader, kFirstEpoch}}, {});
        }
        std::size_t sent = 0;
        {
            std::lock_guard<std::mutex> lock(mutex_);
            bodies_.push_back(request.body);
            sent = bodies_.size();
        }
        return answer_(sent);
    }

    std::vector<std::vector<std::uint8_t>> bodies() const {
        std::lock_guard<std::mutex> lock(mutex_);
        return bodies_;
    }

private:
    std::function<HttpsExchange(std::size_t)> answer_;
    mutable std::mutex mutex_;
    std::vector<std::vector<std::uint8_t>> bodies_;
};

/// One send of the router's to `#cloud` over a server that answers as
/// `answer` says, until a row gives it up and long enough after for one more
/// exchange to carry it, were one made: what the machine was told, and what
/// the exchanges that carried it carried, each the same envelope.
struct GivenUp {
    TestSenderEngine sender;
    std::vector<std::vector<std::uint8_t>> bodies;
};

void giveUp(GivenUp &out, std::function<HttpsExchange(std::size_t)> answer) {
    Refusing server(std::move(answer));
    Token token;
    Router router({&out.sender}, Https::ClientHost(&server, &token));
    ASSERT_TRUE(router.init());
    ASSERT_TRUE(static_cast<bool>(out.sender.mesh_send_cb_));
    ASSERT_TRUE(out.sender.mesh_send_cb_("#cloud", "note", "", "", ""));
    TestSenderEngine &sender = out.sender;
    ASSERT_TRUE(
        waitFor([&sender] { return raised(sender, "deliveryExhausted", "") + raised(sender, "sendFailed", "") >= 1; }));
    std::this_thread::sleep_for(200ms);
    router.shutdown();
    out.bodies = server.bodies();
    ASSERT_FALSE(out.bodies.empty());
    const auto first = envelopesOf(out.bodies[0]);
    ASSERT_EQ(first.size(), 1u);
    for (const auto &body : out.bodies) {
        const auto carried = envelopesOf(body);
        ASSERT_EQ(carried.size(), 1u);
        EXPECT_EQ(carried[0].id, first[0].id) << "a retry is the same envelope";
    }
}

// docs/adr/0181, D12: a send its server refuses for its credential and then
// cannot be reached for comes back to the router each time with the attempts
// it was offered with, the client's one retry after the refusal among them.
// The router's retry layer counts on from them, sends it again after the
// policy's waits, and after its last retry (max_retries 2) raises row 3 with
// three attempts made, the send carried three times and never again, and no
// row 2.
TEST(HttpsRetryRouter, ASendItsServerKeepsRefusingRunsOutOfItsRetries) {
    GivenUp given;
    giveUp(given, [](std::size_t sent) {
        return sent == 1 ? HttpsExchange::response(401, {}, {})
                         : HttpsExchange::failed(HttpsExchange::Failure::Connect, "refused");
    });
    EXPECT_EQ(raised(given.sender, "deliveryExhausted", "\"attempts\":3"), 1u);
    EXPECT_EQ(raised(given.sender, "deliveryExhausted", ""), 1u);
    EXPECT_EQ(raised(given.sender, "sendFailed", ""), 0u);
    EXPECT_EQ(given.bodies.size(), 3u) << "the send went again other than under the policy";
}

// docs/adr/0181, D13 (RFC 9110 section 15.5): a `404` is the server's final
// answer, so the send is row 3 after the one exchange that carried it, with
// that one attempt, the retry policy notwithstanding. Red if the client hands
// a final answer back to be sent again, or the router retries a refusal.
TEST(HttpsRetryRouter, ASendItsServerAnswersFinallyIsGivenUpAfterOneExchange) {
    GivenUp given;
    giveUp(given, [](std::size_t) { return HttpsExchange::response(404, {}, {}); });
    EXPECT_EQ(raised(given.sender, "deliveryExhausted", "\"attempts\":1"), 1u);
    EXPECT_EQ(raised(given.sender, "deliveryExhausted", ""), 1u);
    EXPECT_EQ(raised(given.sender, "sendFailed", ""), 0u);
    EXPECT_EQ(given.bodies.size(), 1u) << "a final answer was asked again";
}

// docs/adr/0181, D13 (RFC 9110 section 15.5.2): a credential that stays wrong
// is refused at every exchange. The client sends the send once more under the
// credential as it stands, that send counted, and the second refusal is
// final: row 3 with two attempts made, under a policy whose two retries are
// not spent, and no third exchange. Red if a refusal of the credential is
// retried under the policy (three attempts), given up at once (one), or
// retried without being counted.
TEST(HttpsRetryRouter, ACredentialThatStaysWrongEndsTheSendAfterOneCountedRetry) {
    GivenUp given;
    giveUp(given, [](std::size_t) { return HttpsExchange::response(401, {}, {}); });
    EXPECT_EQ(raised(given.sender, "deliveryExhausted", "\"attempts\":2"), 1u);
    EXPECT_EQ(raised(given.sender, "deliveryExhausted", ""), 1u);
    EXPECT_EQ(raised(given.sender, "sendFailed", ""), 0u);
    EXPECT_EQ(given.bodies.size(), 2u) << "the send and its one retry";
}

#elif !defined(SCE_HTTPS_INSTANCE_CLOSED)

// docs/adr/0181, D3: the router of an open machine does not start with no
// instance id, or with one the server would refuse, before any exchange
// posts under it.
TEST(HttpsInstanceRouter, StartsOnlyUnderAnInstanceIdItsHostGave) {
    Server server;
    Token token;
    const std::vector<std::optional<std::string>> refused = {std::nullopt, std::string("a b"), std::string(65, 'a')};
    for (const std::optional<std::string> &id : refused) {
        TestSenderEngine sender;
        Https::ClientHost host(&server, &token);
        host.instance = id;
        Router router({&sender}, host);
        EXPECT_FALSE(router.init()) << (id ? *id : std::string("no id"));
    }
    EXPECT_EQ(server.joins(), 0) << "no exchange posted under a refused id";
}

// docs/adr/0181, D8 and D9: a fence and the next incarnation's restart back
// to back. The request and the notice the fence ended are each told as row
// 20, the request by the id its reply is correlated by and the notice by its
// envelope id; the request's correlation is forgotten, and the restart sends
// neither again. Every envelope that left named the instance.
TEST(HttpsInstanceRouter, AFenceIsRowTwentyForWhatItEndedAndTheRestartSendsNoneOfItAgain) {
    Server server;
    Token token;
    TestSenderEngine sender;
    Https::ClientHost host(&server, &token);
    host.instance = std::string("a1");
    Router router({&sender}, host);
    ASSERT_TRUE(router.init());
    ASSERT_TRUE(waitFor([&server] { return server.joins() >= 1; }));
    ASSERT_TRUE(static_cast<bool>(sender.mesh_send_cb_));
    ASSERT_TRUE(sender.mesh_send_cb_("#cloud", "note", "", "", ""));
    ASSERT_TRUE(sender.mesh_send_cb_("#cloud", "service.request.look", "", "", ""));
    EXPECT_EQ(router.pending_client_rpc_size(), 1u);
    server.release();
    ASSERT_TRUE(waitFor([&server] { return server.joins() >= 2 && server.polledUnder("\"8\""); }));
    ASSERT_TRUE(waitFor([&sender] { return raised(sender, "outcomeUnknown", "") >= 2; }));
    // Long enough for the send lane to carry anything the restart handed it.
    std::this_thread::sleep_for(200ms);
    router.shutdown();

    const auto bodies = server.bodies();
    ASSERT_EQ(bodies.size(), 1u) << "an envelope the fence ended was sent again";
    EXPECT_EQ(raised(sender, "outcomeUnknown", "\"invoke_id\""), 1u);
    EXPECT_EQ(raised(sender, "outcomeUnknown", "\"envelope_id\""), 1u);
    EXPECT_EQ(raised(sender, "outcomeUnknown", ""), 2u);
    EXPECT_EQ(router.pending_client_rpc_size(), 0u) << "the request's correlation is forgotten";
    const auto carried = envelopesOf(bodies[0]);
    ASSERT_FALSE(carried.empty());
    for (const MeshEnvelope &env : carried) {
        EXPECT_EQ(env.instance, std::optional<std::string>("a1")) << env.type;
    }
}

#else

// docs/adr/0181, D3: the router of a machine that runs once refuses an
// instance id its host gives it, and starts without one.
TEST(HttpsOnceRouter, RefusesAnInstanceIdAndStartsWithoutOne) {
    Server server;
    Token token;
    {
        TestSenderEngine sender;
        Https::ClientHost host(&server, &token);
        host.instance = std::string("a1");
        Router router({&sender}, host);
        EXPECT_FALSE(router.init());
    }
    EXPECT_EQ(server.joins(), 0);
    TestSenderEngine sender;
    Router router({&sender}, Https::ClientHost(&server, &token));
    EXPECT_TRUE(router.init());
    router.shutdown();
}

#endif

}  // namespace
