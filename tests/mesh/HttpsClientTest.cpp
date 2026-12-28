// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The client of the https binding (docs/adr/0107, D2;
// sce/include/mesh/transports/HttpsClient.h), held to the binding's semantics
// with no network: the wire's helpers on their own, and the client against a
// mailbox in this process (https_kit/Mailbox.h) or a transport whose answers a
// test scripts. The adapters are held to the wire over real sockets by the
// conformance kit (https_kit/HttpsKit.h).

#include "https_kit/Mailbox.h"

#include "mesh/MeshEnvelopeCodec.h"
#include "mesh/transports/HttpsClient.h"

#include <gtest/gtest.h>

#include <nlohmann/json.hpp>

#include <algorithm>
#include <array>
#include <atomic>
#include <chrono>
#include <condition_variable>
#include <cstdint>
#include <cstdio>
#include <fstream>
#include <functional>
#include <mutex>
#include <optional>
#include <sstream>
#include <string>
#include <thread>
#include <vector>

namespace {

using namespace std::chrono_literals;
using SCE::Mesh::CommunicationError;
using SCE::Mesh::HttpsExchange;
using SCE::Mesh::HttpsRequest;
using SCE::Mesh::HttpsTransport;
using SCE::Mesh::MeshEnvelope;
using SCE::Mesh::ReasonCode;
namespace Https = SCE::Mesh::Https;
namespace Kit = SCE::Mesh::HttpsKit;

MeshEnvelope envelope(const std::string &type, std::uint8_t tag) {
    MeshEnvelope env;
    env.id[0] = tag;
    env.id[15] = 0x7a;
    env.source = "cloud";
    env.type = type;
    return env;
}

/// Bearer tokens and an installation secret kept in memory, with every name
/// a credential was asked for.
class MemoryCredentials : public Https::Credentials {
public:
    explicit MemoryCredentials(std::string token) : token_(std::move(token)) {}

    std::optional<std::string> bearerToken(const Https::CredentialFor &named) override {
        std::lock_guard<std::mutex> lock(mutex_);
        asked_.push_back(named);
        return token_;
    }

    std::optional<Https::InstallSecret> loadInstallSecret(const Https::CredentialFor &named) override {
        std::lock_guard<std::mutex> lock(mutex_);
        asked_.push_back(named);
        return secret_;
    }

    bool storeInstallSecret(const Https::CredentialFor &named, const Https::InstallSecret &secret) override {
        std::lock_guard<std::mutex> lock(mutex_);
        asked_.push_back(named);
        secret_ = secret;
        ++stores_;
        return true;
    }

    int stores() const {
        std::lock_guard<std::mutex> lock(mutex_);
        return stores_;
    }

    /// Every name a credential was asked for, in order.
    std::vector<Https::CredentialFor> asked() const {
        std::lock_guard<std::mutex> lock(mutex_);
        return asked_;
    }

private:
    std::string token_;
    mutable std::mutex mutex_;
    std::optional<Https::InstallSecret> secret_;
    int stores_ = 0;
    std::vector<Https::CredentialFor> asked_;
};

/// How Observed::order_ names a restart.
constexpr const char *kRestarted = "(restarted)";

/// What the client told the router, observed by a test.
class Observed {
public:
    Https::ClientEvents events() {
        Https::ClientEvents e;
        e.receive = [this](MeshEnvelope env) {
            std::lock_guard<std::mutex> lock(mutex_);
            order_.push_back(env.type);
            received_.push_back(std::move(env));
            changed_.notify_all();
        };
        e.restarted = [this] {
            std::lock_guard<std::mutex> lock(mutex_);
            order_.push_back(kRestarted);
            ++restarted_;
            changed_.notify_all();
        };
        e.ready = [this] {
            std::lock_guard<std::mutex> lock(mutex_);
            ++ready_;
            changed_.notify_all();
        };
        e.notReady = [this](CommunicationError err) {
            std::lock_guard<std::mutex> lock(mutex_);
            not_ready_.push_back(std::move(err));
            changed_.notify_all();
        };
        e.fault = [this](CommunicationError err) {
            std::lock_guard<std::mutex> lock(mutex_);
            faults_.push_back(std::move(err));
            changed_.notify_all();
        };
        e.fenced = [this](std::vector<MeshEnvelope> envs) {
            std::lock_guard<std::mutex> lock(mutex_);
            fenced_.push_back(std::move(envs));
            changed_.notify_all();
        };
        return e;
    }

    /// What the client handed back to a router that takes it
    /// (ClientEvents::unsent).
    struct Unsent {
        MeshEnvelope env;
        SCE::Mesh::RetryAttempts attempts;
        std::string words;
    };

    /// events(), and what the client hands back taken, as a router with a
    /// retry policy takes it.
    Https::ClientEvents eventsTakingUnsent() {
        Https::ClientEvents e = events();
        e.unsent = [this](MeshEnvelope env, SCE::Mesh::RetryAttempts attempts, std::string words) {
            std::lock_guard<std::mutex> lock(mutex_);
            unsent_.push_back(Unsent{std::move(env), attempts, std::move(words)});
            changed_.notify_all();
        };
        return e;
    }

    /// Wait until `done` holds, at most `bound`. Whether it held. Asked again
    /// at every event and every 20 ms, since a predicate may read the mailbox,
    /// which tells this object nothing.
    bool waitFor(const std::function<bool()> &done, std::chrono::milliseconds bound = 5000ms) {
        const auto until = std::chrono::steady_clock::now() + bound;
        std::unique_lock<std::mutex> lock(mutex_);
        while (!done()) {
            if (std::chrono::steady_clock::now() >= until) {
                return false;
            }
            changed_.wait_for(lock, 20ms);
        }
        return true;
    }

    // Read under the lock by the predicates above, and by a test after it
    // stopped the client.
    std::vector<MeshEnvelope> received_;
    /// What reached the router in order: each envelope's type, and
    /// kRestarted for each restart.
    std::vector<std::string> order_;
    int restarted_ = 0;
    int ready_ = 0;
    std::vector<CommunicationError> not_ready_;
    std::vector<CommunicationError> faults_;
    /// What each fence told, in order.
    std::vector<std::vector<MeshEnvelope>> fenced_;
    /// What was handed back, in order, under eventsTakingUnsent().
    std::vector<Unsent> unsent_;

    std::size_t faultsOf(ReasonCode reason) const {
        std::size_t n = 0;
        for (const auto &f : faults_) {
            n += f.reason == reason ? 1 : 0;
        }
        return n;
    }

private:
    std::mutex mutex_;
    std::condition_variable changed_;
};

Https::ClientConfig config(Https::Authenticator authenticator = Https::Authenticator::Bearer) {
    Https::ClientConfig c;
    c.base_url = "https://cloud.example/api/";
    c.client = "phone";
    c.peer = "cloud";
    c.target = "#cloud";
    c.authenticator = authenticator;
    c.hold = 200ms;
    return c;
}

/// A poll answered `200` after a short wait, as by a server whose hold ended
/// with nothing to say; one the client cancels ends at once.
HttpsExchange anEmptyHold(const HttpsRequest &request) {
    for (int i = 0; i < 4; ++i) {
        if (request.cancellation != nullptr && request.cancellation->requested()) {
            return HttpsExchange::failed(HttpsExchange::Failure::Other, "cancelled");
        }
        std::this_thread::sleep_for(5ms);
    }
    return HttpsExchange::response(200, {}, {});
}

/// When each exchange a script answers began, read by a test.
class Starts {
public:
    std::size_t mark() {
        std::lock_guard<std::mutex> lock(mutex_);
        at_.push_back(std::chrono::steady_clock::now());
        return at_.size();
    }

    std::vector<std::chrono::steady_clock::time_point> at() const {
        std::lock_guard<std::mutex> lock(mutex_);
        return at_;
    }

private:
    mutable std::mutex mutex_;
    std::vector<std::chrono::steady_clock::time_point> at_;
};

/// A transport whose answers a test writes: a poll (an empty body) and a
/// send each have a script. A poll that has no script is anEmptyHold.
class Scripted : public HttpsTransport {
public:
    std::function<HttpsExchange(const HttpsRequest &)> onPoll;
    std::function<HttpsExchange(const HttpsRequest &, int)> onSend;

    HttpsExchange exchange(const HttpsRequest &request) override {
        if (request.body.empty()) {
            if (onPoll) {
                return onPoll(request);
            }
            return anEmptyHold(request);
        }
        int attempt = 0;
        {
            std::lock_guard<std::mutex> lock(mutex_);
            attempt = ++sends_;
            bodies_.push_back(request.body);
        }
        return onSend(request, attempt);
    }

    std::vector<std::vector<std::uint8_t>> bodies() const {
        std::lock_guard<std::mutex> lock(mutex_);
        return bodies_;
    }

private:
    mutable std::mutex mutex_;
    int sends_ = 0;
    std::vector<std::vector<std::uint8_t>> bodies_;
};

std::size_t envelopesIn(const std::vector<std::uint8_t> &body) {
    std::vector<std::pair<std::size_t, std::size_t>> items;
    std::size_t at = 0;
    EXPECT_TRUE(Https::splitCborSequence(body.data(), body.size(), items, at));
    return items.size();
}

/// `seconds` since the Unix epoch as an IMF-fixdate (RFC 9110 section 5.6.7):
/// the civil date of a day count by Hinnant's `civil_from_days`.
std::string imfFixdate(std::int64_t seconds) {
    static constexpr std::array<const char *, 7> kDays = {"Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"};
    static constexpr std::array<const char *, 12> kMonths = {"Jan", "Feb", "Mar", "Apr", "May", "Jun",
                                                             "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"};
    const std::int64_t days = seconds / 86400;
    const std::int64_t rest = seconds % 86400;
    const std::int64_t z = days + 719468;
    const std::int64_t era = (z >= 0 ? z : z - 146096) / 146097;
    const std::int64_t doe = z - era * 146097;
    const std::int64_t yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    const std::int64_t doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    const std::int64_t mp = (5 * doy + 2) / 153;
    const std::int64_t day = doy - (153 * mp + 2) / 5 + 1;
    const std::int64_t month = mp < 10 ? mp + 3 : mp - 9;
    const std::int64_t year = yoe + era * 400 + (month <= 2 ? 1 : 0);
    std::array<char, 40> text{};
    std::snprintf(text.data(), text.size(), "%s, %02d %s %04d %02d:%02d:%02d GMT",
                  kDays[static_cast<std::size_t>(days % 7)], static_cast<int>(day),
                  kMonths[static_cast<std::size_t>(month - 1)], static_cast<int>(year), static_cast<int>(rest / 3600),
                  static_cast<int>(rest / 60 % 60), static_cast<int>(rest % 60));
    return std::string(text.data());
}

/// The value of the first header of `request` named `name`, empty when there
/// is none.
std::string fieldOf(const HttpsRequest &request, const char *name) {
    return Https::headerValue(request.headers, name).value_or("");
}

/// The requests a scripted transport was given, kept for a test to read.
class Requests {
public:
    std::size_t keep(const HttpsRequest &request) {
        std::lock_guard<std::mutex> lock(mutex_);
        HttpsRequest kept;
        kept.url = request.url;
        kept.headers = request.headers;
        kept.body = request.body;
        kept.timeout = request.timeout;
        kept_.push_back(std::move(kept));
        return kept_.size();
    }

    std::vector<HttpsRequest> all() const {
        std::lock_guard<std::mutex> lock(mutex_);
        return kept_;
    }

private:
    mutable std::mutex mutex_;
    std::vector<HttpsRequest> kept_;
};

// ── The wire ──

TEST(HttpsWire, ExchangePathIsTheBaseThenVersionThenClient) {
    EXPECT_EQ(Https::exchangeUrl("https://h.example/api/", "phone"), "https://h.example/api/sce-mesh/1/phone");
    EXPECT_EQ(Https::exchangeUrl("https://h.example", "phone"), "https://h.example/sce-mesh/1/phone");
}

// docs/adr/0113, D2: an instance of an open machine posts under the pair.
// Red if exchangeUrl drops the instance or puts it anywhere but last.
TEST(HttpsWire, AnInstancePostsUnderThePairOfItsMachineAndItself) {
    EXPECT_EQ(Https::exchangeUrl("https://h.example/api/", "phone", std::string("a1")),
              "https://h.example/api/sce-mesh/1/phone/a1");
    EXPECT_EQ(Https::exchangeUrl("https://h.example", "phone", std::nullopt), "https://h.example/sce-mesh/1/phone");
}

// docs/adr/0181, D3: the C++ rule of an instance id answers every id of the
// corpus the Rust rule answers too (backends/rust/mesh/tests/instance_ids.rs).
// Red if isInstanceId's length or its set of characters moves without the
// corpus.
TEST(HttpsWire, EveryIdOfTheInstanceIdCorpusIsAnsweredAsItSays) {
    std::ifstream in(SCE_HTTPS_INSTANCE_IDS_PATH);
    ASSERT_TRUE(in.is_open()) << SCE_HTTPS_INSTANCE_IDS_PATH;
    std::stringstream text;
    text << in.rdbuf();
    const nlohmann::json corpus = nlohmann::json::parse(text.str());
    const nlohmann::json &cases = corpus.at("cases");
    ASSERT_FALSE(cases.empty());
    for (const nlohmann::json &item : cases) {
        const std::string id = item.at("id").get<std::string>();
        EXPECT_EQ(Https::isInstanceId(id), item.at("valid").get<bool>()) << id;
    }
    EXPECT_TRUE(Https::isInstanceId(std::string(Https::kMaxInstanceIdChars, 'a')));
    EXPECT_FALSE(Https::isInstanceId(std::string(Https::kMaxInstanceIdChars + 1, 'a')));
}

// docs/adr/0181, D3: a drawn id is 22 characters of base64url, always an
// instance id, and another each time. Red if drawInstanceId draws fewer bytes,
// pads, or writes the standard alphabet.
TEST(HttpsWire, ADrawnInstanceIdIsAlwaysOneAndDrawnAfresh) {
    const auto a = Https::drawInstanceId();
    const auto b = Https::drawInstanceId();
    ASSERT_TRUE(a.has_value());
    ASSERT_TRUE(b.has_value());
    EXPECT_EQ(a->size(), 22u);
    EXPECT_TRUE(Https::isInstanceId(*a)) << *a;
    EXPECT_TRUE(Https::isInstanceId(*b)) << *b;
    EXPECT_NE(*a, *b);
}

// docs/adr/0113, D4: an incarnation travels as a strong entity tag of its
// digits, and is read back only from that form. Red if incarnationOf takes a
// weak tag, a list, a tag without its quotes or digits it cannot hold.
TEST(HttpsWire, AnIncarnationIsAStrongEntityTagOfItsDigits) {
    EXPECT_EQ(Https::entityTag(7), "\"7\"");
    EXPECT_EQ(Https::incarnationOf("\"7\""), std::optional<std::uint64_t>(7));
    EXPECT_EQ(Https::incarnationOf(" \"18446744073709551615\" "), std::optional<std::uint64_t>(UINT64_MAX));
    EXPECT_EQ(Https::incarnationOf(Https::entityTag(42)), std::optional<std::uint64_t>(42));
    EXPECT_FALSE(Https::incarnationOf("W/\"7\"").has_value());
    EXPECT_FALSE(Https::incarnationOf("7").has_value());
    EXPECT_FALSE(Https::incarnationOf("\"7\", \"8\"").has_value());
    EXPECT_FALSE(Https::incarnationOf("*").has_value());
    EXPECT_FALSE(Https::incarnationOf("\"\"").has_value());
    EXPECT_FALSE(Https::incarnationOf("\"18446744073709551616\"").has_value());
    EXPECT_FALSE(Https::incarnationOf("\"").has_value());
}

// RFC 9110 section 5.5: a field's value is read without the space around it.
TEST(HttpsWire, AFieldIsReadWithoutTheSpaceAroundIt) {
    EXPECT_EQ(Https::trimField(" \t7 \r\n"), "7");
    EXPECT_EQ(Https::trimField("a b"), "a b");
    EXPECT_EQ(Https::trimField("   "), "");
    EXPECT_EQ(Https::trimField(""), "");
}

TEST(HttpsWire, Base64UrlHasNoPaddingAndTheUrlAlphabet) {
    const std::uint8_t f[] = {'f', 'o', 'o', 'b'};
    EXPECT_EQ(Https::base64url(f, 1), "Zg");
    EXPECT_EQ(Https::base64url(f, 2), "Zm8");
    EXPECT_EQ(Https::base64url(f, 3), "Zm9v");
    EXPECT_EQ(Https::base64url(f, 4), "Zm9vYg");
    const std::uint8_t high[] = {0xfb, 0xff};
    EXPECT_EQ(Https::base64url(high, 2), "-_8");
    const Https::InstallSecret secret{};
    EXPECT_EQ(Https::base64url(secret.data(), secret.size()).size(), 43u);
}

TEST(HttpsWire, ACborSequenceSplitsIntoItsEnvelopes) {
    const auto body = Https::encodeBody({envelope("a", 1), envelope("b", 2), envelope("c", 3)});
    std::vector<std::pair<std::size_t, std::size_t>> items;
    std::size_t at = 0;
    ASSERT_TRUE(Https::splitCborSequence(body.data(), body.size(), items, at));
    ASSERT_EQ(items.size(), 3u);
    MeshEnvelope second;
    ASSERT_TRUE(SCE::Mesh::decodeEnvelope(body.data() + items[1].first, items[1].second, second));
    EXPECT_EQ(second.type, "b");
    EXPECT_EQ(items[2].first + items[2].second, body.size());
}

TEST(HttpsWire, ASequenceThatBreaksNamesWhereAndKeepsWhatCameBefore) {
    auto body = Https::encodeBody({envelope("a", 1)});
    const std::size_t whole = body.size();
    body.push_back(0xa2);  // a map of two pairs, with nothing after its head
    std::vector<std::pair<std::size_t, std::size_t>> items;
    std::size_t at = 0;
    EXPECT_FALSE(Https::splitCborSequence(body.data(), body.size(), items, at));
    EXPECT_EQ(items.size(), 1u);
    EXPECT_EQ(at, whole);
    // A break outside an indefinite item, and a reserved head.
    const std::uint8_t stray[] = {0xff};
    items.clear();
    EXPECT_FALSE(Https::splitCborSequence(stray, 1, items, at));
    const std::uint8_t reserved[] = {0x1c};
    EXPECT_FALSE(Https::splitCborSequence(reserved, 1, items, at));
    // Indefinite text and a nested array are items.
    const std::uint8_t indefinite[] = {0x7f, 0x61, 'a', 0x61, 'b', 0xff, 0x82, 0x01, 0x81, 0x02};
    items.clear();
    ASSERT_TRUE(Https::splitCborSequence(indefinite, sizeof(indefinite), items, at));
    EXPECT_EQ(items.size(), 2u);
}

// RFC 9110 section 10.2.3, as the Rust host core reads it: digits alone are a
// delay, and an HTTP-date is an IMF-fixdate of six words, its last `GMT`, of
// 1970 or later. Red if readRetryAfter takes another form of date, a date
// before 1970, a field out of its range, or digits past 64 bits as a delay.
TEST(HttpsWire, ARetryAfterIsADelayOrAMomentAndNothingElse) {
    using Kind = Https::RetryAfter::Kind;
    const auto delay = Https::readRetryAfter(" 120 ");
    ASSERT_TRUE(delay.has_value());
    EXPECT_EQ(delay->kind, Kind::Delay);
    EXPECT_EQ(delay->seconds, 120u);
    const auto date = Https::readRetryAfter("Sun, 06 Nov 1994 08:49:37 GMT");
    ASSERT_TRUE(date.has_value());
    EXPECT_EQ(date->kind, Kind::Date);
    EXPECT_EQ(date->seconds, 784111777u);
    EXPECT_EQ(imfFixdate(784111777), "Sun, 06 Nov 1994 08:49:37 GMT");
    const auto epoch = Https::readRetryAfter("Thu, 01 Jan 1970 00:00:00 GMT");
    ASSERT_TRUE(epoch.has_value());
    EXPECT_EQ(epoch->seconds, 0u);
    EXPECT_FALSE(Https::readRetryAfter("").has_value());
    EXPECT_FALSE(Https::readRetryAfter("18446744073709551616").has_value());
    EXPECT_FALSE(Https::readRetryAfter("-1").has_value());
    EXPECT_FALSE(Https::readRetryAfter("1.5").has_value());
    EXPECT_FALSE(Https::readRetryAfter("Sunday, 06-Nov-94 08:49:37 GMT").has_value());
    EXPECT_FALSE(Https::readRetryAfter("Sun Nov  6 08:49:37 1994").has_value());
    EXPECT_FALSE(Https::readRetryAfter("Sun, 06 Nov 1994 08:49:37 UTC").has_value());
    EXPECT_FALSE(Https::readRetryAfter("Sun, 06 Nov 1994 08:49:37").has_value());
    EXPECT_FALSE(Https::readRetryAfter("Sun, 06  Nov 1994 08:49:37 GMT").has_value());
    EXPECT_FALSE(Https::readRetryAfter("Wed, 31 Dec 1969 23:59:59 GMT").has_value());
    EXPECT_FALSE(Https::readRetryAfter("Sun, 6 Nov 1994 08:49:37 GMT").has_value());
    EXPECT_FALSE(Https::readRetryAfter("Sun, 06 Now 1994 08:49:37 GMT").has_value());
    EXPECT_FALSE(Https::readRetryAfter("Sun, 32 Nov 1994 08:49:37 GMT").has_value());
    EXPECT_FALSE(Https::readRetryAfter("Sun, 06 Nov 1994 24:00:00 GMT").has_value());
    EXPECT_FALSE(Https::readRetryAfter("Sun, 06 Nov 1994 08:60:00 GMT").has_value());
    EXPECT_FALSE(Https::readRetryAfter("Sun, 06 Nov 1994 08:49 GMT").has_value());
}

TEST(HttpsWire, RetryAfterReadsSecondsAndAnHttpDate) {
    const auto now = std::chrono::system_clock::time_point(std::chrono::seconds(784111777));  // 1994-11-06 08:49:37
    EXPECT_EQ(Https::retryAfter("120", now), std::chrono::milliseconds(120000));
    EXPECT_EQ(Https::retryAfter(" 3 ", now), std::chrono::milliseconds(3000));
    EXPECT_EQ(Https::retryAfter("Sun, 06 Nov 1994 08:50:37 GMT", now), std::chrono::milliseconds(60000));
    EXPECT_EQ(Https::retryAfter("Sun, 06 Nov 1994 08:40:00 GMT", now), std::chrono::milliseconds(0));
    EXPECT_FALSE(Https::retryAfter("soon", now).has_value());
    EXPECT_FALSE(Https::retryAfter("-1", now).has_value());
}

TEST(HttpsWire, NumbersAndHeaderNames) {
    EXPECT_EQ(Https::parseUnsigned("18446744073709551615"), std::optional<std::uint64_t>(UINT64_MAX));
    EXPECT_FALSE(Https::parseUnsigned("18446744073709551616").has_value());
    EXPECT_FALSE(Https::parseUnsigned("").has_value());
    EXPECT_FALSE(Https::parseUnsigned("1a").has_value());
    const std::vector<SCE::Mesh::HttpsHeader> headers = {{"sce-mesh-first", "7"}};
    EXPECT_EQ(Https::headerValue(headers, "Sce-Mesh-First"), std::optional<std::string>("7"));
}

TEST(HttpsWire, TheOperatingSystemDrawsDifferentSecrets) {
    Https::InstallSecret a{};
    Https::InstallSecret b{};
    ASSERT_TRUE(Https::drawInstallSecret(a));
    ASSERT_TRUE(Https::drawInstallSecret(b));
    EXPECT_NE(a, b);
}

TEST(HttpsWire, AnIncarnationIsThirtyTwoLowercaseHexDigitsDrawnAfresh) {
    const auto a = Https::drawEpoch();
    const auto b = Https::drawEpoch();
    ASSERT_TRUE(a.has_value());
    ASSERT_TRUE(b.has_value());
    EXPECT_NE(*a, *b);
    EXPECT_TRUE(Https::isEpoch(*a)) << *a;
    EXPECT_TRUE(Https::isEpoch("0123456789abcdef0123456789abcdef"));
    EXPECT_FALSE(Https::isEpoch("0123456789ABCDEF0123456789abcdef"));
    EXPECT_FALSE(Https::isEpoch("0123456789abcdef0123456789abcde"));
    EXPECT_FALSE(Https::isEpoch("0123456789abcdef0123456789abcdef0"));
    EXPECT_FALSE(Https::isEpoch("0123456789abcdef0123456789abcdeg"));
}

// ── The client against a mailbox ──

TEST(HttpsClient, TheFirstAnsweredExchangeIsReadyAndTheMailboxArrivesOnceInOrder) {
    Kit::Mailbox mailbox(Kit::MailboxOptions{"phone", "token", 2000ms, 1u << 20});
    Kit::LoopbackTransport transport(mailbox);
    MemoryCredentials credentials("token");
    Observed seen;
    Https::Client client(config(), Https::ClientHost{&transport, &credentials}, seen.events());
    ASSERT_TRUE(client.start());
    ASSERT_TRUE(seen.waitFor([&] { return seen.ready_ == 1; }));
    EXPECT_TRUE(client.ready());

    mailbox.post(envelope("service.response.a", 1));
    mailbox.post(envelope("service.response.b", 2));
    ASSERT_TRUE(seen.waitFor([&] { return seen.received_.size() == 2; }));
    EXPECT_EQ(seen.received_[0].type, "service.response.a");
    EXPECT_EQ(seen.received_[1].type, "service.response.b");
    // The next exchange acknowledges both, and the server drops them.
    ASSERT_TRUE(seen.waitFor([&] {
        const auto acks = mailbox.acks();
        return !acks.empty() && acks.back() == 2;
    }));
    client.stop();
    EXPECT_EQ(client.acknowledged(), 2u);
    EXPECT_EQ(seen.received_.size(), 2u);
    EXPECT_EQ(seen.ready_, 1);
    EXPECT_TRUE(seen.not_ready_.empty());
    EXPECT_TRUE(seen.faults_.empty());
}

TEST(HttpsClient, AResponseLostAfterTheServerActedIsCarriedAgainAndDeliveredOnce) {
    Kit::Mailbox mailbox(Kit::MailboxOptions{"phone", "token", 2000ms, 1u << 20});
    Kit::LoopbackTransport transport(mailbox);
    MemoryCredentials credentials("token");
    Observed seen;
    Https::Client client(config(), Https::ClientHost{&transport, &credentials}, seen.events());
    ASSERT_TRUE(client.start());
    ASSERT_TRUE(seen.waitFor([&] { return seen.ready_ == 1; }));

    mailbox.dropAfterActing(1);
    mailbox.post(envelope("service.response.once", 1));
    ASSERT_TRUE(seen.waitFor([&] { return seen.received_.size() == 1 && seen.ready_ == 2; }));
    // A later exchange carries nothing more.
    mailbox.post(envelope("service.response.next", 2));
    ASSERT_TRUE(seen.waitFor([&] { return seen.received_.size() == 2; }));
    client.stop();
    ASSERT_EQ(seen.received_.size(), 2u);
    EXPECT_EQ(seen.received_[0].type, "service.response.once");
    EXPECT_EQ(seen.received_[1].type, "service.response.next");
    // The lost response is section 16.7 row 1, once, for its one edge, and
    // the same mailbox carried what it held: no restart.
    ASSERT_EQ(seen.not_ready_.size(), 1u);
    EXPECT_EQ(seen.not_ready_[0].reason, ReasonCode::TransportUnavailable);
    EXPECT_EQ(seen.not_ready_[0].target, std::optional<std::string>("#cloud"));
    EXPECT_EQ(seen.restarted_, 0);
}

TEST(HttpsClient, ANewIncarnationStartsTheAcknowledgementOverAndDeliversOnce) {
    Kit::Mailbox mailbox(Kit::MailboxOptions{"phone", "token", 2000ms, 1u << 20});
    Kit::LoopbackTransport transport(mailbox);
    MemoryCredentials credentials("token");
    Observed seen;
    Https::Client client(config(), Https::ClientHost{&transport, &credentials}, seen.events());
    ASSERT_TRUE(client.start());
    mailbox.post(envelope("service.response.before", 1));
    ASSERT_TRUE(seen.waitFor([&] {
        const auto acks = mailbox.acks();
        return seen.received_.size() == 1 && !acks.empty() && acks.back() == 1;
    }));
    const std::string before = mailbox.epoch();
    EXPECT_EQ(client.epoch(), before);

    // The server starts again with its mailbox empty: its next envelope is
    // number 1 again, a number the client acknowledged in the earlier
    // incarnation, and still reaches the router once.
    mailbox.restart();
    ASSERT_NE(mailbox.epoch(), before);
    mailbox.post(envelope("service.response.after", 2));
    ASSERT_TRUE(seen.waitFor([&] { return seen.received_.size() == 2; }));
    mailbox.post(envelope("service.response.next", 3));
    ASSERT_TRUE(seen.waitFor([&] {
        const auto acks = mailbox.acks();
        return seen.received_.size() == 3 && !acks.empty() && acks.back() == 2;
    }));
    client.stop();
    ASSERT_EQ(seen.received_.size(), 3u);
    EXPECT_EQ(seen.received_[0].type, "service.response.before");
    EXPECT_EQ(seen.received_[1].type, "service.response.after");
    EXPECT_EQ(seen.received_[2].type, "service.response.next");
    EXPECT_EQ(client.epoch(), mailbox.epoch());
    EXPECT_EQ(client.acknowledged(), 2u);
    EXPECT_TRUE(seen.faults_.empty());
}

// SCE_MESH.md section 22.4: the router is told the server restarted once,
// when the new incarnation replaces the one the client knew, and before what
// the new mailbox sends, so it asks again before a reply could find nothing
// waiting. The first incarnation the client learns replaces none. Red if
// takeIn tells no restart, or tells it for the first incarnation.
TEST(HttpsClient, ANewIncarnationThatReplacesAKnownOneIsToldOnceBeforeItsEnvelopes) {
    Kit::Mailbox mailbox(Kit::MailboxOptions{"phone", "token", 2000ms, 1u << 20});
    Kit::LoopbackTransport transport(mailbox);
    MemoryCredentials credentials("token");
    Observed seen;
    Https::Client client(config(), Https::ClientHost{&transport, &credentials}, seen.events());
    ASSERT_TRUE(client.start());
    mailbox.post(envelope("service.response.before", 1));
    ASSERT_TRUE(seen.waitFor([&] { return seen.received_.size() == 1; }));

    mailbox.restart();
    mailbox.post(envelope("service.response.after", 2));
    ASSERT_TRUE(seen.waitFor([&] { return seen.received_.size() == 2; }));
    mailbox.post(envelope("service.response.next", 3));
    ASSERT_TRUE(seen.waitFor([&] { return seen.received_.size() == 3; }));
    client.stop();
    EXPECT_EQ(seen.restarted_, 1);
    const std::vector<std::string> order = {"service.response.before", kRestarted, "service.response.after",
                                            "service.response.next"};
    EXPECT_EQ(seen.order_, order);
}

// A response of the incarnation the request was sent in, taken in after the
// other exchange's response named a newer one, is a late answer and not a
// second restart. Red if every incarnation other than the client's is told
// as a restart.
TEST(HttpsClient, ALateResponseInTheRequestsOwnIncarnationIsNoRestart) {
    const std::string earlier = "0123456789abcdef0123456789abcdef";
    const std::string later = "fedcba9876543210fedcba9876543210";
    Scripted transport;
    Https::Client *running = nullptr;
    std::atomic<int> polls{0};
    // The first poll learns `earlier`; the second names `later`, once the
    // send below went out acknowledging in `earlier`.
    transport.onPoll = [&](const HttpsRequest &) {
        const int n = polls.fetch_add(1);
        if (n == 0) {
            return HttpsExchange::response(200, {{"Sce-Mesh-Epoch", earlier}}, {});
        }
        if (n == 1) {
            for (int i = 0; i < 400 && transport.bodies().empty(); ++i) {
                std::this_thread::sleep_for(5ms);
            }
        } else {
            std::this_thread::sleep_for(10ms);
        }
        return HttpsExchange::response(200, {{"Sce-Mesh-Epoch", later}}, {});
    };
    // The send is answered in `earlier`, after the client took `later` in.
    transport.onSend = [&](const HttpsRequest &, int) {
        for (int i = 0; i < 400 && (running == nullptr || running->epoch() != later); ++i) {
            std::this_thread::sleep_for(5ms);
        }
        return HttpsExchange::response(200, {{"Sce-Mesh-Epoch", earlier}}, {});
    };
    MemoryCredentials credentials("token");
    Observed seen;
    Https::Client client(config(), Https::ClientHost{&transport, &credentials}, seen.events());
    running = &client;
    ASSERT_TRUE(client.start());
    // Read without the observer's lock: the client holds its own while it
    // tells the observer what it took in.
    for (int i = 0; i < 400 && client.epoch() != earlier; ++i) {
        std::this_thread::sleep_for(5ms);
    }
    ASSERT_EQ(client.epoch(), earlier);
    ASSERT_TRUE(client.send(envelope("service.request.a", 8)));
    ASSERT_TRUE(seen.waitFor([&] { return seen.restarted_ == 1; }));
    // Long enough for the send's late answer to be taken in.
    std::this_thread::sleep_for(300ms);
    client.stop();
    EXPECT_EQ(seen.restarted_, 1);
    EXPECT_EQ(client.epoch(), later);
}

// ── What a router keeps to ask again ──

MeshEnvelope requestTagged(std::uint8_t tag) {
    return envelope("service.request.a", tag);
}

// The requests a router keeps are those that still wait, in the order they
// left, each once; one that no longer waits is let go when another is kept
// or the waiting ones are read. Red if a request is kept twice when it is
// sent again, or if one that was answered is sent again.
TEST(HttpsWaitingRequests, KeepsWhatStillWaitsInOrderAndOnce) {
    Https::WaitingRequests kept;
    std::vector<std::uint8_t> answered;
    const Https::WaitingRequests::Waits waits = [&answered](const MeshEnvelope &env) {
        return std::find(answered.begin(), answered.end(), env.id[0]) == answered.end();
    };
    kept.record(requestTagged(1), waits);
    kept.record(requestTagged(2), waits);
    kept.record(requestTagged(1), waits);  // the first, sent again
    kept.record(requestTagged(3), waits);
    EXPECT_EQ(kept.size(), 3u);

    answered.push_back(2);
    const auto waiting = kept.stillWaiting(waits);
    ASSERT_EQ(waiting.size(), 2u);
    EXPECT_EQ(waiting[0].id[0], 1);
    EXPECT_EQ(waiting[1].id[0], 3);
    EXPECT_EQ(kept.size(), 2u);

    answered.push_back(1);
    kept.record(requestTagged(4), waits);
    EXPECT_EQ(kept.size(), 2u);
    const auto left = kept.stillWaiting(waits);
    ASSERT_EQ(left.size(), 2u);
    EXPECT_EQ(left[0].id[0], 3);
    EXPECT_EQ(left[1].id[0], 4);
}

// docs/adr/0181, D9: a request a fence ended is let go of whatever its router
// says of it, so no restart sends it again; one of another id stays, and an
// id that is kept by none changes nothing. Red if letGo lets go of the wrong
// request, or of none.
TEST(HttpsWaitingRequests, AFencedRequestIsLetGoOfThoughItStillWaits) {
    Https::WaitingRequests kept;
    const Https::WaitingRequests::Waits waits = [](const MeshEnvelope &) { return true; };
    kept.record(requestTagged(1), waits);
    kept.record(requestTagged(2), waits);
    kept.letGo(requestTagged(1).id);
    kept.letGo(requestTagged(9).id);
    const auto waiting = kept.stillWaiting(waits);
    ASSERT_EQ(waiting.size(), 1u);
    EXPECT_EQ(waiting[0].id[0], 2);
    EXPECT_EQ(kept.size(), 1u);
}

TEST(HttpsClient, ASendIsCarriedInARequestBodyAndTakenIn) {
    Kit::Mailbox mailbox(Kit::MailboxOptions{"phone", "token", 2000ms, 1u << 20});
    Kit::LoopbackTransport transport(mailbox);
    MemoryCredentials credentials("token");
    Observed seen;
    Https::Client client(config(), Https::ClientHost{&transport, &credentials}, seen.events());
    ASSERT_TRUE(client.start());
    EXPECT_TRUE(client.send(envelope("service.request.a", 9)));
    ASSERT_TRUE(seen.waitFor(
        [&] {
            const auto in = mailbox.received();
            return in.size() == 1 && in[0].type == "service.request.a";
        },
        5000ms));
    client.stop();
    EXPECT_TRUE(seen.faults_.empty());
    EXPECT_FALSE(client.send(envelope("after.stop", 10)));
}

TEST(HttpsClient, ARefusedNameIsUnauthorizedOncePerRunOfRefusals) {
    Kit::Mailbox mailbox(Kit::MailboxOptions{"phone", "right", 2000ms, 1u << 20});
    Kit::LoopbackTransport transport(mailbox);
    MemoryCredentials credentials("wrong");
    Observed seen;
    Https::Client client(config(), Https::ClientHost{&transport, &credentials}, seen.events());
    ASSERT_TRUE(client.start());
    // Two refused polls: the first and the one after a 250 ms backoff.
    ASSERT_TRUE(seen.waitFor([&] { return mailbox.exchanges() >= 2; }, 3000ms));
    client.stop();
    EXPECT_EQ(seen.faultsOf(ReasonCode::Unauthorized), 1u);
    // A refusal the server answered is no failure at the transport: the
    // client was never ready and is told no edge (SCE_MESH.md section 22.4).
    EXPECT_TRUE(seen.not_ready_.empty());
    EXPECT_EQ(seen.ready_, 0);
    ASSERT_FALSE(seen.faults_.empty());
    EXPECT_EQ(seen.faults_[0].transport_status, std::optional<std::string>("401"));
}

TEST(HttpsClient, AnInstallationSecretIsDrawnOnceKeptAndPinned) {
    Kit::Mailbox mailbox(Kit::MailboxOptions{"phone", "", 2000ms, 1u << 20});
    Kit::LoopbackTransport transport(mailbox);
    MemoryCredentials credentials("");
    Observed seen;
    {
        Https::Client client(config(Https::Authenticator::Install), Https::ClientHost{&transport, &credentials},
                             seen.events());
        ASSERT_TRUE(client.start());
        ASSERT_TRUE(seen.waitFor([&] { return seen.ready_ == 1; }));
        client.stop();
    }
    EXPECT_EQ(credentials.stores(), 1);
    // A client started again uses the kept secret, which the server pinned.
    Observed again;
    Https::Client second(config(Https::Authenticator::Install), Https::ClientHost{&transport, &credentials},
                         again.events());
    ASSERT_TRUE(second.start());
    ASSERT_TRUE(again.waitFor([&] { return again.ready_ == 1; }));
    second.stop();
    EXPECT_EQ(credentials.stores(), 1);
    EXPECT_EQ(again.faultsOf(ReasonCode::Unauthorized), 0u);
}

TEST(HttpsClient, ShedLoadIsWaitedOutWithoutAFault) {
    Kit::Mailbox mailbox(Kit::MailboxOptions{"phone", "token", 2000ms, 1u << 20});
    Kit::LoopbackTransport transport(mailbox);
    MemoryCredentials credentials("token");
    mailbox.shed(1, 503, std::chrono::seconds(1));
    Observed seen;
    Https::Client client(config(), Https::ClientHost{&transport, &credentials}, seen.events());
    const auto started = std::chrono::steady_clock::now();
    ASSERT_TRUE(client.start());
    ASSERT_TRUE(seen.waitFor([&] { return seen.ready_ == 1; }));
    const auto waited = std::chrono::steady_clock::now() - started;
    client.stop();
    EXPECT_GE(waited, 1000ms);
    EXPECT_TRUE(seen.faults_.empty());
    EXPECT_TRUE(seen.not_ready_.empty());
}

// ── The client against scripted answers ──

TEST(HttpsClient, ASendNoAnswerConfirmedIsSendFailedWithoutAPolicy) {
    Scripted transport;
    transport.onSend = [](const HttpsRequest &, int) {
        return HttpsExchange::failed(HttpsExchange::Failure::Connect, "refused");
    };
    MemoryCredentials credentials("token");
    Observed seen;
    Https::Client client(config(), Https::ClientHost{&transport, &credentials}, seen.events());
    ASSERT_TRUE(client.start());
    const auto env = envelope("service.request.a", 4);
    ASSERT_TRUE(client.send(env));
    ASSERT_TRUE(seen.waitFor([&] { return seen.faultsOf(ReasonCode::SendFailed) == 1; }));
    client.stop();
    EXPECT_EQ(seen.faultsOf(ReasonCode::SendFailed), 1u);
    for (const auto &f : seen.faults_) {
        if (f.reason == ReasonCode::SendFailed) {
            EXPECT_EQ(f.envelope_id, (std::optional<std::array<std::uint8_t, 16>>(env.id)));
            EXPECT_EQ(f.transport, std::optional<std::string>("https"));
            ASSERT_TRUE(f.transport_error.has_value());
            EXPECT_NE(f.transport_error->find("connect"), std::string::npos);
        }
    }
}

// docs/adr/0181, D12: what no answered exchange took goes back to the router
// that takes it with the attempts it was offered with, and is no row 2 of the
// client's; the router counts on from them under its retry policy. Each offer
// is handed back with its own. Red if the shell raises row 2 while the router
// takes what is handed back, or hands back other attempts than it was offered
// with.
TEST(HttpsClient, WhatNoExchangeTookGoesBackToTheRouterWithTheAttemptsItWasOfferedWith) {
    Scripted transport;
    transport.onSend = [](const HttpsRequest &, int) {
        return HttpsExchange::failed(HttpsExchange::Failure::Connect, "refused");
    };
    MemoryCredentials credentials("token");
    Observed seen;
    Https::Client client(config(), Https::ClientHost{&transport, &credentials}, seen.eventsTakingUnsent());
    ASSERT_TRUE(client.start());
    const auto first = envelope("service.request.a", 5);
    const SCE::Mesh::RetryAttempts tried{2, 30ms};
    ASSERT_TRUE(client.offer(first, tried) == Https::Client::Offer::Queued);
    ASSERT_TRUE(seen.waitFor([&] { return seen.unsent_.size() == 1; }));
    const auto second = envelope("service.request.b", 6);
    ASSERT_TRUE(client.send(second));
    ASSERT_TRUE(seen.waitFor([&] { return seen.unsent_.size() == 2; }));
    client.stop();
    EXPECT_EQ(seen.faultsOf(ReasonCode::SendFailed), 0u);
    EXPECT_EQ(seen.faultsOf(ReasonCode::DeliveryExhausted), 0u);
    EXPECT_EQ(seen.unsent_[0].env.id, first.id);
    EXPECT_TRUE(seen.unsent_[0].attempts == tried);
    EXPECT_EQ(seen.unsent_[0].words, "no connection could be opened");
    EXPECT_EQ(seen.unsent_[1].env.id, second.id);
    EXPECT_TRUE(seen.unsent_[1].attempts == SCE::Mesh::RetryAttempts{});
}

// docs/adr/0181, D13 (RFC 9110 section 15.5.2): a credential that stays wrong
// ends the send without a router's retry layer too: the client sends it once
// more under the credential as it stands, and the second refusal is section
// 16.7 row 2, its words the status, after two exchanges. Red if the client
// raises row 2 at the first refusal, or sends it again for as long as the
// server refuses it.
TEST(HttpsClient, ACredentialThatStaysWrongIsRowTwoAfterItsOneRetry) {
    Scripted transport;
    transport.onSend = [](const HttpsRequest &, int) { return HttpsExchange::response(401, {}, {}); };
    MemoryCredentials credentials("token");
    Observed seen;
    auto c = config();
    c.backoff = Https::LaneBackoff{10ms, 2.0, 40ms, 0};
    Https::Client client(c, Https::ClientHost{&transport, &credentials}, seen.events());
    ASSERT_TRUE(client.start());
    const auto env = envelope("service.request.a", 5);
    ASSERT_TRUE(client.send(env));
    ASSERT_TRUE(seen.waitFor([&] { return seen.faultsOf(ReasonCode::SendFailed) == 1; }));
    // Long enough for a third exchange to carry it, were one made.
    std::this_thread::sleep_for(100ms);
    client.stop();
    EXPECT_EQ(seen.faultsOf(ReasonCode::SendFailed), 1u);
    EXPECT_EQ(transport.bodies().size(), 2u);
    for (const auto &f : seen.faults_) {
        if (f.reason == ReasonCode::SendFailed) {
            EXPECT_EQ(f.envelope_id, (std::optional<std::array<std::uint8_t, 16>>(env.id)));
            EXPECT_EQ(f.transport_error, std::optional<std::string>("HTTP 401"));
        }
    }
}

// docs/adr/0181, step 5: a send carries what the outbox holds up to the
// binding's `max_body_bytes`, as the Rust core's does, not a count of
// envelopes. Here the bound holds one envelope and not two. Red if takeOutbox
// passes the bound, or carries fewer than it holds.
TEST(HttpsClient, ASendCarriesWhatTheOutboxHoldsUpToMaxBodyBytes) {
    Scripted transport;
    transport.onSend = [](const HttpsRequest &, int) { return HttpsExchange::response(200, {}, {}); };
    MemoryCredentials credentials("token");
    Observed seen;
    auto c = config();
    c.max_body_bytes = SCE::Mesh::encodeEnvelope(envelope("service.request.a", 0)).size() + 1;
    Https::Client client(c, Https::ClientHost{&transport, &credentials}, seen.events());
    ASSERT_TRUE(client.start());
    for (std::uint8_t i = 0; i < 3; ++i) {
        ASSERT_TRUE(client.send(envelope("service.request.a", i)));
    }
    ASSERT_TRUE(seen.waitFor([&] { return transport.bodies().size() == 3; }));
    client.stop();
    for (const auto &body : transport.bodies()) {
        EXPECT_EQ(envelopesIn(body), 1u);
    }
    EXPECT_TRUE(seen.faults_.empty());
}

// docs/adr/0248, D5: a lane that waits for no more than what its server left
// out goes on as soon as something new is sent. Red if Client::waitOut waits
// its whole wait though the core asked another of the lane.
TEST(HttpsClient, WhatAServerLeftOutHoldsUpNoSendAfterIt) {
    Scripted transport;
    transport.onSend = [](const HttpsRequest &, int attempt) {
        std::vector<HttpsHeader> headers;
        if (attempt == 1) {
            headers.emplace_back(Https::kUntakenHeader, "0;after=600000");
        }
        return HttpsExchange::response(200, std::move(headers), {});
    };
    MemoryCredentials credentials("token");
    Observed seen;
    Https::Client client(config(), Https::ClientHost{&transport, &credentials}, seen.events());
    ASSERT_TRUE(client.start());
    ASSERT_TRUE(client.send(envelope("service.request.a", 1)));
    ASSERT_TRUE(seen.waitFor([&] { return transport.bodies().size() == 1; }));
    // Time for the lane to rest; one that has not yet is no less right.
    std::this_thread::sleep_for(50ms);
    ASSERT_TRUE(client.send(envelope("service.request.b", 2)));
    ASSERT_TRUE(seen.waitFor([&] { return transport.bodies().size() == 2; }));
    client.stop();
    EXPECT_EQ(transport.bodies()[1], SCE::Mesh::encodeEnvelope(envelope("service.request.b", 2)));
}

// docs/adr/0181, D13 (RFC 9110 section 15.5.14): a `413` of an exchange that
// carried one envelope is final: without a router that takes refusals it is
// section 16.7 row 2, and no exchange carries it again. Red if the core sends
// a lone envelope again, or tells nothing.
TEST(HttpsClient, ABodyTooBigIsToldNotSent) {
    Scripted transport;
    transport.onSend = [](const HttpsRequest &, int) { return HttpsExchange::response(413, {}, {}); };
    MemoryCredentials credentials("token");
    Observed seen;
    Https::Client client(config(), Https::ClientHost{&transport, &credentials}, seen.events());
    ASSERT_TRUE(client.start());
    const auto env = envelope("service.request.a", 3);
    ASSERT_TRUE(client.send(env));
    ASSERT_TRUE(seen.waitFor([&] { return seen.faultsOf(ReasonCode::SendFailed) == 1; }));
    std::this_thread::sleep_for(100ms);
    client.stop();
    EXPECT_EQ(transport.bodies().size(), 1u);
    ASSERT_EQ(seen.faults_.size(), 1u);
    EXPECT_EQ(seen.faults_[0].envelope_id, (std::optional<std::array<std::uint8_t, 16>>(env.id)));
    EXPECT_EQ(seen.faults_[0].transport_error, std::optional<std::string>("HTTP 413"));
}

// An envelope with no wire form (an entry past its bound) can be carried by
// no exchange: offer raises it as section 16.7 row 2 at once and answers
// Queued, as what became of it was told. Red if offer hands the core empty
// bytes, or drops the envelope unseen.
TEST(HttpsClient, AnEnvelopeWithNoWireFormIsToldNotSentAndCarriedByNoExchange) {
    Scripted transport;
    transport.onSend = [](const HttpsRequest &, int) { return HttpsExchange::response(200, {}, {}); };
    MemoryCredentials credentials("token");
    Observed seen;
    Https::Client client(config(), Https::ClientHost{&transport, &credentials}, seen.events());
    ASSERT_TRUE(client.start());
    auto env = envelope("service.request.a", 4);
    env.instance = std::string(65, 'a');
    ASSERT_TRUE(SCE::Mesh::encodeEnvelope(env).empty());
    EXPECT_EQ(client.offer(env), Https::Client::Offer::Queued);
    ASSERT_TRUE(seen.waitFor([&] { return seen.faultsOf(ReasonCode::SendFailed) == 1; }));
    std::this_thread::sleep_for(50ms);
    client.stop();
    EXPECT_TRUE(transport.bodies().empty());
    ASSERT_EQ(seen.faults_.size(), 1u);
    EXPECT_EQ(seen.faults_[0].envelope_id, (std::optional<std::array<std::uint8_t, 16>>(env.id)));
    EXPECT_EQ(seen.faults_[0].transport_error, std::optional<std::string>("the envelope has no wire form"));
}

// SCE_MESH.md section 22.4: the client is ready from the first `200` until an
// exchange fails at the transport, and a status the server answered, a
// refusal among them, does not end readiness, since the server is there. Each
// status here is answered to the poll after the first `200`, then a poll
// fails at the transport, then the next is answered `200`. Red if pollLoop
// ends readiness for an answered status (becomeNotReady in the branch of
// TooBig, Refused and Transient): the poll after it then finds the client not
// ready, and the one edge told is the status's, not the failure's.
TEST(HttpsClient, AnAnsweredStatusLeavesAReadyClientReadyAndOnlyATransportFailureEndsIt) {
    const std::array<std::uint16_t, 6> statuses = {400, 401, 404, 408, 413, 502};
    for (const std::uint16_t status : statuses) {
        SCOPED_TRACE("status " + std::to_string(status));
        Scripted transport;
        Https::Client *running = nullptr;
        std::atomic<int> polls{0};
        std::atomic<bool> readyAfterTheStatus{false};
        transport.onPoll = [&](const HttpsRequest &request) {
            const int n = polls.fetch_add(1);
            if (n == 0) {
                return HttpsExchange::response(200, {}, {});
            }
            if (n == 1) {
                return HttpsExchange::response(status, {}, {});
            }
            if (n == 2) {
                readyAfterTheStatus.store(running != nullptr && running->ready());
                return HttpsExchange::failed(HttpsExchange::Failure::Connect, "refused");
            }
            return anEmptyHold(request);
        };
        MemoryCredentials credentials("token");
        Observed seen;
        auto c = config();
        // A short backoff keeps the run fast; readiness does not depend on it.
        c.backoff = Https::LaneBackoff{10ms, 2.0, 40ms, 0};
        Https::Client client(c, Https::ClientHost{&transport, &credentials}, seen.events());
        running = &client;
        ASSERT_TRUE(client.start());
        ASSERT_TRUE(seen.waitFor([&] { return seen.ready_ == 2; }));
        client.stop();
        EXPECT_TRUE(readyAfterTheStatus.load());
        ASSERT_EQ(seen.not_ready_.size(), 1u);
        EXPECT_EQ(seen.not_ready_[0].reason, ReasonCode::TransportUnavailable);
        ASSERT_TRUE(seen.not_ready_[0].detail.has_value());
        EXPECT_EQ(*seen.not_ready_[0].detail, "no connection could be opened");
        EXPECT_EQ(seen.faultsOf(ReasonCode::TransportUnavailable), 0u);
        EXPECT_EQ(seen.faultsOf(ReasonCode::Unauthorized), static_cast<std::size_t>(status == 401 ? 1 : 0));
    }
}

// SCE_MESH.md section 22.4: after a failure the client polls again on its
// own backoff, 250 ms doubling to 30 s when the binding declares no retry
// policy. Red if kInitialReconnectBackoff is not 250 ms (the first wait then
// falls outside [250 ms, 500 ms)), or if the wait does not double.
TEST(HttpsClient, WithoutARetryPolicyAFailedPollIsTriedAgainAfter250MsDoubling) {
    EXPECT_EQ(Https::kInitialReconnectBackoff, 250ms);
    EXPECT_EQ(Https::kMaxReconnectBackoff, 30000ms);
    Scripted transport;
    Starts polls;
    transport.onPoll = [&polls](const HttpsRequest &) {
        polls.mark();
        return HttpsExchange::failed(HttpsExchange::Failure::Connect, "refused");
    };
    MemoryCredentials credentials("token");
    Observed seen;
    Https::Client client(config(), Https::ClientHost{&transport, &credentials}, seen.events());
    ASSERT_TRUE(client.start());
    ASSERT_TRUE(seen.waitFor([&] { return polls.at().size() >= 3; }));
    client.stop();
    const auto at = polls.at();
    ASSERT_GE(at.size(), 3u);
    EXPECT_GE(at[1] - at[0], 250ms);
    EXPECT_LT(at[1] - at[0], 500ms);
    EXPECT_GE(at[2] - at[1], 500ms);
}

// SCE_MESH.md section 22.4: a server that sheds an exchange names the wait in
// `Retry-After`; one that names none is asked again on the client's own
// backoff, here the binding's retry policy, for the poll and for the send
// alike. Red if either loop waits kInitialReconnectBackoff (250 ms) there
// instead of reconnectBackoff.
TEST(HttpsClient, AShedThatNamesNoWaitIsAskedAgainOnTheClientsBackoff) {
    auto c = config();
    c.backoff = Https::LaneBackoff{20ms, 2.0, 40ms, 0};
    // The poll.
    {
        Scripted transport;
        Starts polls;
        transport.onPoll = [&polls](const HttpsRequest &request) {
            if (polls.mark() == 1) {
                return HttpsExchange::response(503, {}, {});
            }
            return anEmptyHold(request);
        };
        MemoryCredentials credentials("token");
        Observed seen;
        Https::Client client(c, Https::ClientHost{&transport, &credentials}, seen.events());
        ASSERT_TRUE(client.start());
        ASSERT_TRUE(seen.waitFor([&] { return seen.ready_ == 1; }));
        client.stop();
        const auto at = polls.at();
        ASSERT_GE(at.size(), 2u);
        EXPECT_LT(at[1] - at[0], 200ms);
        EXPECT_TRUE(seen.not_ready_.empty());
        EXPECT_TRUE(seen.faults_.empty());
    }
    // The send.
    {
        Scripted transport;
        Starts sends;
        transport.onSend = [&sends](const HttpsRequest &, int attempt) {
            sends.mark();
            return attempt == 1 ? HttpsExchange::response(503, {}, {}) : HttpsExchange::response(200, {}, {});
        };
        MemoryCredentials credentials("token");
        Observed seen;
        Https::Client client(c, Https::ClientHost{&transport, &credentials}, seen.events());
        ASSERT_TRUE(client.start());
        ASSERT_TRUE(client.send(envelope("service.request.a", 11)));
        ASSERT_TRUE(seen.waitFor([&] { return sends.at().size() >= 2; }));
        client.stop();
        const auto at = sends.at();
        ASSERT_GE(at.size(), 2u);
        EXPECT_LT(at[1] - at[0], 200ms);
        EXPECT_TRUE(seen.faults_.empty());
    }
}

TEST(HttpsClient, AMailboxEnvelopeThatDoesNotDecodeIsEnvelopeCorruptAndAcknowledged) {
    Scripted transport;
    std::atomic<int> polls{0};
    transport.onPoll = [&polls](const HttpsRequest &) {
        if (polls.fetch_add(1) == 0) {
            // A well-formed CBOR item that is no envelope.
            return HttpsExchange::response(
                200, {{"Sce-Mesh-Epoch", "0123456789abcdef0123456789abcdef"}, {"Sce-Mesh-First", "1"}}, {0x01});
        }
        std::this_thread::sleep_for(10ms);
        return HttpsExchange::response(200, {}, {});
    };
    MemoryCredentials credentials("token");
    Observed seen;
    Https::Client client(config(), Https::ClientHost{&transport, &credentials}, seen.events());
    ASSERT_TRUE(client.start());
    ASSERT_TRUE(seen.waitFor([&] { return seen.faultsOf(ReasonCode::EnvelopeCorrupt) == 1; }));
    client.stop();
    EXPECT_EQ(client.acknowledged(), 1u);
    EXPECT_TRUE(seen.received_.empty());
    for (const auto &f : seen.faults_) {
        if (f.reason == ReasonCode::EnvelopeCorrupt) {
            EXPECT_EQ(f.codec, std::optional<std::string>("cbor"));
            // The core hands the item on as it came, as the Rust core does, and
            // the shell finds it no envelope: no offset is known to it.
            EXPECT_FALSE(f.position.has_value());
        }
    }
}

TEST(HttpsClient, StopEndsAHeldExchangeAtOnce) {
    Kit::Mailbox mailbox(Kit::MailboxOptions{"phone", "token", 30000ms, 1u << 20});
    Kit::LoopbackTransport transport(mailbox);
    MemoryCredentials credentials("token");
    Observed seen;
    auto c = config();
    c.hold = 30000ms;
    Https::Client client(c, Https::ClientHost{&transport, &credentials}, seen.events());
    ASSERT_TRUE(client.start());
    // The first poll is held: the mailbox is empty and the hold is 30 s.
    ASSERT_TRUE(seen.waitFor([&] { return mailbox.exchanges() >= 1; }));
    std::this_thread::sleep_for(100ms);
    const auto started = std::chrono::steady_clock::now();
    client.stop();
    EXPECT_LT(std::chrono::steady_clock::now() - started, 2000ms);
}

TEST(HttpsClient, NoAdapterIsNoStart) {
    Observed seen;
    Https::Client client(config(), Https::ClientHost{}, seen.events());
    EXPECT_FALSE(client.start());
    EXPECT_FALSE(client.send(envelope("a", 1)));
}

// docs/adr/0181, D3: an id the server would refuse is refused before any
// exchange posts under it. Red if start takes an instance it does not check.
TEST(HttpsClient, AnInstanceThatIsNoInstanceIdIsNoStart) {
    Scripted transport;
    MemoryCredentials credentials("token");
    Observed seen;
    Https::ClientHost host{&transport, &credentials};
    host.instance = std::string("a/b");
    Https::Client client(config(), host, seen.events());
    EXPECT_FALSE(client.start());
    EXPECT_FALSE(client.send(envelope("a", 1)));
}

// docs/adr/0113, D4 and D5; docs/adr/0181, D3 to D5: an instance posts under
// the pair, joins first with a nonce of the operating system's when the host
// gave no cryptography, asking for no hold and naming no incarnation, takes
// the incarnation offered and makes every later exchange under it with its
// mark; its credential is asked for under the pair. Red if the URL names the
// machine alone, the join carries no nonce or names an incarnation, a later
// exchange names none, or a credential is asked for under the machine alone.
TEST(HttpsClient, AnInstanceJoinsUnderThePairAndCarriesUnderItsIncarnation) {
    Scripted transport;
    Requests polls;
    Requests sends;
    transport.onPoll = [&polls](const HttpsRequest &request) {
        if (polls.keep(request) == 1) {
            return HttpsExchange::response(200, {{"ETag", "\"7\""}}, {});
        }
        return anEmptyHold(request);
    };
    transport.onSend = [&sends](const HttpsRequest &request, int) {
        sends.keep(request);
        return HttpsExchange::response(200, {}, {});
    };
    MemoryCredentials credentials("token");
    Observed seen;
    Https::ClientHost host{&transport, &credentials};
    host.instance = std::string("i-1");
    Https::Client client(config(), host, seen.events());
    ASSERT_TRUE(client.start());
    ASSERT_TRUE(seen.waitFor([&] { return polls.all().size() >= 2; }));
    ASSERT_TRUE(client.send(envelope("service.request.a", 5)));
    ASSERT_TRUE(seen.waitFor([&] { return sends.all().size() == 1; }));
    client.stop();

    const auto asked = polls.all();
    ASSERT_GE(asked.size(), 2u);
    const HttpsRequest &join = asked[0];
    EXPECT_EQ(join.url, "https://cloud.example/api/sce-mesh/1/phone/i-1");
    EXPECT_EQ(fieldOf(join, "If-Match"), "");
    EXPECT_EQ(fieldOf(join, Https::kHoldHeader), "0");
    EXPECT_EQ(fieldOf(join, "Sce-Mesh-Nonce").size(), 22u);
    EXPECT_EQ(fieldOf(join, "Authorization"), "Bearer token");
    const HttpsRequest &confirm = asked[1];
    EXPECT_EQ(confirm.url, join.url);
    EXPECT_EQ(fieldOf(confirm, "If-Match"), "\"7\"");
    EXPECT_EQ(fieldOf(confirm, "Sce-Mesh-Mark"), "1");
    EXPECT_EQ(fieldOf(confirm, "Sce-Mesh-Nonce"), "");
    const auto carried = sends.all();
    ASSERT_EQ(carried.size(), 1u);
    EXPECT_EQ(carried[0].url, join.url);
    EXPECT_EQ(fieldOf(carried[0], "If-Match"), "\"7\"");
    EXPECT_EQ(envelopesIn(carried[0].body), 1u);
    const auto named = credentials.asked();
    ASSERT_FALSE(named.empty());
    for (const auto &name : named) {
        EXPECT_EQ(name, (Https::CredentialFor{"cloud", std::string("i-1")}));
    }
    EXPECT_TRUE(seen.faults_.empty());
}

// docs/adr/0113, D4; docs/adr/0181, D9: a fence of the incarnation an
// instance holds tells the router, through `fenced`, every envelope the
// server had not acknowledged, sends none of it again, and the instance joins
// anew. Red if the shell drops the fence, raises it as a fault, or the core
// carries a fenced envelope again.
TEST(HttpsClient, AFenceTellsTheRouterWhatWasNotAcknowledgedAndTheInstanceJoinsAnew) {
    Scripted transport;
    Requests polls;
    std::atomic<int> joins{0};
    transport.onPoll = [&](const HttpsRequest &request) {
        polls.keep(request);
        if (!Https::headerValue(request.headers, "If-Match")) {
            const int n = joins.fetch_add(1);
            return HttpsExchange::response(200, {{"ETag", n == 0 ? "\"7\"" : "\"8\""}}, {});
        }
        return anEmptyHold(request);
    };
    transport.onSend = [](const HttpsRequest &, int) { return HttpsExchange::response(412, {}, {}); };
    MemoryCredentials credentials("token");
    Observed seen;
    Https::ClientHost host{&transport, &credentials};
    host.instance = std::string("i-1");
    Https::Client client(config(), host, seen.events());
    ASSERT_TRUE(client.start());
    ASSERT_TRUE(seen.waitFor([&] { return polls.all().size() >= 2; }));
    const auto env = envelope("service.request.a", 6);
    ASSERT_TRUE(client.send(env));
    ASSERT_TRUE(seen.waitFor([&] { return seen.fenced_.size() == 1 && joins.load() >= 2; }));
    std::this_thread::sleep_for(50ms);
    client.stop();
    ASSERT_EQ(seen.fenced_.size(), 1u);
    ASSERT_EQ(seen.fenced_[0].size(), 1u);
    EXPECT_EQ(seen.fenced_[0][0].id, env.id);
    EXPECT_EQ(transport.bodies().size(), 1u);
    EXPECT_TRUE(seen.faults_.empty());
}

// docs/adr/0181, step 5: a `Retry-After` that names a moment is waited until,
// as the Rust core asks for it (`Wait::Until`). Red if the shell reads the
// moment as a wait from now, or waits none.
TEST(HttpsClient, ADatedRetryAfterIsWaitedUntil) {
    Scripted transport;
    Starts polls;
    transport.onPoll = [&polls](const HttpsRequest &request) {
        if (polls.mark() == 1) {
            const auto now =
                std::chrono::duration_cast<std::chrono::seconds>(std::chrono::system_clock::now().time_since_epoch())
                    .count();
            return HttpsExchange::response(503, {{"Retry-After", imfFixdate(static_cast<std::int64_t>(now) + 2)}}, {});
        }
        return anEmptyHold(request);
    };
    MemoryCredentials credentials("token");
    Observed seen;
    Https::Client client(config(), Https::ClientHost{&transport, &credentials}, seen.events());
    ASSERT_TRUE(client.start());
    ASSERT_TRUE(seen.waitFor([&] { return seen.ready_ == 1; }));
    client.stop();
    const auto at = polls.at();
    ASSERT_GE(at.size(), 2u);
    EXPECT_GE(at[1] - at[0], 900ms);
    EXPECT_LT(at[1] - at[0], 3000ms);
    EXPECT_TRUE(seen.faults_.empty());
}

// docs/adr/0109, D16: every exchange the client makes is reported to its
// host's metrics by the status its server answered, and one that got no
// response as none (host/Metrics.h). Red if Client::judge reports a failure at
// the transport under a status, or a 502 of an intermediary as anything but
// other.
TEST(HttpsClient, EveryExchangeIsReportedByTheStatusItsServerAnswered) {
    using SCE::Metrics::Counter;
    using SCE::Metrics::ExchangeOutcome;
    Scripted transport;
    std::atomic<int> polls{0};
    transport.onPoll = [&polls](const HttpsRequest &request) {
        const int n = polls.fetch_add(1);
        if (n == 0) {
            return HttpsExchange::response(200, {}, {});
        }
        if (n == 1) {
            return HttpsExchange::failed(HttpsExchange::Failure::Connect, "refused");
        }
        if (n == 2) {
            return HttpsExchange::response(401, {}, {});
        }
        if (n == 3) {
            return HttpsExchange::response(502, {}, {});
        }
        return anEmptyHold(request);
    };
    MemoryCredentials credentials("token");
    Observed seen;
    auto c = config();
    c.backoff = Https::LaneBackoff{10ms, 2.0, 40ms, 0};
    SCE::Metrics::Recording recording;
    Https::ClientHost host{&transport, &credentials};
    host.metrics = &recording;
    Https::Client client(c, host, seen.events());
    ASSERT_TRUE(client.start());
    ASSERT_TRUE(seen.waitFor([&polls] { return polls.load() >= 5; }));
    client.stop();
    EXPECT_GE(recording.counted(Counter::clientExchanges(ExchangeOutcome::Ok)), 1u);
    EXPECT_EQ(recording.counted(Counter::clientExchanges(ExchangeOutcome::NoResponse)), 1u);
    EXPECT_EQ(recording.counted(Counter::clientExchanges(ExchangeOutcome::Unauthorized)), 1u);
    EXPECT_EQ(recording.counted(Counter::clientExchanges(ExchangeOutcome::Other)), 1u);
    EXPECT_EQ(recording.countedIn("sce_host_operation_failures"), 0u);
}

}  // namespace
