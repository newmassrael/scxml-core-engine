// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The C++ client core (mesh/transports/HttpsClientCore.h) held to the Rust
// core's trace (docs/adr/0181, D7): tests/mesh_corpora/https_client_core_corpus.json
// holds, for each of the Rust core's own tests, every core it made, as the
// settings it was made with and each input with the effects it gave. Each run
// the C++ core serves is replayed here, input by input, and the effects the
// C++ core gives are written in the corpus's form and compared whole. The C++
// vocabulary is mapped where it differs: an envelope told not sent carries no
// words in the Rust event, and a draw is the Rust core's when it draws a
// nonce. The C++ client's own behaviours (row 10 for a refused name, a bearer
// token drawn for each exchange) are off in every run.
//
// A run the C++ core does not serve is listed below by its scenario's name
// with the reason, and the list is held to the corpus, so a name that is no
// scenario of it is an error.

#include "host/SodiumCoseCrypto.h"
#include "mesh/RetryAttempts.h"
#include "mesh/transports/HttpsClient.h"
#include "mesh/transports/HttpsClientCore.h"

#include <gtest/gtest.h>
#include <nlohmann/json.hpp>

#include <array>
#include <chrono>
#include <cstddef>
#include <cstdint>
#include <fstream>
#include <optional>
#include <sstream>
#include <string>
#include <utility>
#include <vector>

namespace {

using SCE::Mesh::HttpsExchange;
using SCE::Mesh::HttpsHeader;
using SCE::Mesh::HttpsRequest;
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
using Json = nlohmann::json;

constexpr const char *kNoPeople =
    "a person behind an instance: a C++ instance that has to prove one is refused when it is generated "
    "(docs/adr/0117, point 11 of the amendment of 2026-12-27)";
/// The scenarios whose runs the C++ core does not serve, and why.
constexpr std::array<std::pair<const char *, const char *>, 10> kUnserved = {{
    {"a_durable_client_acknowledges_only_what_a_checkpoint_holds",
     "a durable receipt: the C++ client takes transport receipt only (docs/adr/0181, D2)"},
    {"a_client_that_is_not_durable_acknowledges_what_it_handed_on",
     "a Held input, the host's report of a durable checkpoint, which the C++ core has no input for (D2)"},
    {"the_same_inputs_give_the_same_effects", "a Held input among the inputs it replays twice (D2)"},
    {"an_instance_that_needs_a_person_joins_when_its_host_asks", kNoPeople},
    {"each_answer_to_a_proof_is_told_and_only_the_server_says_what_became_of_it", kNoPeople},
    {"a_confirmation_over_a_person_ends_them_after_what_waited_was_carried", kNoPeople},
    {"what_a_server_left_out_holds_no_proof_up", kNoPeople},
    {"a_lane_that_is_broken_holds_no_proof_up", kNoPeople},
    {"an_instance_whose_person_is_over_joins_for_nobody_by_itself", kNoPeople},
    {"a_leave_gives_up_each_incarnation_once_and_outlives_a_stop", kNoPeople},
}};

bool unserved(const std::string &name) {
    for (const auto &entry : kUnserved) {
        if (name == entry.first) {
            return true;
        }
    }
    return false;
}

Json corpus() {
    std::ifstream in(SCE_HTTPS_CLIENT_CORE_CORPUS_PATH);
    EXPECT_TRUE(in.is_open()) << SCE_HTTPS_CLIENT_CORE_CORPUS_PATH;
    std::stringstream text;
    text << in.rdbuf();
    return Json::parse(text.str());
}

// ── Bytes and their text ──

std::string hexOf(const std::vector<std::uint8_t> &bytes) {
    static constexpr char kDigits[] = "0123456789abcdef";
    std::string text;
    text.reserve(bytes.size() * 2);
    for (const std::uint8_t byte : bytes) {
        text += kDigits[byte >> 4];
        text += kDigits[byte & 0x0f];
    }
    return text;
}

std::vector<std::uint8_t> bytesOf(const std::string &text) {
    const auto nibble = [](char c) -> std::uint8_t {
        if (c >= '0' && c <= '9') {
            return static_cast<std::uint8_t>(c - '0');
        }
        if (c >= 'a' && c <= 'f') {
            return static_cast<std::uint8_t>(c - 'a' + 10);
        }
        ADD_FAILURE() << "not a hexadecimal digit: " << c;
        return 0;
    };
    std::vector<std::uint8_t> bytes;
    bytes.reserve(text.size() / 2);
    for (std::size_t i = 0; i + 1 < text.size(); i += 2) {
        bytes.push_back(static_cast<std::uint8_t>((nibble(text[i]) << 4) | nibble(text[i + 1])));
    }
    return bytes;
}

/// A body as the corpus writes one: the list of the items it carries, the
/// bytes from which no item can be read the last of them, as the Rust
/// `split_sequence` reads a body.
Json bodyOf(const std::vector<std::uint8_t> &body) {
    std::vector<std::pair<std::size_t, std::size_t>> items;
    std::size_t brokenAt = 0;
    const bool whole = Https::splitCborSequence(body.data(), body.size(), items, brokenAt);
    Json written = Json::array();
    for (const auto &item : items) {
        const auto start = body.begin() + static_cast<std::ptrdiff_t>(item.first);
        written.push_back(hexOf(std::vector<std::uint8_t>(start, start + static_cast<std::ptrdiff_t>(item.second))));
    }
    if (!whole) {
        written.push_back(
            hexOf(std::vector<std::uint8_t>(body.begin() + static_cast<std::ptrdiff_t>(brokenAt), body.end())));
    }
    return written;
}

/// The bytes of a body the corpus wrote as its items.
std::vector<std::uint8_t> joined(const Json &items) {
    std::vector<std::uint8_t> body;
    for (const Json &item : items) {
        const auto bytes = bytesOf(item.get<std::string>());
        body.insert(body.end(), bytes.begin(), bytes.end());
    }
    return body;
}

Json fieldsOf(const std::vector<HttpsHeader> &fields) {
    Json written = Json::array();
    for (const auto &field : fields) {
        written.push_back(Json::array({field.first, field.second}));
    }
    return written;
}

std::vector<HttpsHeader> headersOf(const Json &fields) {
    std::vector<HttpsHeader> headers;
    for (const Json &field : fields) {
        headers.emplace_back(field.at(0).get<std::string>(), field.at(1).get<std::string>());
    }
    return headers;
}

std::uint64_t msOf(std::chrono::milliseconds duration) {
    return duration.count() < 0 ? 0 : static_cast<std::uint64_t>(duration.count());
}

/// The attempts carried with an envelope as the corpus writes them (docs/adr/0181,
/// D12): the sends made, and the wait last chosen in milliseconds or null.
SCE::Mesh::RetryAttempts attemptsOf(const Json &written) {
    SCE::Mesh::RetryAttempts attempts;
    attempts.made = written.at("made").get<std::uint32_t>();
    const Json &last = written.at("last_backoff_ms");
    if (!last.is_null()) {
        attempts.last_backoff = std::chrono::milliseconds(last.get<std::int64_t>());
    }
    return attempts;
}

Json attemptsJson(const SCE::Mesh::RetryAttempts &attempts) {
    return Json{{"made", attempts.made},
                {"last_backoff_ms", attempts.last_backoff ? Json(attempts.last_backoff->count()) : Json(nullptr)}};
}

// ── The corpus's inputs, read ──

Lane laneOf(const Json &lane) {
    const std::string named = lane.get<std::string>();
    EXPECT_TRUE(named == "poll" || named == "send") << named;
    return named == "send" ? Lane::Send : Lane::Poll;
}

CoreSettings settingsOf(const Json &written, SCE::StandardHost::CoseCrypto *crypto) {
    CoreSettings settings;
    settings.url = written.at("url").get<std::string>();
    settings.targetUri = written.at("target_uri").get<std::string>();
    settings.target = "#" + written.at("server").get<std::string>();
    if (!written.at("authorization").is_null()) {
        settings.authorization = written.at("authorization").get<std::string>();
    }
    settings.signs = written.at("signs").get<bool>();
    if (!written.at("verify").is_null()) {
        std::vector<Https::Signatures::TrustedKey> keys;
        for (const Json &key : written.at("verify")) {
            keys.push_back(Https::Signatures::TrustedKey{key.at("id").get<std::string>(),
                                                         bytesOf(key.at("public_key").get<std::string>())});
        }
        settings.verify = std::move(keys);
    }
    if (settings.signs || settings.verify) {
        settings.crypto = crypto;
    }
    settings.hold = std::chrono::milliseconds(written.at("hold_ms").get<std::int64_t>());
    settings.exchangeTimeout = std::chrono::milliseconds(written.at("exchange_timeout_ms").get<std::int64_t>());
    settings.maxBodyBytes = written.at("max_body_bytes").get<std::size_t>();
    const Json &backoff = written.at("backoff");
    settings.backoff.initial = std::chrono::milliseconds(backoff.at("initial_ms").get<std::int64_t>());
    settings.backoff.max = std::chrono::milliseconds(backoff.at("max_ms").get<std::int64_t>());
    settings.backoff.factor = backoff.at("factor").get<double>();
    settings.backoff.jitter = backoff.at("jitter").get<bool>();
    EXPECT_FALSE(written.at("durable").get<bool>()) << "a durable receipt is not served (docs/adr/0181, D2)";
    settings.instance = written.at("instance").get<bool>();
    return settings;
}

HttpsExchange answerOf(const Json &outcome) {
    if (outcome.contains("response")) {
        const Json &response = outcome.at("response");
        return HttpsExchange::response(response.at("status").get<std::uint16_t>(), headersOf(response.at("headers")),
                                       joined(response.at("body")));
    }
    const std::string failure = outcome.at("failure").get<std::string>();
    if (failure == "connect") {
        return HttpsExchange::failed(HttpsExchange::Failure::Connect, "");
    }
    if (failure == "tls") {
        return HttpsExchange::failed(HttpsExchange::Failure::Tls, "");
    }
    if (failure == "proxy") {
        return HttpsExchange::failed(HttpsExchange::Failure::Proxy, "");
    }
    if (failure == "timeout") {
        return HttpsExchange::failed(HttpsExchange::Failure::Timeout, "");
    }
    EXPECT_EQ(failure, "other");
    return HttpsExchange::failed(HttpsExchange::Failure::Other, outcome.at("words").get<std::string>());
}

/// The input `written` is, or none for one the C++ core has no input for.
std::optional<Input> inputOf(const Json &written) {
    const std::string kind = written.at("kind").get<std::string>();
    if (kind == "started") {
        return Input::started();
    }
    if (kind == "transmitted") {
        return Input::transmitted(bytesOf(written.at("message").get<std::string>()),
                                  attemptsOf(written.at("attempts")));
    }
    if (kind == "drawn") {
        const Json &drawn = written.at("drawn");
        if (drawn.is_null()) {
            return Input::drew(laneOf(written.at("lane")), std::nullopt);
        }
        Https::Drawn what;
        what.nonce = drawn.at("nonce").get<std::string>();
        what.moment = std::chrono::milliseconds(drawn.at("moment_ms").get<std::int64_t>());
        return Input::drew(laneOf(written.at("lane")), what);
    }
    if (kind == "signed") {
        const Json &fields = written.at("fields");
        if (fields.is_null()) {
            return Input::signedWith(laneOf(written.at("lane")), std::nullopt);
        }
        return Input::signedWith(laneOf(written.at("lane")), headersOf(fields));
    }
    if (kind == "answered") {
        return Input::answered(laneOf(written.at("lane")), answerOf(written.at("outcome")));
    }
    if (kind == "woken") {
        return Input::woken(laneOf(written.at("lane")));
    }
    if (kind == "stop") {
        return Input::stop();
    }
    return std::nullopt;
}

// ── The C++ core's effects, written as the corpus writes them ──

const char *laneName(Lane lane) {
    return lane == Lane::Send ? "send" : "poll";
}

Json messagesOf(const std::vector<Message> &messages) {
    Json written = Json::array();
    for (const Message &message : messages) {
        written.push_back(hexOf(message));
    }
    return written;
}

Json eventOf(const LinkEvent &event) {
    switch (event.kind) {
    case LinkEvent::Kind::Ready:
        return Json{{"kind", "ready"}};
    case LinkEvent::Kind::Received:
        return Json{{"kind", "received"}, {"message", hexOf(event.message)}};
    case LinkEvent::Kind::Unsent:
        // The Rust event names the envelope and its attempts; the words are
        // the C++ shell's, for the row it raises.
        return Json{{"kind", "unsent"}, {"message", hexOf(event.message)}, {"attempts", attemptsJson(event.attempts)}};
    case LinkEvent::Kind::Refused:
        // The Rust event names the envelope, its attempts and the status.
        return Json{{"kind", "refused"},
                    {"message", hexOf(event.message)},
                    {"attempts", attemptsJson(event.attempts)},
                    {"status", event.status}};
    case LinkEvent::Kind::Expired:
        return Json{{"kind", "expired"}, {"message", hexOf(event.message)}};
    case LinkEvent::Kind::Lost:
        return Json{{"kind", "lost"}, {"words", event.words}};
    case LinkEvent::Kind::Interrupted:
        return Json{{"kind", "interrupted"}, {"words", event.words}};
    case LinkEvent::Kind::Restarted:
        return Json{{"kind", "restarted"}};
    case LinkEvent::Kind::Unauthenticated:
        return Json{{"kind", "unauthenticated"}, {"words", event.words}};
    case LinkEvent::Kind::Fenced:
        return Json{{"kind", "fenced"}, {"messages", messagesOf(event.messages)}};
    case LinkEvent::Kind::Fault:
        break;
    }
    // The C++ client's own, which no run of the corpus asks for.
    return Json{{"kind", "a fault of the C++ client's own"},
                {"reason", SCE::Mesh::reasonCodeString(event.error.reason)}};
}

Json requestOf(const HttpsRequest &request) {
    return Json{{"url", request.url},
                {"headers", fieldsOf(request.headers)},
                {"body", bodyOf(request.body)},
                {"timeout_ms", msOf(request.timeout)}};
}

Json waitOf(const Wait &wait) {
    const char *kind = "for";
    switch (wait.kind) {
    case Wait::Kind::For:
        kind = "for";
        break;
    case Wait::Kind::Spread:
        kind = "spread";
        break;
    case Wait::Kind::Until:
        kind = "until";
        break;
    }
    return Json{{"kind", kind}, {"ms", msOf(wait.duration)}};
}

Json taskOf(const Task &task) {
    switch (task.kind) {
    case Task::Kind::Draw:
        // The Rust core draws a nonce with every draw; a draw without one is
        // the C++ client's own (a bearer token), which no run asks for.
        return task.nonce ? Json{{"kind", "draw"}} : Json{{"kind", "a draw without a nonce"}};
    case Task::Kind::Sign:
        return Json{{"kind", "sign"},
                    {"target_uri", task.targetUri},
                    {"headers", fieldsOf(task.headers)},
                    {"created", task.created}};
    case Task::Kind::Carry:
        return Json{{"kind", "carry"}, {"request", requestOf(task.request)}};
    case Task::Kind::Wake:
        return Json{{"kind", "wake"}, {"wait", waitOf(task.wait)}};
    case Task::Kind::Stop:
        break;
    }
    return Json{{"kind", "stop"}};
}

Json effectOf(const Effect &effect) {
    switch (effect.kind) {
    case Effect::Kind::Count:
        return Json{{"count", SCE::Metrics::value(effect.outcome)}};
    case Effect::Kind::Tell:
        return Json{{"tell", eventOf(effect.event)}};
    case Effect::Kind::Ask:
        break;
    }
    return Json{{"ask", Json{{"lane", laneName(effect.lane)}, {"task", taskOf(effect.task)}}}};
}

// Every scenario the list names is one of the corpus, so the list cannot hold
// a name that excuses nothing. Red if a scenario is renamed or dropped in Rust
// and the list here is not.
// docs/adr/0181, D13: the statuses of tests/mesh/https_status_classes.json,
// which the Rust core is held to as well
// (https::client_core::tests::every_status_is_of_the_class_the_shared_vector_gives),
// are each of the class the vector gives. Red if classOf and the vector part.
TEST(HttpsClientCoreCorpus, EveryStatusIsOfTheClassTheSharedVectorGives) {
    std::ifstream in(SCE_HTTPS_STATUS_CLASSES_PATH);
    ASSERT_TRUE(in.is_open()) << SCE_HTTPS_STATUS_CLASSES_PATH;
    std::stringstream text;
    text << in.rdbuf();
    const Json vector = Json::parse(text.str());
    const Json &cases = vector.at("cases");
    ASSERT_FALSE(cases.empty());
    const std::array<std::pair<const char *, Https::StatusClass>, 7> classes = {{
        {"taken", Https::StatusClass::Taken},
        {"shed", Https::StatusClass::Shed},
        {"retry", Https::StatusClass::Retry},
        {"credential", Https::StatusClass::Credential},
        {"smaller", Https::StatusClass::Smaller},
        {"fence", Https::StatusClass::Fence},
        {"final", Https::StatusClass::Final},
    }};
    for (const Json &c : cases) {
        const auto status = c.at("status").get<std::uint16_t>();
        const auto name = c.at("class").get<std::string>();
        std::optional<Https::StatusClass> expected;
        for (const auto &entry : classes) {
            if (name == entry.first) {
                expected = entry.second;
            }
        }
        ASSERT_TRUE(expected.has_value()) << "a class the vector does not define: " << name;
        EXPECT_TRUE(Https::classOf(status) == *expected) << status;
    }
}

TEST(HttpsClientCoreCorpus, EveryRunNotServedIsAScenarioOfTheCorpus) {
    const Json written = corpus();
    const Json &scenarios = written.at("scenarios");
    for (const auto &entry : kUnserved) {
        bool found = false;
        for (const Json &scenario : scenarios) {
            found = found || scenario.at("name").get<std::string>() == entry.first;
        }
        EXPECT_TRUE(found) << entry.first << " is no scenario of the corpus; it was listed because " << entry.second;
    }
}

// Each run the C++ core serves gives, input by input, the effects the Rust
// core gave. Red at the first step of a run where the two cores part, naming
// the scenario, the run and the step.
TEST(HttpsClientCoreCorpus, EveryRunServedGivesTheEffectsTheRustCoreGave) {
    SCE::StandardHost::SodiumCoseCrypto crypto;
    ASSERT_TRUE(crypto.ready());
    const Json written = corpus();
    const Json &scenarios = written.at("scenarios");
    ASSERT_FALSE(scenarios.empty());
    std::size_t replayed = 0;
    for (const Json &scenario : scenarios) {
        const std::string name = scenario.at("name").get<std::string>();
        if (unserved(name)) {
            continue;
        }
        const Json &runs = scenario.at("runs");
        EXPECT_FALSE(runs.empty()) << name << " made no core";
        std::size_t runAt = 0;
        for (const Json &run : runs) {
            ClientCore core(settingsOf(run.at("settings"), &crypto));
            std::size_t stepAt = 0;
            for (const Json &step : run.at("steps")) {
                auto input = inputOf(step.at("input"));
                ASSERT_TRUE(input.has_value()) << name << " run " << runAt << " step " << stepAt
                                               << ": an input the C++ core has none for: " << step.at("input").dump();
                const std::vector<Effect> effects = core.step(std::move(*input));
                Json gave = Json::array();
                for (const Effect &effect : effects) {
                    gave.push_back(effectOf(effect));
                }
                const Json &expected = step.at("effects");
                if (gave != expected) {
                    ADD_FAILURE() << name << " run " << runAt << " step " << stepAt << " (" << step.at("input").dump()
                                  << ")\n  Rust: " << expected.dump() << "\n  C++:  " << gave.dump();
                    break;
                }
                ++stepAt;
            }
            ++runAt;
            ++replayed;
        }
    }
    EXPECT_GT(replayed, 0u);
}

}  // namespace
