// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// The decisions of the C++ client of the Mesh binding over HTTP
// (docs/adr/0181, D7). The contract is stated in
// mesh/transports/HttpsClientCore.h; Client (HttpsClient.cpp) is its shell.

#include "mesh/transports/HttpsClientCore.h"

#include "mesh/MeshEnvelopeCodec.h"

#include <algorithm>
#include <cstddef>
#include <initializer_list>
#include <iterator>
#include <limits>
#include <string>
#include <string_view>
#include <utility>

namespace SCE::Mesh::Https {

namespace {

/// The `step`-th wait of a schedule that starts at `initial` and grows by
/// `multiplier` up to `cap` (step 1 is `initial`).
std::chrono::milliseconds grow(std::chrono::milliseconds initial, double multiplier, std::chrono::milliseconds cap,
                               std::uint32_t step) {
    double wait = static_cast<double>(initial.count());
    const auto ceiling = static_cast<double>(cap.count());
    for (std::uint32_t i = 1; i < step && wait < ceiling; ++i) {
        wait *= multiplier;
    }
    return std::chrono::milliseconds(static_cast<long long>(std::min(wait, ceiling)));
}

/// `text` without the space around it.
std::string trimmed(std::string_view text) {
    constexpr std::string_view kSpace = " \t\r\n\v\f";
    const std::size_t begin = text.find_first_not_of(kSpace);
    if (begin == std::string_view::npos) {
        return std::string();
    }
    return std::string(text.substr(begin, text.find_last_not_of(kSpace) - begin + 1));
}

}  // namespace

CommunicationError linkError(ReasonCode reason, const std::string &target) {
    CommunicationError err;
    err.reason = reason;
    err.transport = kTransportName;
    err.target = target;
    return err;
}

// ── Inputs ──

Input Input::started() {
    Input input;
    input.kind = Kind::Started;
    return input;
}

Input Input::transmitted(MeshEnvelope queued) {
    Input input;
    input.kind = Kind::Transmitted;
    input.envelope = std::move(queued);
    return input;
}

Input Input::drew(Lane of, std::optional<Https::Drawn> what) {
    Input input;
    input.kind = Kind::Drawn;
    input.lane = of;
    input.drawn = std::move(what);
    return input;
}

Input Input::signedWith(Lane of, std::optional<std::vector<HttpsHeader>> made) {
    Input input;
    input.kind = Kind::Signed;
    input.lane = of;
    input.fields = std::move(made);
    return input;
}

Input Input::answered(Lane of, HttpsExchange came, std::chrono::system_clock::time_point when) {
    Input input;
    input.kind = Kind::Answered;
    input.lane = of;
    input.answer = std::move(came);
    input.at = when;
    return input;
}

Input Input::woken(Lane of) {
    Input input;
    input.kind = Kind::Woken;
    input.lane = of;
    return input;
}

Input Input::stop() {
    Input input;
    input.kind = Kind::Stop;
    return input;
}

// ── The core ──

ClientCore::ClientCore(CoreSettings settings) : settings_(std::move(settings)) {}

std::vector<Effect> ClientCore::step(Input input) {
    std::vector<Effect> effects;
    switch (input.kind) {
    case Input::Kind::Started:
        // The first poll is made at once.
        if (!stopped_ && poll_.phase == Phase::Idle) {
            begin(Lane::Poll, effects);
        }
        break;
    case Input::Kind::Transmitted:
        // What the router queues waits for the send lane's next exchange. A
        // wait of no time lets the router go on first, so that what it sends
        // together is carried together.
        if (!stopped_) {
            outbox_.push_back(Pending{std::move(input.envelope), 0});
            if (send_.phase == Phase::Idle) {
                waitFor(Lane::Send, Wait{Wait::Kind::For, std::chrono::milliseconds(0)}, effects);
            }
        }
        break;
    case Input::Kind::Drawn:
        takeDrawn(input.lane, std::move(input.drawn), effects);
        break;
    case Input::Kind::Signed:
        takeSigned(input.lane, std::move(input.fields), effects);
        break;
    case Input::Kind::Answered:
        takeAnswer(input.lane, input.answer, input.at, effects);
        break;
    case Input::Kind::Woken:
        wake(input.lane, effects);
        break;
    case Input::Kind::Stop:
        stop(effects);
        break;
    }
    return effects;
}

void ClientCore::begin(Lane lane, std::vector<Effect> &effects) {
    LaneState &line = state(lane);
    std::vector<MeshEnvelope> envelopes;
    if (lane == Lane::Send) {
        line.batch.clear();
        const std::size_t count = std::min(batchLimit_, outbox_.size());
        for (std::size_t i = 0; i < count; ++i) {
            line.batch.push_back(std::move(outbox_.front()));
            outbox_.pop_front();
        }
        envelopes.reserve(line.batch.size());
        for (const auto &pending : line.batch) {
            envelopes.push_back(pending.env);
        }
    }
    const std::chrono::milliseconds hold = lane == Lane::Poll ? settings_.hold : std::chrono::milliseconds(0);
    line.sent = Sent{acknowledged_, epoch_, std::string(), 0};
    // SCE_MESH.md section 22.1: the headers every request carries, the
    // acknowledgement and the incarnation it counts in (section 22.3; none
    // before the first `200`), the hold and the credential.
    HttpsRequest request;
    request.url = settings_.url;
    request.headers.emplace_back("Content-Type", kContentType);
    request.headers.emplace_back("Accept", kContentType);
    request.headers.emplace_back(kAckHeader, std::to_string(line.sent.ack));
    if (!line.sent.epoch.empty()) {
        request.headers.emplace_back(kEpochHeader, line.sent.epoch);
    }
    request.headers.emplace_back(kHoldHeader, std::to_string(hold.count()));
    // docs/adr/0117, D4: a client that signs signs the last value of the
    // freshness step its server gave it, and records which, so that a refusal
    // of it is told from one of another.
    if (settings_.signs && freshValue_) {
        request.headers.emplace_back(kFreshHeader, *freshValue_);
        line.sent.fresh = fresh_.generation;
    }
    if (lane == Lane::Send) {
        request.body = encodeBody(envelopes);
    }
    request.timeout = hold + kExchangeGrace;
    line.request = std::move(request);
    if (settings_.bearer || settings_.verify || settings_.signs) {
        // What the shell draws for the request: the token of a `bearer`
        // client, read before each exchange so a token the host renews is
        // used at once, and the nonce of a client that verifies or signs.
        line.phase = Phase::Drawing;
        Task task;
        task.kind = Task::Kind::Draw;
        task.nonce = settings_.verify.has_value() || settings_.signs;
        ask(lane, std::move(task), effects);
        return;
    }
    if (settings_.authorization) {
        line.request.headers.emplace_back("Authorization", *settings_.authorization);
    }
    carry(lane, effects);
}

void ClientCore::sendNext(std::vector<Effect> &effects) {
    if (outbox_.empty()) {
        send_.phase = Phase::Idle;
        return;
    }
    begin(Lane::Send, effects);
}

void ClientCore::takeDrawn(Lane lane, std::optional<Drawn> drawn, std::vector<Effect> &effects) {
    LaneState &line = state(lane);
    if (line.phase != Phase::Drawing) {
        return;
    }
    if (!drawn) {
        notMade(lane, effects);
        return;
    }
    const std::optional<std::string> authorization = settings_.bearer ? drawn->authorization : settings_.authorization;
    if (authorization) {
        line.request.headers.emplace_back("Authorization", *authorization);
    }
    // SCE_MESH.md section 22.9: a client that verifies or signs draws a nonce
    // for each exchange, which a response's signature covers so that it
    // answers this request alone; under the `key` authenticator the request
    // is signed over its body's digest.
    if (settings_.verify || settings_.signs) {
        line.sent.nonce = drawn->nonce;
        line.request.headers.emplace_back(Signatures::kNonceHeader, line.sent.nonce);
    }
    if (!settings_.signs) {
        carry(lane, effects);
        return;
    }
    const auto digest =
        settings_.crypto != nullptr ? Signatures::contentDigest(*settings_.crypto, line.request.body) : std::nullopt;
    if (!digest) {
        notMade(lane, effects);
        return;
    }
    line.request.headers.emplace_back(Signatures::kContentDigestHeader, *digest);
    line.phase = Phase::Signing;
    Task task;
    task.kind = Task::Kind::Sign;
    task.targetUri = settings_.targetUri;
    task.headers = line.request.headers;
    task.created = drawn->moment;
    ask(lane, std::move(task), effects);
}

void ClientCore::takeSigned(Lane lane, std::optional<std::vector<HttpsHeader>> fields, std::vector<Effect> &effects) {
    LaneState &line = state(lane);
    if (line.phase != Phase::Signing) {
        return;
    }
    if (!fields) {
        notMade(lane, effects);
        return;
    }
    line.request.headers.insert(line.request.headers.end(), std::make_move_iterator(fields->begin()),
                                std::make_move_iterator(fields->end()));
    carry(lane, effects);
}

void ClientCore::carry(Lane lane, std::vector<Effect> &effects) {
    LaneState &line = state(lane);
    line.phase = Phase::InFlight;
    Task task;
    task.kind = Task::Kind::Carry;
    task.request = std::move(line.request);
    line.request = HttpsRequest();
    ask(lane, std::move(task), effects);
}

void ClientCore::notMade(Lane lane, std::vector<Effect> &effects) {
    LaneState &line = state(lane);
    line.request = HttpsRequest();
    if (lane == Lane::Poll) {
        // No nonce or signature could be made: nothing left, so nothing is
        // lost, and the poll is made again on the backoff.
        line.failures += 1;
        waitFor(Lane::Poll, reconnectBackoff(line.failures), effects);
        return;
    }
    // Nothing left: the envelopes go again under the binding's retry policy,
    // or are told not sent.
    std::vector<Pending> batch = std::move(line.batch);
    line.batch.clear();
    failEnvelopes(std::move(batch), "no nonce or signature could be made for the exchange", true, effects);
}

void ClientCore::takeAnswer(Lane lane, const HttpsExchange &answer, std::chrono::system_clock::time_point at,
                            std::vector<Effect> &effects) {
    LaneState &line = state(lane);
    if (line.phase != Phase::InFlight) {
        return;
    }
    const Verdict verdict = judge(answer, line.sent, at, effects);
    if (verdict.kind == Verdict::Kind::Stale) {
        // docs/adr/0117, D4: a refusal for freshness took nothing in, on
        // either lane, and is the lanes' alike.
        takeRefusal(lane, answer, effects);
        return;
    }
    const Wait backoff = verdict.kind == Verdict::Kind::Taken ? Wait{} : reconnectBackoff(line.failures + 1);
    if (lane == Lane::Poll) {
        switch (verdict.kind) {
        case Verdict::Kind::Taken:
            line.failures = 0;
            // docs/adr/0117, D4: the present value of the freshness step,
            // which the next request signs.
            if (settings_.signs) {
                takeFresh(answer);
            }
            becomeReady(effects);
            takeIn(answer, line.sent, effects);
            begin(Lane::Poll, effects);
            break;
        case Verdict::Kind::Unverified:
            // SCE_MESH.md section 22.9: nothing of it is taken, so nothing is
            // acknowledged and readiness stands as it was; the router is told
            // once per run of them, and the poll is made again on the backoff.
            line.failures += 1;
            unauthenticated(verdict.error, effects);
            waitFor(Lane::Poll, backoff, effects);
            break;
        case Verdict::Kind::Shed:
            // A server shedding load is alive: readiness stands, and the
            // client waits at least as long as it was asked to, or on its own
            // backoff when the answer named no wait.
            line.failures += 1;
            waitFor(Lane::Poll, verdict.wait.count() > 0 ? Wait{Wait::Kind::For, verdict.wait} : backoff, effects);
            break;
        case Verdict::Kind::TooBig:
        case Verdict::Kind::Refused:
        case Verdict::Kind::Transient:
            // A refusal the server answered does not end readiness, since the
            // server is there (SCE_MESH.md section 22.4): the client stays as
            // ready as it was and polls again on its backoff.
            if (answer.status == 401) {
                refusedName(answer.status, effects);
            }
            line.failures += 1;
            waitFor(Lane::Poll, backoff, effects);
            break;
        case Verdict::Kind::Failed:
            // Only a failure at the transport ends readiness (section 22.4).
            line.failures += 1;
            becomeNotReady(verdict.error, effects);
            waitFor(Lane::Poll, backoff, effects);
            break;
        case Verdict::Kind::Stale:
            // takeRefusal's, above.
            break;
        }
        return;
    }

    // The send lane counts the sends not taken in, which the wait after a
    // shed send that named none grows with, as the poll's does.
    line.failures = verdict.kind == Verdict::Kind::Taken ? 0u : line.failures + 1u;
    std::vector<Pending> batch = std::move(line.batch);
    line.batch.clear();
    switch (verdict.kind) {
    case Verdict::Kind::Taken:
        if (settings_.signs) {
            takeFresh(answer);
        }
        becomeReady(effects);
        batchLimit_ = kMaxBatch;
        takeIn(answer, line.sent, effects);
        sendNext(effects);
        break;
    case Verdict::Kind::Unverified:
        // SCE_MESH.md section 22.9: nothing says the server took what the
        // request carried, so it is handed back as not sent, which a copy
        // sent again under the retry policy makes good (the server's
        // duplicate window drops one it took); nothing of the response is
        // taken, and the router is told once per run of them.
        unauthenticated(verdict.error, effects);
        failEnvelopes(std::move(batch), verdict.error, true, effects);
        break;
    case Verdict::Kind::Shed:
        putBack(std::move(batch));
        waitFor(Lane::Send, verdict.wait.count() > 0 ? Wait{Wait::Kind::For, verdict.wait} : backoff, effects);
        break;
    case Verdict::Kind::TooBig:
        if (batch.size() > 1) {
            // The body was too big for the server, not each envelope: carry
            // them again in smaller sends.
            batchLimit_ = std::max<std::size_t>(1, batch.size() / 2);
            putBack(std::move(batch));
            sendNext(effects);
        } else {
            failEnvelopes(std::move(batch), verdict.error, false, effects);
        }
        break;
    case Verdict::Kind::Refused:
        if (answer.status == 401) {
            refusedName(answer.status, effects);
        }
        failEnvelopes(std::move(batch), verdict.error, false, effects);
        break;
    case Verdict::Kind::Transient:
        failEnvelopes(std::move(batch), verdict.error, true, effects);
        break;
    case Verdict::Kind::Failed:
        becomeNotReady(verdict.error, effects);
        failEnvelopes(std::move(batch), verdict.error, true, effects);
        break;
    case Verdict::Kind::Stale:
        // takeRefusal's, above.
        break;
    }
}

void ClientCore::wake(Lane lane, std::vector<Effect> &effects) {
    LaneState &line = state(lane);
    if (line.phase != Phase::Waiting) {
        return;
    }
    if (lane == Lane::Poll) {
        begin(Lane::Poll, effects);
    } else {
        sendNext(effects);
    }
}

void ClientCore::stop(std::vector<Effect> &effects) {
    if (stopped_) {
        return;
    }
    // What the outbox still holds, and what an exchange in flight carries,
    // is let go.
    stopped_ = true;
    outbox_.clear();
    for (const Lane lane : {Lane::Poll, Lane::Send}) {
        LaneState &line = state(lane);
        line.phase = Phase::Stopped;
        line.batch.clear();
        line.request = HttpsRequest();
        Task task;
        task.kind = Task::Kind::Stop;
        ask(lane, std::move(task), effects);
    }
}

ClientCore::Verdict ClientCore::judge(const HttpsExchange &answer, const Sent &sent,
                                      std::chrono::system_clock::time_point at, std::vector<Effect> &effects) {
    // SCE_MESH.md section 22.4: what an answer is, by the section's status
    // table: no response is a failure at the transport, `200` is taken in,
    // `429` and `503` are load shed with the `Retry-After` they ask for, and
    // any other status leaves the request's envelopes not sent.
    //
    // docs/adr/0109, D16: every exchange is reported by the status its server
    // answered, and one that got no response as none.
    Effect count;
    count.kind = Effect::Kind::Count;
    count.outcome = answer.kind == HttpsExchange::Kind::Failure ? SCE::Metrics::ExchangeOutcome::NoResponse
                                                                : SCE::Metrics::exchangeOutcomeOf(answer.status);
    effects.push_back(std::move(count));
    Verdict verdict;
    if (answer.kind == HttpsExchange::Kind::Failure) {
        verdict.kind = Verdict::Kind::Failed;
        verdict.error = std::string("no response (") + failureName(answer.failure) + ")";
        if (!answer.detail.empty()) {
            verdict.error += ": " + answer.detail;
        }
        return verdict;
    }
    verdict.error = "HTTP " + std::to_string(answer.status);
    const std::uint16_t status = answer.status;
    if (status == 200) {
        verdict.kind = Verdict::Kind::Taken;
        // SCE_MESH.md section 22.9: under `verify:` a `200` is the server's
        // only when a key of the trust set signed it for this request.
        if (settings_.verify && settings_.crypto != nullptr) {
            const auto refusal = Signatures::verifyResponse(*settings_.crypto, *settings_.verify, answer.status,
                                                            answer.headers, answer.body, answeredBy(sent));
            if (refusal != Signatures::Refusal::None) {
                verdict.kind = Verdict::Kind::Unverified;
                verdict.error = Signatures::refusalText(refusal);
            }
        }
    } else if (status == 401 && settings_.signs && headerValue(answer.headers, kFreshHeader)) {
        // docs/adr/0117, D4: a refusal of the request for its freshness, which
        // gives the present value of the step. Under `verify:` it is the
        // server's only when a key of the trust set signed it for this
        // request, and one that gives no value of the profile is a refusal of
        // the name as any other `401` is.
        verdict.kind = FreshStep::stepOf(*headerValue(answer.headers, kFreshHeader)) ? Verdict::Kind::Stale
                                                                                     : Verdict::Kind::Refused;
        if (settings_.verify && settings_.crypto != nullptr) {
            const auto refusal = Signatures::verifyRefusal(*settings_.crypto, *settings_.verify, answer.status,
                                                           answer.headers, answer.body, answeredBy(sent));
            if (refusal != Signatures::Refusal::None) {
                verdict.kind = Verdict::Kind::Unverified;
                verdict.error = Signatures::refusalText(refusal);
            }
        }
    } else if (status == 429 || status == 503) {
        verdict.kind = Verdict::Kind::Shed;
        if (const auto value = headerValue(answer.headers, "Retry-After")) {
            if (const auto wait = retryAfter(*value, at)) {
                verdict.wait = *wait;
            }
        }
    } else if (status == 413) {
        verdict.kind = Verdict::Kind::TooBig;
    } else if (status == 408 || (status >= 500 && status <= 599)) {
        verdict.kind = Verdict::Kind::Transient;
    } else {
        verdict.kind = Verdict::Kind::Refused;
    }
    return verdict;
}

Signatures::Answered ClientCore::answeredBy(const Sent &sent) const {
    return Signatures::Answered{settings_.targetUri, std::to_string(sent.ack), sent.nonce, std::nullopt};
}

bool ClientCore::takeFresh(const HttpsExchange &answer) {
    const auto field = headerValue(answer.headers, kFreshHeader);
    if (!field) {
        return false;
    }
    const std::string value = trimmed(*field);
    const auto step = FreshStep::stepOf(value);
    if (!step) {
        return false;
    }
    const bool other = freshValue_ != value;
    if (fresh_.give(*step, other)) {
        freshValue_ = value;
    }
    return true;
}

void ClientCore::takeRefusal(Lane lane, const HttpsExchange &answer, std::vector<Effect> &effects) {
    LaneState &line = state(lane);
    // The verdict was Stale, so the answer gives a value of the profile.
    takeFresh(answer);
    // Nothing of the request was taken in: what it carried goes again first.
    std::vector<Pending> batch = std::move(line.batch);
    line.batch.clear();
    putBack(std::move(batch));
    if (fresh_.againAtOnce(line.sent.fresh)) {
        if (lane == Lane::Poll) {
            begin(Lane::Poll, effects);
        } else {
            sendNext(effects);
        }
        return;
    }
    line.failures += 1;
    waitFor(lane, reconnectBackoff(line.failures), effects);
}

void ClientCore::takeIn(const HttpsExchange &answer, const Sent &sent, std::vector<Effect> &effects) {
    // The incarnation the response's numbers count in (SCE_MESH.md section
    // 22.3); a client takes no body of a `200` without it (section 22.2).
    const auto epochText = headerValue(answer.headers, kEpochHeader);
    if (!epochText || !isEpoch(*epochText)) {
        if (!answer.body.empty()) {
            // Without an incarnation the numbers say nothing the client can
            // acknowledge, so the body is reported once here and not taken.
            auto err = linkError(ReasonCode::EnvelopeCorrupt, settings_.target);
            err.codec = "cbor";
            err.detail = "a response body without a valid Sce-Mesh-Epoch";
            fault(std::move(err), effects);
        }
        return;
    }

    // The numbering the client knows; one it has left since the request went,
    // because the other exchange's response named a newer one, whose numbers
    // above what the request acknowledged are handed on and the section 10.5
    // window drops what arrived before; or a mailbox that numbers anew (a
    // server that started again with it empty), in which the acknowledgement
    // starts over at 0.
    //
    // A new incarnation that replaces one the client knew says the mailbox
    // that held what the server sent this machine, a reply among it, is gone
    // (SCE_MESH.md section 22.4): the router is told before this response's
    // envelopes, and sends again each request still waiting on the peer. The
    // first incarnation the client learns replaces none.
    bool current = true;
    if (*epochText != epoch_) {
        if (!sent.epoch.empty() && *epochText == sent.epoch) {
            current = false;
        } else {
            const bool replaced = !epoch_.empty();
            epoch_ = *epochText;
            acknowledged_ = 0;
            if (replaced) {
                LinkEvent restarted;
                restarted.kind = LinkEvent::Kind::Restarted;
                tell(std::move(restarted), effects);
            }
        }
    }
    if (answer.body.empty()) {
        return;
    }
    const auto firstText = headerValue(answer.headers, kFirstHeader);
    const auto first = firstText ? parseUnsigned(*firstText) : std::nullopt;
    if (!first || *first == 0) {
        // Without a number nothing in the body can be acknowledged, so it is
        // reported once here and carried again by the server.
        auto err = linkError(ReasonCode::EnvelopeCorrupt, settings_.target);
        err.codec = "cbor";
        err.detail = "a response body without a valid Sce-Mesh-First";
        fault(std::move(err), effects);
        return;
    }
    std::vector<std::pair<std::size_t, std::size_t>> items;
    std::size_t brokenAt = 0;
    const bool whole = splitCborSequence(answer.body.data(), answer.body.size(), items, brokenAt);

    const std::uint64_t taken = current ? acknowledged_ : sent.ack;
    for (std::size_t i = 0; i < items.size(); ++i) {
        const std::uint64_t number = *first + i;
        if (number <= taken) {
            // Carried again because a response was lost; taken in before.
            continue;
        }
        MeshEnvelope env;
        if (decodeEnvelope(answer.body.data() + items[i].first, items[i].second, env)) {
            LinkEvent received;
            received.kind = LinkEvent::Kind::Receive;
            received.envelope = std::move(env);
            tell(std::move(received), effects);
        } else {
            auto err = linkError(ReasonCode::EnvelopeCorrupt, settings_.target);
            err.codec = "cbor";
            err.position = static_cast<std::int64_t>(items[i].first);
            fault(std::move(err), effects);
        }
        if (current) {
            acknowledged_ = number;
        }
    }
    if (!whole) {
        // The item that does not parse is acknowledged with the ones before
        // it, so the server drops it and the next response carries the rest.
        auto err = linkError(ReasonCode::EnvelopeCorrupt, settings_.target);
        err.codec = "cbor";
        err.position = static_cast<std::int64_t>(brokenAt);
        fault(std::move(err), effects);
        const std::uint64_t broken = *first + items.size();
        if (current && broken > acknowledged_) {
            acknowledged_ = broken;
        }
    }
}

void ClientCore::becomeReady(std::vector<Effect> &effects) {
    refused_ = false;
    unauthenticated_ = false;
    if (readiness_ == Readiness::Ready) {
        return;
    }
    readiness_ = Readiness::Ready;
    LinkEvent ready;
    ready.kind = LinkEvent::Kind::Ready;
    tell(std::move(ready), effects);
}

void ClientCore::becomeNotReady(const std::string &why, std::vector<Effect> &effects) {
    if (readiness_ == Readiness::NotReady) {
        return;
    }
    readiness_ = Readiness::NotReady;
    LinkEvent notReady;
    notReady.kind = LinkEvent::Kind::NotReady;
    notReady.error = linkError(ReasonCode::TransportUnavailable, settings_.target);
    notReady.error.detail = why;
    tell(std::move(notReady), effects);
}

void ClientCore::refusedName(std::uint16_t status, std::vector<Effect> &effects) {
    if (refused_) {
        return;
    }
    refused_ = true;
    auto err = linkError(ReasonCode::Unauthorized, settings_.target);
    err.transport_status = std::to_string(status);
    fault(std::move(err), effects);
}

void ClientCore::unauthenticated(const std::string &why, std::vector<Effect> &effects) {
    if (unauthenticated_) {
        return;
    }
    unauthenticated_ = true;
    auto err = linkError(ReasonCode::ResponseUnauthenticated, settings_.target);
    err.detail = why;
    fault(std::move(err), effects);
}

void ClientCore::failEnvelopes(std::vector<Pending> batch, const std::string &why, bool retryable,
                               std::vector<Effect> &effects) {
    // SCE_MESH.md section 22.4: envelopes no answered exchange took are row 2
    // (`sendFailed`) without a retry policy, and under one are sent again
    // until they are row 3 (`deliveryExhausted`).
    if (!settings_.retry) {
        for (const auto &pending : batch) {
            auto err = linkError(ReasonCode::SendFailed, settings_.target);
            err.transport_error = why;
            err.envelope_id = pending.env.id;
            fault(std::move(err), effects);
        }
        sendNext(effects);
        return;
    }
    std::vector<Pending> again;
    std::uint32_t fewest = std::numeric_limits<std::uint32_t>::max();
    for (auto &pending : batch) {
        pending.attempts += 1;
        if (!retryable || pending.attempts > settings_.retry->max_retries) {
            auto err = linkError(ReasonCode::DeliveryExhausted, settings_.target);
            err.transport_error = why;
            err.attempts = static_cast<std::int64_t>(pending.attempts);
            err.envelope_id = pending.env.id;
            fault(std::move(err), effects);
        } else {
            fewest = std::min(fewest, pending.attempts);
            again.push_back(std::move(pending));
        }
    }
    if (again.empty()) {
        sendNext(effects);
        return;
    }
    putBack(std::move(again));
    waitFor(Lane::Send, backoffFor(fewest), effects);
}

void ClientCore::putBack(std::vector<Pending> batch) {
    outbox_.insert(outbox_.begin(), std::make_move_iterator(batch.begin()), std::make_move_iterator(batch.end()));
}

Wait ClientCore::backoffFor(std::uint32_t attempts) const {
    const RetryPolicy &policy = *settings_.retry;
    return Wait{Wait::Kind::Spread,
                grow(policy.initial_backoff, policy.backoff_multiplier, policy.max_backoff, attempts)};
}

Wait ClientCore::reconnectBackoff(std::uint32_t failures) const {
    const std::uint32_t step = std::max<std::uint32_t>(1, failures);
    if (settings_.retry) {
        return backoffFor(step);
    }
    return Wait{Wait::Kind::For, grow(kInitialReconnectBackoff, 2.0, kMaxReconnectBackoff, step)};
}

void ClientCore::ask(Lane lane, Task task, std::vector<Effect> &effects) {
    Effect effect;
    effect.kind = Effect::Kind::Ask;
    effect.lane = lane;
    effect.task = std::move(task);
    effects.push_back(std::move(effect));
}

void ClientCore::waitFor(Lane lane, Wait wait, std::vector<Effect> &effects) {
    state(lane).phase = Phase::Waiting;
    Task task;
    task.kind = Task::Kind::Wake;
    task.wait = wait;
    ask(lane, std::move(task), effects);
}

void ClientCore::tell(LinkEvent event, std::vector<Effect> &effects) {
    Effect effect;
    effect.kind = Effect::Kind::Tell;
    effect.event = std::move(event);
    effects.push_back(std::move(effect));
}

void ClientCore::fault(CommunicationError err, std::vector<Effect> &effects) {
    LinkEvent event;
    event.kind = LinkEvent::Kind::Fault;
    event.error = std::move(err);
    tell(std::move(event), effects);
}

}  // namespace SCE::Mesh::Https
