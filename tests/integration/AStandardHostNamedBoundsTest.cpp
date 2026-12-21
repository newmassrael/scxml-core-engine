// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The signing and sealing machine built with the bounds of its records moved (docs/adr/0109, D17): the
// fixture static_host_cose generated with `--limit cose_payload=8192` and its neighbours by
// `tests/CMakeLists.txt`, into a directory and an executable of their own. The reference host's COSE feature
// is given the machine's `StaticHostCoseLimits`, the constants the build resolved, and the machine signs a
// payload at the moved bound and verifies the object, and seals a plaintext at the moved bound and opens it.
// The Rust twin is a_build_with_larger_bounds_signs_and_seals_at_them_through_its_host
// (backends/rust/scenarios/tests/host_features.rs). The reference host itself judges an HTTP exchange by the
// named bounds it is given (docs/adr/0150, D1), whose Rust twin is
// a_build_moves_the_http_bounds_and_the_host_judges_by_them (backends/rust/host-features/tests/host.rs).

#include "common/Latin1Bytes.h"
#include "common/SceClock.h"
#include "core/StatePolicyConcepts.h"
#include "host/CoseHost.h"
#include "host/SodiumCoseCrypto.h"
#include "host/StandardHost.h"
#include "integration/StandardHostScenarioReplay.h"
#include "static_host_cose_sm.h"
#include "static_host_cose_sm_saved.h"

#include <cstddef>
#include <cstdint>
#include <gtest/gtest.h>
#include <memory>
#include <nlohmann/json.hpp>
#include <optional>
#include <string>
#include <utility>
#include <vector>

namespace SCE::Tests {

namespace {

using json = nlohmann::json;
namespace host = SCE::StandardHost;
namespace large = SCE::Generated::static_host_cose;
using Machine = large::static_host_cose;

constexpr int kSettleTicks = 5;

/// Run @p machine until what it was handed is taken: a round of its scheduler's ticks where it keeps one, a
/// step otherwise.
template <typename Settled> void settle(Settled &machine) {
    if constexpr (::SCE::Core::NeedsEventSchedulerTrait<typename Settled::PolicyType>::value) {
        for (int round = 0; round < kSettleTicks; ++round) {
            machine.tick();
        }
    } else {
        machine.step();
    }
}

/// Raise @p event with @p data on @p machine, run it to completion, and answer what the machine publishes.
json told(Machine &machine, const std::string &event, const json &data) {
    EXPECT_TRUE(machine.resolveEventByName(event).has_value()) << "the machine's events do not match " << event;
    machine.raiseExternal(event, data.dump());
    settle(machine);
    return json::parse(machine.saveAt(0).toJson()).at("variables");
}

/// The bytes of a byte string the machine publishes, as its Latin-1 text.
size_t bytesOf(const json &text) {
    std::vector<uint8_t> bytes;
    EXPECT_EQ(Latin1Bytes::bytesOf(text.get<std::string>(), bytes), "") << "a byte string is its Latin-1 text";
    return bytes.size();
}

/// A transport that answers every exchange `200` with the header lines and the body it holds, and counts the
/// exchanges it was asked.
class Answering : public host::Transport {
public:
    Answering(std::vector<host::HttpHeader> headers, std::string body)
        : headers_(std::move(headers)), body_(std::move(body)) {}

    host::Exchange exchange(const host::HttpRequest &) override {
        ++asked;
        host::Exchange answered;
        answered.kind = host::Exchange::Kind::Response;
        answered.response.status = 200;
        answered.response.headers = headers_;
        answered.response.body = body_;
        return answered;
    }

    int asked = 0;

private:
    std::vector<host::HttpHeader> headers_;
    std::string body_;
};

/// A `GET` of @p url with the header lines @p headers and the body @p body.
host::Params get(const std::string &url, const std::string &headers, const std::string &body) {
    return {{"method", "GET"}, {"url", url}, {"headers", headers}, {"body", body}};
}

/// What @p reference answers a fetch of @p params with: the result record, or nothing for a refusal.
std::optional<json> fetch(host::ReferenceHost &reference, const host::Params &params) {
    const std::optional<host::Outcome> outcome =
        reference.start("sce-host-http-fetch", host::Invocation{"session", "fetch", 1, std::nullopt}, params);
    EXPECT_TRUE(outcome.has_value()) << "a standard type is served";
    if (!outcome || outcome->kind == host::Outcome::Kind::Refuse) {
        return std::nullopt;
    }
    EXPECT_EQ(outcome->kind, host::Outcome::Kind::Done);
    return json::parse(outcome->data);
}

/// The bounds the build gave the machine's records, as the machine declares them.
host::NamedBounds buildBounds() {
    host::NamedBounds bounds;
    bounds.cosePayload = large::StaticHostCoseLimits::COSE_PAYLOAD;
    bounds.coseSigned = large::StaticHostCoseLimits::COSE_SIGNED;
    bounds.cosePlaintext = large::StaticHostCoseLimits::COSE_PLAINTEXT;
    bounds.coseSealed = large::StaticHostCoseLimits::COSE_SEALED;
    bounds.macMessage = large::StaticHostCoseLimits::MAC_MESSAGE;
    bounds.randomBytes = large::StaticHostCoseLimits::RANDOM_BYTES;
    return bounds;
}

}  // namespace

/// docs/adr/0109, D17: the machine built with its records' bounds moved signs and seals at them through a
/// host given the build's constants.
TEST(AStandardHostNamedBounds, ABuildWithLargerBoundsSignsAndSealsAtThemThroughItsHost) {
    const host::NamedBounds bounds = buildBounds();
    ASSERT_EQ(bounds.cosePayload, 8192u) << "the machine was built with its bounds moved";
    ASSERT_EQ(bounds.coseSigned, 8448u);
    ASSERT_EQ(bounds.cosePlaintext, 8448u);
    ASSERT_EQ(bounds.coseSealed, 8576u);

    host::ScriptedClock clock;
    HostScenario::ScriptTransport transport;
    host::SodiumCoseCrypto crypto;
    host::CoseFeature cose{crypto, bounds};
    host::ReferenceHost reference{clock, transport};
    ASSERT_TRUE(reference.addFeature(cose));
    ASSERT_TRUE(cose.setSigningKeys(
        {{"k", HostScenario::bytesOfHex("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60").value()}}));
    ASSERT_TRUE(cose.setSealingKeys(
        {{"box",
          HostScenario::bytesOfHex("000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f").value()}}));
    cose.setTrustSets({{"mine", {"k"}}});

    Machine machine;
    host::serve(machine, reference);
    machine.setClock(std::make_shared<SCE::ManualClock>(0));
    ASSERT_EQ(machine.initialize(), std::nullopt);
    settle(machine);

    const std::string payload(bounds.cosePayload, 'p');
    const json signedVariables =
        told(machine, "host.cose.sign1.request", {{"key_id", "k"}, {"payload", payload}, {"external_aad", ""}});
    ASSERT_EQ(signedVariables.at("outcome"), "done") << signedVariables.dump();
    const json object = signedVariables.at("signed_object");
    EXPECT_GT(bytesOf(object), bounds.cosePayload);
    EXPECT_LE(bytesOf(object), bounds.coseSigned);
    const json verified =
        told(machine, "host.cose.verify1.request", {{"trust_set", "mine"}, {"cose", object}, {"external_aad", ""}});
    EXPECT_EQ(verified.at("outcome"), "done") << verified.dump();
    EXPECT_EQ(verified.at("valid"), true);
    EXPECT_EQ(verified.at("signer"), "k");
    EXPECT_EQ(verified.at("payload"), payload);

    const std::string plaintext(bounds.cosePlaintext, 'q');
    const json sealedVariables = told(machine, "host.cose.encrypt0.request",
                                      {{"key_id", "box"}, {"plaintext", plaintext}, {"external_aad", ""}});
    ASSERT_EQ(sealedVariables.at("outcome"), "done") << sealedVariables.dump();
    EXPECT_GT(bytesOf(sealedVariables.at("sealed_object")), bounds.cosePlaintext);
    EXPECT_LE(bytesOf(sealedVariables.at("sealed_object")), bounds.coseSealed);
    const json opened = told(machine, "cose.held.open", {{"key_id", "box"}, {"external_aad", ""}});
    EXPECT_EQ(opened.at("outcome"), "done") << opened.dump();
    EXPECT_EQ(opened.at("opened"), true);
    EXPECT_EQ(opened.at("plaintext"), plaintext);
}

/// docs/adr/0150, D1: the host judges an exchange by the named bounds of its records as the build resolved
/// them, given as NamedBounds, in place of numbers of its own. A body of 20000 bytes, past the library's
/// `http_response_body` of 16384, fails `response_too_large` at the library's numbers and is answered whole
/// by a host given 65536; so are header lines past `http_response_headers`; and a request past `http_url`,
/// `http_request_headers` or `http_request_body` is refused at the library's numbers and sent at the moved
/// ones.
TEST(AStandardHostNamedBounds, ABuildMovesTheHttpBoundsAndTheHostJudgesByThem) {
    const std::string url = "https://api.example.com/items";
    const std::string body(20000, 'b');
    const host::HttpHeader line{"X-Long", std::string(5000, 'v')};
    host::ScriptedClock clock;

    host::NamedBounds bodyMoved;
    bodyMoved.httpResponseBody = 65536;
    {
        Answering transport{{}, body};
        host::ReferenceHost library{clock, transport};
        const std::optional<json> answered = fetch(library, get(url, "", ""));
        ASSERT_TRUE(answered.has_value());
        EXPECT_EQ(answered->at("error"), "response_too_large") << answered->dump();
        EXPECT_EQ(answered->at("body"), "");
    }
    {
        Answering transport{{}, body};
        host::ReferenceHost moved{clock, transport};
        moved.setNamedBounds(bodyMoved);
        const std::optional<json> answered = fetch(moved, get(url, "", ""));
        ASSERT_TRUE(answered.has_value());
        EXPECT_EQ(answered->at("error"), "") << answered->at("error").dump();
        EXPECT_EQ(answered->at("status"), 200);
        EXPECT_EQ(answered->at("body"), body);
    }

    // Header lines of 5008 bytes, past the library's 4096.
    {
        Answering transport{{line}, body};
        host::ReferenceHost library{clock, transport};
        library.setNamedBounds(bodyMoved);
        const std::optional<json> answered = fetch(library, get(url, "", ""));
        ASSERT_TRUE(answered.has_value());
        EXPECT_EQ(answered->at("error"), "response_too_large");
    }
    {
        Answering transport{{line}, body};
        host::ReferenceHost moved{clock, transport};
        host::NamedBounds headersMoved = bodyMoved;
        headersMoved.httpResponseHeaders = 8192;
        moved.setNamedBounds(headersMoved);
        const std::optional<json> answered = fetch(moved, get(url, "", ""));
        ASSERT_TRUE(answered.has_value());
        EXPECT_EQ(answered->at("error"), "");
        EXPECT_EQ(answered->at("headers").get<std::string>().size(), std::string("x-long: ").size() + 5000);
    }

    // A request one byte past each of its three bounds.
    const std::string longUrl = url + "?q=" + std::string(2049 - url.size() - 3, 'u');
    const std::string longHeaders = "X-Long: " + std::string(2049 - std::string("X-Long: ").size(), 'h');
    const std::string longBody(16385, 'r');
    host::NamedBounds urlMoved;
    urlMoved.httpUrl = 4096;
    host::NamedBounds requestHeadersMoved;
    requestHeadersMoved.httpRequestHeaders = 4096;
    host::NamedBounds requestBodyMoved;
    requestBodyMoved.httpRequestBody = 32768;
    const std::vector<std::pair<host::Params, host::NamedBounds>> requests = {
        {get(longUrl, "", ""), urlMoved},
        {get(url, longHeaders, ""), requestHeadersMoved},
        {get(url, "", longBody), requestBodyMoved},
    };
    for (const auto &[request, bounds] : requests) {
        Answering refusing{{}, "done"};
        host::ReferenceHost library{clock, refusing};
        EXPECT_FALSE(fetch(library, request).has_value());
        EXPECT_EQ(refusing.asked, 0);
        Answering sending{{}, "done"};
        host::ReferenceHost moved{clock, sending};
        moved.setNamedBounds(bounds);
        const std::optional<json> answered = fetch(moved, request);
        ASSERT_TRUE(answered.has_value());
        EXPECT_EQ(answered->at("error"), "");
        EXPECT_EQ(sending.asked, 1);
    }
}

}  // namespace SCE::Tests
