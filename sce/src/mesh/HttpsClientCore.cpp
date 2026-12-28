// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// The decisions of the C++ client of the Mesh binding over HTTP
// (docs/adr/0181, D7), the Rust core's (backends/rust/mesh/src/https/
// client_core.rs) restated step for step. The contract is stated in
// mesh/transports/HttpsClientCore.h; Client (HttpsClient.cpp) is its shell.

#include "mesh/transports/HttpsClientCore.h"

#include "mesh/MeshEnvelope.h"
#include "mesh/MeshEnvelopeCodec.h"

#include <algorithm>
#include <cstddef>
#include <iterator>
#include <limits>
#include <string>
#include <string_view>
#include <utility>

namespace SCE::Mesh::Https {

namespace {

/// What a stop tells, and what it hands back as.
constexpr const char *kStoppedWords = "the HTTPS client stopped";

/// The words of an exchange that got no response, as the Rust core's
/// `HttpsFailure` says them: the kind's, or the adapter's own for any other.
std::string failureWords(const HttpsExchange &answer) {
    switch (answer.failure) {
    case HttpsExchange::Failure::Connect:
        return "no connection could be opened";
    case HttpsExchange::Failure::Tls:
        return "the TLS handshake failed";
    case HttpsExchange::Failure::Proxy:
        return "the proxy refused the tunnel";
    case HttpsExchange::Failure::Timeout:
        return "the exchange timed out";
    case HttpsExchange::Failure::Other:
        break;
    }
    return answer.detail;
}

/// A decimal number as a field carries it, read as the Rust core reads one
/// (`str::parse` after `trim`): one `+` before the digits is taken.
std::optional<std::uint64_t> fieldNumber(std::string_view text) {
    text = trimField(text);
    if (!text.empty() && text.front() == '+') {
        text.remove_prefix(1);
    }
    return parseUnsigned(text);
}

/// The envelope `message` is, when it is one.
std::optional<MeshEnvelope> envelopeOf(const Message &message) {
    MeshEnvelope env;
    if (!decodeEnvelope(message.data(), message.size(), env)) {
        return std::nullopt;
    }
    return env;
}

/// The number the sender gave the envelope `message` carries in its stream
/// (`sequence_no`), when it is an envelope that carries one.
std::optional<std::uint64_t> numberOf(const Message &message) {
    const auto env = envelopeOf(message);
    return env ? env->sequence_no : std::nullopt;
}

/// The deadline of the envelope `message` is (`deadline_unix_ms`), when it is
/// one that has one.
std::optional<std::uint64_t> deadlineOf(const Message &message) {
    const auto env = envelopeOf(message);
    return env ? env->deadline_unix_ms : std::nullopt;
}

/// What the field kUntakenHeader says was not taken in.
struct Untaken {
    /// The places of the envelopes in the request's body, ascending.
    std::vector<std::size_t> places;
    std::chrono::milliseconds after{0};
};

/// `count` milliseconds, held to the longest a duration of them holds.
std::chrono::milliseconds millisecondsHeld(std::uint64_t count) {
    using Rep = std::chrono::milliseconds::rep;
    const auto most = static_cast<std::uint64_t>(std::numeric_limits<Rep>::max());
    return std::chrono::milliseconds(static_cast<Rep>(std::min(count, most)));
}

/// What the field `text` of an answer to a request that carried `carried`
/// envelopes says was not taken in; none for a text of another form, or one
/// that names a place the request did not have.
std::optional<Untaken> readUntaken(std::string_view text, std::size_t carried) {
    constexpr std::string_view kAfter = ";after=";
    text = trimField(text);
    const auto end = text.find(kAfter);
    if (end == std::string_view::npos) {
        return std::nullopt;
    }
    const auto after = parseUnsigned(text.substr(end + kAfter.size()));
    if (!after) {
        return std::nullopt;
    }
    Untaken untaken;
    untaken.after = millisecondsHeld(*after);
    std::string_view ranges = text.substr(0, end);
    for (;;) {
        const auto comma = ranges.find(',');
        const std::string_view range = ranges.substr(0, comma);
        const auto dash = range.find('-');
        const auto first = parseUnsigned(range.substr(0, dash));
        const auto last = dash == std::string_view::npos ? first : parseUnsigned(range.substr(dash + 1));
        if (!first || !last || *first > *last || *last >= carried ||
            (!untaken.places.empty() && untaken.places.back() >= *first)) {
            return std::nullopt;
        }
        for (std::uint64_t place = *first; place <= *last; ++place) {
            untaken.places.push_back(static_cast<std::size_t>(place));
        }
        if (comma == std::string_view::npos) {
            return untaken;
        }
        ranges.remove_prefix(comma + 1);
    }
}

bool holds(const std::vector<Message> &messages, const Message &message) {
    return std::find(messages.begin(), messages.end(), message) != messages.end();
}

/// The envelopes a body carries, in order (SCE_MESH.md section 22.2), each
/// one CBOR data item; bytes from which no item can be read are one last
/// piece, so that nothing is dropped unseen.
std::vector<Message> splitSequence(const std::vector<std::uint8_t> &body) {
    std::vector<std::pair<std::size_t, std::size_t>> items;
    std::size_t brokenAt = 0;
    const bool whole = splitCborSequence(body.data(), body.size(), items, brokenAt);
    std::vector<Message> messages;
    messages.reserve(items.size() + 1);
    for (const auto &item : items) {
        const auto start = body.begin() + static_cast<std::ptrdiff_t>(item.first);
        messages.emplace_back(start, start + static_cast<std::ptrdiff_t>(item.second));
    }
    if (!whole) {
        messages.emplace_back(body.begin() + static_cast<std::ptrdiff_t>(brokenAt), body.end());
    }
    return messages;
}

/// `seconds` as milliseconds, held to the longest a duration of them holds.
std::chrono::milliseconds millisecondsOf(std::uint64_t seconds) {
    using Rep = std::chrono::milliseconds::rep;
    constexpr auto kMost = static_cast<std::uint64_t>(std::numeric_limits<Rep>::max() / 1000);
    return std::chrono::milliseconds(static_cast<Rep>(std::min(seconds, kMost)) * 1000);
}

}  // namespace

StatusClass classOf(std::uint16_t status) {
    switch (status) {
    case 200:
        return StatusClass::Taken;
    case 401:
        return StatusClass::Credential;
    case 408:
    case 421:
    case 425:
        return StatusClass::Retry;
    case 412:
        return StatusClass::Fence;
    case 413:
        return StatusClass::Smaller;
    case 429:
    case 503:
        return StatusClass::Shed;
    case 501:
    case 505:
        return StatusClass::Final;
    default:
        break;
    }
    return status >= 500 && status <= 599 ? StatusClass::Retry : StatusClass::Final;
}

CommunicationError linkError(ReasonCode reason, const std::string &target) {
    CommunicationError err;
    err.reason = reason;
    err.transport = kTransportName;
    err.target = target;
    return err;
}

std::chrono::milliseconds Backoff::baseDelay(std::uint32_t attempt) const {
    const double grow = factor < 1.0 ? 1.0 : factor;
    const auto ceiling = static_cast<double>(max.count());
    double delay = static_cast<double>(std::min(initial, max).count());
    for (std::uint32_t i = 0; i < attempt; ++i) {
        if (delay >= ceiling || delay <= 0.0 || !(grow > 1.0)) {
            break;
        }
        delay = std::min(delay * grow, ceiling);
    }
    return std::chrono::milliseconds(static_cast<std::chrono::milliseconds::rep>(delay));
}

// ── Inputs ──

Input Input::started() {
    Input input;
    input.kind = Kind::Started;
    return input;
}

Input Input::transmitted(Message sent, RetryAttempts made) {
    Input input;
    input.kind = Kind::Transmitted;
    input.message = std::move(sent);
    input.attempts = made;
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

Input Input::answered(Lane of, HttpsExchange came) {
    Input input;
    input.kind = Kind::Answered;
    input.lane = of;
    input.answer = std::move(came);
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

ClientCore::ClientCore(CoreSettings settings) : settings_(std::move(settings)) {
    if (settings_.instance) {
        membership_ = Membership{};
    }
}

std::vector<Effect> ClientCore::step(Input input) {
    std::vector<Effect> effects;
    switch (input.kind) {
    case Input::Kind::Started:
        start(effects);
        break;
    case Input::Kind::Transmitted:
        transmit(std::move(input.message), input.attempts, effects);
        break;
    case Input::Kind::Drawn:
        takeDrawn(input.lane, std::move(input.drawn), effects);
        break;
    case Input::Kind::Signed:
        takeSigned(input.lane, std::move(input.fields), effects);
        break;
    case Input::Kind::Answered:
        takeAnswer(input.lane, input.answer, effects);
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

void ClientCore::start(std::vector<Effect> &effects) {
    // The first poll is made at once.
    if (poll_.phase == Phase::Idle) {
        waitFor(Lane::Poll, Https::Wait{Https::Wait::Kind::For, std::chrono::milliseconds(0)}, effects);
    }
}

void ClientCore::transmit(Message message, RetryAttempts attempts, std::vector<Effect> &effects) {
    // What the router sends waits for the send lane's next exchange; a wait of
    // no time lets the router go on first, so that what it sends together is
    // carried together. A client that stopped hands it back. Either way it
    // keeps the attempts it came with (docs/adr/0181, D12).
    if (stopped_) {
        std::vector<Pending> refused;
        refused.push_back(Pending{std::move(message), attempts});
        handBack(std::move(refused), kStoppedWords, effects);
        return;
    }
    const auto deadline = deadlineOf(message);
    outbox_.push_back(Pending{std::move(message), attempts, false, false, false, deadline});
    if (rests(Lane::Send)) {
        waitFor(Lane::Send, Https::Wait{Https::Wait::Kind::For, std::chrono::milliseconds(0)}, effects);
    }
}

void ClientCore::wake(Lane lane, std::vector<Effect> &effects) {
    if (state(lane).phase == Phase::Waiting || state(lane).phase == Phase::Resting) {
        begin(lane, effects);
    }
}

void ClientCore::stop(std::vector<Effect> &effects) {
    // No exchange is begun after this, what waits, what the server left out
    // before the rest, is handed back, and the server is lost: a request
    // waiting on it can be answered only by an exchange this client makes. A
    // lane with an exchange begun is over once that exchange ended.
    if (stopped_) {
        return;
    }
    stopped_ = true;
    std::vector<Pending> waiting;
    waiting.reserve(leftOut_.size() + outbox_.size());
    for (LeftOut &left : leftOut_) {
        waiting.push_back(std::move(left.pending));
    }
    leftOut_.clear();
    std::move(outbox_.begin(), outbox_.end(), std::back_inserter(waiting));
    outbox_.clear();
    handBack(std::move(waiting), kStoppedWords, effects);
    ready_ = false;
    LinkEvent lost;
    lost.kind = LinkEvent::Kind::Lost;
    lost.words = kStoppedWords;
    tell(std::move(lost), effects);
    for (const Lane lane : {Lane::Poll, Lane::Send}) {
        if (rests(lane) || state(lane).phase == Phase::Waiting) {
            end(lane, effects);
        }
    }
}

void ClientCore::begin(Lane lane, std::vector<Effect> &effects) {
    if (lane == Lane::Send && readsTheMoment()) {
        state(lane).phase = Phase::Reading;
        Task task;
        task.kind = Task::Kind::Draw;
        // The nonce the request may need is drawn with the moment; the
        // C++ client's own `bearer` request needs none of its own.
        task.nonce = !settings_.bearer || settings_.verify.has_value() || settings_.signs;
        ask(lane, std::move(task), effects);
        return;
    }
    make(lane, nullptr, effects);
}

bool ClientCore::readsTheMoment() const {
    return !leftOut_.empty() || std::any_of(outbox_.begin(), outbox_.end(),
                                            [](const Pending &pending) { return pending.deadline.has_value(); });
}

void ClientCore::withdrawExpired(std::chrono::milliseconds moment, std::vector<Effect> &effects) {
    const auto now = moment.count() < 0 ? std::uint64_t{0} : static_cast<std::uint64_t>(moment.count());
    const auto isPast = [now](const Pending &pending) { return pending.deadline && *pending.deadline <= now; };
    const auto withdraw = [this, &effects](Pending &pending) {
        if (membership_) {
            auto &uncovered = membership_->uncovered;
            uncovered.erase(std::remove(uncovered.begin(), uncovered.end(), pending.message), uncovered.end());
        }
        LinkEvent expired;
        expired.kind = LinkEvent::Kind::Expired;
        expired.message = std::move(pending.message);
        tell(std::move(expired), effects);
    };
    std::deque<LeftOut> left;
    for (LeftOut &item : leftOut_) {
        if (isPast(item.pending)) {
            withdraw(item.pending);
        } else {
            left.push_back(std::move(item));
        }
    }
    leftOut_ = std::move(left);
    std::deque<Pending> waiting;
    for (Pending &pending : outbox_) {
        if (isPast(pending)) {
            withdraw(pending);
        } else {
            waiting.push_back(std::move(pending));
        }
    }
    outbox_ = std::move(waiting);
}

std::vector<ClientCore::Pending> ClientCore::leaveOut(std::vector<Pending> carried,
                                                      const std::vector<std::size_t> &places,
                                                      std::chrono::milliseconds after) {
    std::vector<Pending> taken;
    for (std::size_t place = 0; place < carried.size(); ++place) {
        if (!std::binary_search(places.begin(), places.end(), place)) {
            taken.push_back(std::move(carried[place]));
            continue;
        }
        carried[place].leftOut = true;
        leftOut_.push_back(LeftOut{std::move(carried[place]), after, std::nullopt});
    }
    return taken;
}

void ClientCore::bringBack(std::chrono::milliseconds moment) {
    // A wait that began now, or that a clock set back made longer than was
    // asked, is as long as was asked.
    std::vector<Pending> due;
    std::deque<LeftOut> left;
    for (LeftOut &item : leftOut_) {
        const auto latest = item.after > std::chrono::milliseconds::max() - moment ? std::chrono::milliseconds::max()
                                                                                   : moment + item.after;
        item.due = item.due ? std::min(*item.due, latest) : latest;
        if (*item.due <= moment) {
            due.push_back(std::move(item.pending));
        } else {
            left.push_back(std::move(item));
        }
    }
    leftOut_ = std::move(left);
    putBack(std::move(due));
}

void ClientCore::rest(Lane lane, std::vector<Effect> &effects) {
    if (lane == Lane::Poll || leftOut_.empty()) {
        state(lane).phase = Phase::Idle;
        return;
    }
    // Until the lane has something to do about one: to carry it again, or to
    // say that its deadline passed; or, where no moment could be read, for the
    // lane's backoff.
    std::optional<std::chrono::milliseconds> next;
    for (const LeftOut &item : leftOut_) {
        if (!item.due) {
            continue;
        }
        const auto moment =
            item.pending.deadline ? std::min(*item.due, millisecondsHeld(*item.pending.deadline)) : *item.due;
        next = next ? std::min(*next, moment) : moment;
    }
    waitFor(lane, next ? Https::Wait{Https::Wait::Kind::Until, *next} : backOff(lane), effects);
    state(lane).phase = Phase::Resting;
}

bool ClientCore::rests(Lane lane) {
    const Phase phase = state(lane).phase;
    return phase == Phase::Idle || phase == Phase::Resting;
}

bool ClientCore::mayCarry() const {
    return !outbox_.empty() && withinTheBound(outbox_.front(), 0, lowestLeftOut());
}

bool ClientCore::withinTheBound(const Pending &pending, std::size_t carried,
                                std::optional<std::uint64_t> lowest) const {
    if (carried + leftOut_.size() >= kPartialMost) {
        return false;
    }
    if (pending.leftOut || !lowest) {
        return true;
    }
    const auto number = numberOf(pending.message);
    return !number || *number < *lowest || *number - *lowest < kPartialMost;
}

std::optional<std::uint64_t> ClientCore::lowestLeftOut() const {
    std::optional<std::uint64_t> lowest;
    const auto consider = [&lowest](const Pending &pending) {
        if (const auto number = numberOf(pending.message)) {
            lowest = lowest ? std::min(*lowest, *number) : *number;
        }
    };
    for (const LeftOut &item : leftOut_) {
        consider(item.pending);
    }
    for (const Pending &pending : outbox_) {
        if (pending.leftOut) {
            consider(pending);
        }
    }
    return lowest;
}

void ClientCore::make(Lane lane, const std::optional<Drawn> *read, std::vector<Effect> &effects) {
    // A poll carries nothing and is held; a send carries what the outbox
    // holds, up to the bound of one exchange, asks for no hold, and is not
    // made while the outbox holds nothing. An instance joins first
    // (docs/adr/0113, D4): while it holds no incarnation the poll lane's
    // exchange is a join, which names none, carries nothing and asks for no
    // hold, and the send lane waits. Of what the server left out nothing is
    // kept without an incarnation.
    LaneState &line = state(lane);
    std::vector<Pending> carried;
    std::chrono::milliseconds hold{0};
    Asked asked = Asked::Nothing;
    std::uint64_t under = 0;
    if (membership_ && !membership_->incarnation) {
        if (lane == Lane::Send) {
            line.phase = Phase::Idle;
            return;
        }
        asked = Asked::Join;
    } else {
        if (lane == Lane::Send && !mayCarry()) {
            rest(lane, effects);
            return;
        }
        if (membership_) {
            asked = Asked::Under;
            under = *membership_->incarnation;
        }
        if (lane == Lane::Poll) {
            hold = settings_.hold;
        } else {
            carried = takeOutbox();
        }
    }
    const Mark mark{ack_, epoch_};
    // SCE_MESH.md section 22.1: what every request carries besides its body,
    // the media type of the framing of section 22.2, the acknowledgement and
    // the incarnation it counts in (none before the first `200`), the hold,
    // and the credential.
    HttpsRequest request;
    request.url = settings_.url;
    request.headers.emplace_back("Content-Type", kContentType);
    request.headers.emplace_back(kAckHeader, std::to_string(mark.ack));
    request.headers.emplace_back(kHoldHeader, std::to_string(hold.count()));
    // docs/adr/0248, D5: the client goes on without some of what it carried.
    if (!carried.empty()) {
        request.headers.emplace_back(kPartialHeader, kPartial);
    }
    if (!mark.epoch.empty()) {
        request.headers.emplace_back(kEpochHeader, mark.epoch);
    }
    // docs/adr/0117, D4: a client that signs signs the last value of the
    // freshness step its server gave it, and records which, so that a refusal
    // of it is told from one of another.
    std::uint64_t fresh = 0;
    if (settings_.signs && freshValue_) {
        request.headers.emplace_back(kFreshHeader, *freshValue_);
        fresh = fresh_.generation;
    }
    // docs/adr/0113, D4 and D5: an exchange under an incarnation names it, and
    // carries the lowest number whose answer the instance has not; a join
    // names none.
    if (asked == Asked::Under) {
        const std::uint64_t lowWater = carrying(carried);
        request.headers.emplace_back(kIfMatchHeader, entityTag(under));
        request.headers.emplace_back(kMarkHeader, std::to_string(lowWater));
    }
    if (settings_.authorization) {
        request.headers.emplace_back("Authorization", *settings_.authorization);
    }
    for (const auto &pending : carried) {
        request.body.insert(request.body.end(), pending.message.begin(), pending.message.end());
    }
    request.timeout = hold + settings_.exchangeTimeout;
    const std::size_t count = carried.size();
    line.exchange = Exchange{std::move(carried), Sent{mark, fresh, std::nullopt, asked, under, count}};
    line.request = std::move(request);
    // SCE_MESH.md section 22.9: a client that verifies or signs draws a nonce
    // for each exchange, which an answer's signature covers so that it
    // answers this request and no other; a join carries a nonce whatever the
    // binding, which its offer is kept for (docs/adr/0113, D4). A `bearer`
    // client draws its token for each exchange.
    const bool nonce = settings_.verify.has_value() || settings_.signs || asked == Asked::Join;
    if (nonce || settings_.bearer) {
        line.phase = Phase::Drawing;
        if (read != nullptr) {
            draw(lane, *read, effects);
            return;
        }
        Task task;
        task.kind = Task::Kind::Draw;
        task.nonce = nonce;
        ask(lane, std::move(task), effects);
        return;
    }
    carry(lane, effects);
}

std::vector<ClientCore::Pending> ClientCore::takeOutbox() {
    // As many as the bound of one exchange holds, oldest first, and at least
    // one; one that goes alone, alone (docs/adr/0181, D13); and none past the
    // bound of what its server left out.
    std::vector<Pending> carried;
    std::size_t size = 0;
    const auto lowest = lowestLeftOut();
    while (!outbox_.empty() && withinTheBound(outbox_.front(), carried.size(), lowest)) {
        const bool alone = outbox_.front().alone;
        if (alone && !carried.empty()) {
            break;
        }
        const std::size_t length = outbox_.front().message.size();
        const std::size_t grown = size > std::numeric_limits<std::size_t>::max() - length
                                      ? std::numeric_limits<std::size_t>::max()
                                      : size + length;
        if (!carried.empty() && grown > settings_.maxBodyBytes) {
            break;
        }
        size = grown;
        carried.push_back(std::move(outbox_.front()));
        outbox_.pop_front();
        if (alone) {
            break;
        }
    }
    return carried;
}

ClientCore::Exchange ClientCore::leave(Lane lane) {
    LaneState &line = state(lane);
    line.phase = Phase::Idle;
    Exchange exchange = std::move(line.exchange);
    line.exchange = Exchange{};
    line.request = HttpsRequest();
    return exchange;
}

void ClientCore::takeDrawn(Lane lane, std::optional<Drawn> drawn, std::vector<Effect> &effects) {
    const Phase phase = state(lane).phase;
    if (phase == Phase::Drawing) {
        draw(lane, drawn, effects);
    } else if (phase == Phase::Reading) {
        if (drawn) {
            withdrawExpired(drawn->moment, effects);
            bringBack(drawn->moment);
        }
        if (stopped_) {
            // What waited was handed back at the stop, and none is begun.
            end(lane, effects);
            return;
        }
        make(lane, &drawn, effects);
    }
}

void ClientCore::draw(Lane lane, const std::optional<Drawn> &drawn, std::vector<Effect> &effects) {
    LaneState &line = state(lane);
    // A request no nonce could be drawn for ends as a failure at the
    // transport.
    if (!drawn) {
        settle(lane, leave(lane),
               HttpsExchange::failed(HttpsExchange::Failure::Other, "the random source could not be read"), effects);
        return;
    }
    if (settings_.bearer && drawn->authorization) {
        line.request.headers.emplace_back("Authorization", *drawn->authorization);
    }
    Sent &sent = line.exchange.sent;
    if (settings_.verify.has_value() || settings_.signs || sent.asked == Asked::Join) {
        // docs/adr/0113, D4: a join repeated carries the nonce of the first,
        // so that an answer lost and asked for again is the same offer.
        std::string nonce = drawn->nonce;
        if (sent.asked == Asked::Join && membership_) {
            if (!membership_->nonce) {
                membership_->nonce = nonce;
            }
            nonce = *membership_->nonce;
        }
        line.request.headers.emplace_back(Signatures::kNonceHeader, nonce);
        if (settings_.verify) {
            sent.answered =
                Signatures::Answered{settings_.targetUri, std::to_string(sent.mark.ack), nonce,
                                     Signatures::fieldValue(line.request.headers, kIfMatchHeader), std::nullopt};
        }
    }
    if (!settings_.signs) {
        carry(lane, effects);
        return;
    }
    // Under the `key` authenticator the request is signed over its body's
    // digest.
    const auto digest =
        settings_.crypto != nullptr ? Signatures::contentDigest(*settings_.crypto, line.request.body) : std::nullopt;
    if (!digest) {
        settle(
            lane, leave(lane),
            HttpsExchange::failed(HttpsExchange::Failure::Other, "the digest of the request's body could not be made"),
            effects);
        return;
    }
    line.request.headers.emplace_back(Signatures::kContentDigestHeader, *digest);
    if (sent.answered) {
        // docs/adr/0152, D3: the response covers the digest of the body this
        // request carries, so it is taken as the answer to this body alone.
        sent.answered->contentDigest = *digest;
    }
    Task task;
    task.kind = Task::Kind::Sign;
    task.targetUri = settings_.targetUri;
    task.headers = line.request.headers;
    task.created = std::chrono::duration_cast<std::chrono::seconds>(drawn->moment).count();
    ask(lane, std::move(task), effects);
    line.phase = Phase::Signing;
}

void ClientCore::takeSigned(Lane lane, std::optional<std::vector<HttpsHeader>> fields, std::vector<Effect> &effects) {
    LaneState &line = state(lane);
    if (line.phase != Phase::Signing) {
        return;
    }
    // A request the fields that sign it could not be made for ends as a
    // failure at the transport.
    if (!fields) {
        settle(lane, leave(lane),
               HttpsExchange::failed(HttpsExchange::Failure::Other, "the request lacks a field its signature covers"),
               effects);
        return;
    }
    line.request.headers.insert(line.request.headers.end(), std::make_move_iterator(fields->begin()),
                                std::make_move_iterator(fields->end()));
    carry(lane, effects);
}

void ClientCore::takeAnswer(Lane lane, const HttpsExchange &answer, std::vector<Effect> &effects) {
    if (state(lane).phase != Phase::InFlight) {
        return;
    }
    settle(lane, leave(lane), answer, effects);
}

void ClientCore::settle(Lane lane, Exchange exchange, const HttpsExchange &answer, std::vector<Effect> &effects) {
    const Then then = takeOutcome(lane, std::move(exchange), answer, effects);
    switch (then.kind) {
    case Then::Kind::Continue:
        begin(lane, effects);
        break;
    case Then::Kind::Wait:
        waitFor(lane, then.wait, effects);
        break;
    case Then::Kind::Stop:
        end(lane, effects);
        break;
    }
}

ClientCore::Then ClientCore::takeOutcome(Lane lane, Exchange exchange, const HttpsExchange &answer,
                                         std::vector<Effect> &effects) {
    const Sent sent = std::move(exchange.sent);
    std::vector<Pending> carried = std::move(exchange.carried);
    // docs/adr/0109, D16: every exchange, by the status its server answered,
    // or none.
    Effect count;
    count.kind = Effect::Kind::Count;
    count.outcome = answer.kind == HttpsExchange::Kind::Failure ? SCE::Metrics::ExchangeOutcome::NoResponse
                                                                : SCE::Metrics::exchangeOutcomeOf(answer.status);
    effects.push_back(std::move(count));
    // docs/adr/0113, D4: what an exchange under an incarnation the instance
    // has left carried was told with the fence that ended it, and is the
    // core's no more.
    if (left(sent)) {
        carried.clear();
    }
    if (stopped_) {
        // The client stopped while the exchange was in flight: it told the
        // router its server is lost, and takes nothing more in.
        handBack(std::move(carried), kStoppedWords, effects);
        return Then{Then::Kind::Stop, Https::Wait{}};
    }
    if (answer.kind == HttpsExchange::Kind::Failure) {
        // SCE_MESH.md section 22.4: a failure at the transport hands what was
        // carried back and ends readiness, and loses nothing: the server keeps
        // the mailbox, so the link is interrupted, not lost.
        const std::string words = failureWords(answer);
        handBack(std::move(carried), words, effects);
        if (ready_) {
            ready_ = false;
            LinkEvent interrupted;
            interrupted.kind = LinkEvent::Kind::Interrupted;
            interrupted.words = words;
            tell(std::move(interrupted), effects);
        }
        return Then{Then::Kind::Wait, backOff(lane)};
    }
    const std::uint16_t status = answer.status;
    // docs/adr/0181, D13: what the server answered, by the class of its
    // status. A status other than a `200` leaves the client as ready as it
    // was, since the server is there (SCE_MESH.md section 22.4).
    switch (classOf(status)) {
    case StatusClass::Taken: {
        if (sent.asked == Asked::Join) {
            return takeOffer(lane, sent, answer, effects);
        }
        // SCE_MESH.md section 22.9: a `200` that did not verify proves nothing
        // of the server.
        if (const auto why = unverified(sent, answer, false)) {
            return distrust(lane, std::move(carried), *why, effects);
        }
        // docs/adr/0248, D5: what the server did not take in is no more of this
        // exchange. An answer that says it in words the client does not know
        // says of nothing that it was taken in.
        if (const auto field = headerValue(answer.headers, kUntakenHeader)) {
            const auto untaken = readUntaken(*field, sent.carried);
            if (!untaken) {
                handBack(std::move(carried), "the answer's Sce-Mesh-Untaken could not be read", effects);
                return Then{Then::Kind::Wait, backOff(lane)};
            }
            carried = leaveOut(std::move(carried), untaken->places, untaken->after);
        }
        state(lane).failures = 0;
        unauthenticated_ = false;
        refused_ = false;
        // docs/adr/0113, D5: a `200` the client took covers what its exchange
        // carried and the server took in, so the low-water mark may pass it.
        if (membership_) {
            auto &uncovered = membership_->uncovered;
            uncovered.erase(std::remove_if(uncovered.begin(), uncovered.end(),
                                           [&carried](const Message &message) {
                                               return std::any_of(carried.begin(), carried.end(),
                                                                  [&message](const Pending &pending) {
                                                                      return pending.message == message;
                                                                  });
                                           }),
                            uncovered.end());
        }
        // docs/adr/0117, D4: the present value of the freshness step, which
        // the next request signs.
        if (settings_.signs) {
            (void)takeFresh(answer);
        }
        if (!ready_) {
            ready_ = true;
            LinkEvent readied;
            readied.kind = LinkEvent::Kind::Ready;
            tell(std::move(readied), effects);
        }
        takeMailbox(sent.mark, answer, effects);
        return Then{};
    }
    case StatusClass::Credential:
        if (settings_.signs && headerValue(answer.headers, kFreshHeader)) {
            // docs/adr/0117, D4: a refusal of the request for its freshness.
            return takeRefusal(lane, std::move(carried), sent, answer, effects);
        }
        return refuseCredential(lane, std::move(carried), status, effects);
    case StatusClass::Shed: {
        // SCE_MESH.md section 22.4: load shed is neither a failure nor a lost
        // server. What was carried goes again, first, after at least the wait
        // `Retry-After` asks for, and no attempt of it is counted.
        putBack(std::move(carried));
        const Https::Wait backedOff = backOff(lane);
        const auto field = headerValue(answer.headers, "Retry-After");
        const auto asked = field ? readRetryAfter(*field) : std::nullopt;
        if (!asked) {
            return Then{Then::Kind::Wait, backedOff};
        }
        const Https::Wait::Kind kind =
            asked->kind == RetryAfter::Kind::Delay ? Https::Wait::Kind::For : Https::Wait::Kind::Until;
        return Then{Then::Kind::Wait, Https::Wait{kind, millisecondsOf(asked->seconds)}};
    }
    case StatusClass::Fence:
        if (sent.asked == Asked::Under) {
            // docs/adr/0113, D4: the fence of an exchange made under an
            // incarnation.
            return takeFence(lane, std::move(carried), sent, answer, effects);
        }
        break;
    case StatusClass::Retry:
        // The server did not take the request, and may when it is asked
        // again: what it carried is handed back, to go again under the
        // router's retry policy.
        handBack(std::move(carried), "HTTP " + std::to_string(status), effects);
        return Then{Then::Kind::Wait, backOff(lane)};
    case StatusClass::Smaller:
        if (carried.size() > 1) {
            // What several envelopes made was larger than the server takes:
            // each goes again, at once and first, in an exchange of its own.
            for (Pending &pending : carried) {
                pending.alone = true;
            }
            putBack(std::move(carried));
            return Then{};
        }
        break;
    case StatusClass::Final:
        break;
    }
    // The server's final answer: a body of one envelope still too large, a
    // `412` of an exchange that named no incarnation, and every status of no
    // other class.
    refuse(std::move(carried), status, effects);
    return Then{Then::Kind::Wait, backOff(lane)};
}

void ClientCore::takeMailbox(const Mark &sent, const HttpsExchange &answer, std::vector<Effect> &effects) {
    // SCE_MESH.md section 22.2: a client takes nothing of a `200` without
    // `Sce-Mesh-Epoch`, reads the body as a CBOR sequence, and numbers it
    // from `Sce-Mesh-First`. A new incarnation that replaces one the client
    // knew says the mailbox that held what the server sent it is gone, and the
    // router is told before the answer's envelopes (section 22.4).
    const auto field = headerValue(answer.headers, kEpochHeader);
    if (!field) {
        return;
    }
    const std::string named(trimField(*field));
    if (!isEpoch(named)) {
        return;
    }
    const Numbering numbering = enter(sent, named);
    if (numbering == Numbering::Replaced) {
        LinkEvent restarted;
        restarted.kind = LinkEvent::Kind::Restarted;
        tell(std::move(restarted), effects);
    }
    std::vector<Message> items = splitSequence(answer.body);
    const auto firstField = headerValue(answer.headers, kFirstHeader);
    const auto first = firstField ? fieldNumber(*firstField) : std::nullopt;
    if (!first) {
        return;
    }
    const auto count = static_cast<std::uint64_t>(items.size());
    const auto passed = take(sent, numbering, *first, count);
    if (!passed) {
        return;
    }
    for (std::uint64_t index = *passed; index < count; ++index) {
        LinkEvent received;
        received.kind = LinkEvent::Kind::Received;
        received.message = std::move(items[static_cast<std::size_t>(index)]);
        tell(std::move(received), effects);
    }
}

std::optional<std::string> ClientCore::unverified(const Sent &sent, const HttpsExchange &answer, bool refusal) const {
    if (!settings_.verify) {
        return std::nullopt;
    }
    if (!sent.answered) {
        return std::string("the request was sent without a nonce");
    }
    if (settings_.crypto == nullptr) {
        return std::string("the client holds no cryptography to verify with");
    }
    const Signatures::Refusal verdict =
        refusal ? Signatures::verifyRefusal(*settings_.crypto, *settings_.verify, answer.status, answer.headers,
                                            answer.body, *sent.answered)
                : Signatures::verifyResponse(*settings_.crypto, *settings_.verify, answer.status, answer.headers,
                                             answer.body, *sent.answered);
    if (verdict == Signatures::Refusal::None) {
        return std::nullopt;
    }
    return std::string(Signatures::refusalText(verdict));
}

ClientCore::Then ClientCore::distrust(Lane lane, std::vector<Pending> carried, const std::string &why,
                                      std::vector<Effect> &effects) {
    // SCE_MESH.md section 22.9: nothing of it is taken and nothing is
    // acknowledged; what the request carried is handed back, since nothing
    // says the server took it; readiness stands as it was, and the router is
    // told once per run of them (section 16.7 row 19).
    handBack(std::move(carried), why, effects);
    if (!unauthenticated_) {
        unauthenticated_ = true;
        LinkEvent event;
        event.kind = LinkEvent::Kind::Unauthenticated;
        event.words = why;
        tell(std::move(event), effects);
    }
    return Then{Then::Kind::Wait, backOff(lane)};
}

bool ClientCore::takeFresh(const HttpsExchange &answer) {
    const auto field = headerValue(answer.headers, kFreshHeader);
    if (!field) {
        return false;
    }
    const std::string value(trimField(*field));
    const auto made = FreshStep::stepOf(value);
    if (!made) {
        return false;
    }
    const bool other = freshValue_ != value;
    if (fresh_.give(*made, other)) {
        freshValue_ = value;
    }
    return true;
}

ClientCore::Then ClientCore::takeRefusal(Lane lane, std::vector<Pending> carried, const Sent &sent,
                                         const HttpsExchange &answer, std::vector<Effect> &effects) {
    // docs/adr/0117, D4: a refusal that does not verify is distrusted as a
    // `200` that does not verify is, and one that gives no value of the
    // profile refuses the credential as any `401` does (refuseCredential).
    // Otherwise the value is taken, what was carried goes again first, and the lane begins again at
    // once when the client now holds another value than the one refused.
    if (const auto why = unverified(sent, answer, true)) {
        return distrust(lane, std::move(carried), *why, effects);
    }
    if (!takeFresh(answer)) {
        return refuseCredential(lane, std::move(carried), answer.status, effects);
    }
    putBack(std::move(carried));
    if (fresh_.againAtOnce(sent.fresh)) {
        return Then{};
    }
    return Then{Then::Kind::Wait, backOff(lane)};
}

ClientCore::Then ClientCore::refuseCredential(Lane lane, std::vector<Pending> carried, std::uint16_t status,
                                              std::vector<Effect> &effects) {
    // The C++ client's own (docs/adr/0181, D7): a `401` refused the name,
    // section 16.7 row 10, told once per run of refusals.
    if (settings_.tellsRefusedName && !refused_) {
        refused_ = true;
        LinkEvent event;
        event.kind = LinkEvent::Kind::Fault;
        event.error = linkError(ReasonCode::Unauthorized, settings_.target);
        event.error.transport_status = std::to_string(status);
        tell(std::move(event), effects);
    }
    // RFC 9110 section 15.5.2 (docs/adr/0181, D13): a request made again with
    // the credential refused is refused again, so what was carried goes again
    // once, under the credential as it stands then (a token the host renewed,
    // a signature made anew), and that send is counted; a second refusal, or
    // a count that cannot go on, is final. A credential that stays wrong ends
    // each send rather than repeating it.
    std::vector<Pending> again;
    std::vector<Pending> ended;
    for (Pending &pending : carried) {
        if (!pending.credentialRefused && pending.attempts.made != std::numeric_limits<std::uint32_t>::max()) {
            pending.attempts.made += 1;
            pending.credentialRefused = true;
            again.push_back(std::move(pending));
        } else {
            ended.push_back(std::move(pending));
        }
    }
    refuse(std::move(ended), status, effects);
    putBack(std::move(again));
    return Then{Then::Kind::Wait, backOff(lane)};
}

void ClientCore::refuse(std::vector<Pending> carried, std::uint16_t status, std::vector<Effect> &effects) {
    // docs/adr/0181, D13: the server's final answer. Each envelope is told
    // refused, with the attempts it was transmitted with, from which the
    // router counts the refusal and gives it up: section 16.7 row 3, or row 2
    // when it has no retry policy.
    for (Pending &pending : carried) {
        LinkEvent refused;
        refused.kind = LinkEvent::Kind::Refused;
        refused.message = std::move(pending.message);
        refused.attempts = pending.attempts;
        refused.status = status;
        refused.words = "HTTP " + std::to_string(status);
        tell(std::move(refused), effects);
    }
}

std::uint64_t ClientCore::carrying(const std::vector<Pending> &carried) {
    // docs/adr/0113, D5: the lowest number of what is uncovered or waits in
    // the outbox, and one past the highest number carried when nothing is
    // (`Mark(i)` of docs/formal/OpenInstances.tla).
    if (!membership_) {
        return 1;
    }
    for (const auto &pending : carried) {
        if (const auto number = numberOf(pending.message)) {
            const std::uint64_t past = *number == std::numeric_limits<std::uint64_t>::max() ? *number : *number + 1;
            membership_->next = std::max(membership_->next, past);
        }
        if (!holds(membership_->uncovered, pending.message)) {
            membership_->uncovered.push_back(pending.message);
        }
    }
    std::optional<std::uint64_t> lowest;
    const auto consider = [&lowest](const Message &message) {
        if (const auto number = numberOf(message)) {
            lowest = lowest ? std::min(*lowest, *number) : *number;
        }
    };
    for (const auto &message : membership_->uncovered) {
        consider(message);
    }
    for (const auto &pending : outbox_) {
        consider(pending.message);
    }
    return lowest.value_or(membership_->next);
}

bool ClientCore::left(const Sent &sent) const {
    return sent.asked == Asked::Under && membership_ && membership_->incarnation != sent.under;
}

ClientCore::Then ClientCore::takeOffer(Lane lane, const Sent &sent, const HttpsExchange &answer,
                                       std::vector<Effect> &effects) {
    // docs/adr/0113, D4: the answer to a join. One that does not verify is
    // distrusted as any `200` is; the incarnation one offers (`ETag`) is
    // taken while the instance holds none, and the lane goes on at once with
    // the exchange that confirms it, the send lane with what waits. A `200`
    // that offers none takes nothing, and the join is made again on the lane's
    // backoff, with its nonce.
    if (const auto why = unverified(sent, answer, false)) {
        return distrust(lane, {}, *why, effects);
    }
    const auto tag = headerValue(answer.headers, kETagHeader);
    const auto offered = tag ? incarnationOf(*tag) : std::nullopt;
    if (!offered) {
        return Then{Then::Kind::Wait, backOff(lane)};
    }
    state(lane).failures = 0;
    unauthenticated_ = false;
    refused_ = false;
    if (membership_ && !membership_->incarnation) {
        membership_->incarnation = offered;
        membership_->nonce.reset();
    }
    if (!outbox_.empty() && rests(Lane::Send)) {
        waitFor(Lane::Send, Https::Wait{Https::Wait::Kind::For, std::chrono::milliseconds(0)}, effects);
    }
    return Then{};
}

ClientCore::Then ClientCore::takeFence(Lane lane, std::vector<Pending> carried, const Sent &sent,
                                       const HttpsExchange &answer, std::vector<Effect> &effects) {
    // docs/adr/0113, D4 (docs/formal/OpenInstances.tla, `CFenced`): a fence
    // that does not verify is distrusted as a `200` that does not verify is.
    // One of the incarnation the instance holds ends it: what the server had
    // not acknowledged, what exchanges carried under it and what waits, is
    // told the router as of an outcome that cannot be known, none of it is
    // carried again, and the lane goes on at once, the poll lane with a join
    // under a nonce of its own. One of an incarnation the instance left
    // changes nothing.
    if (const auto why = unverified(sent, answer, false)) {
        return distrust(lane, std::move(carried), *why, effects);
    }
    if (!membership_ || !membership_->incarnation || sent.asked != Asked::Under ||
        sent.under != *membership_->incarnation) {
        return Then{};
    }
    membership_->incarnation.reset();
    membership_->nonce.reset();
    std::vector<Message> unknown = std::move(membership_->uncovered);
    membership_->uncovered.clear();
    for (auto &pending : carried) {
        if (!holds(unknown, pending.message)) {
            unknown.push_back(std::move(pending.message));
        }
    }
    for (auto &pending : outbox_) {
        if (!holds(unknown, pending.message)) {
            unknown.push_back(std::move(pending.message));
        }
    }
    outbox_.clear();
    // What its server left out was carried, and so is among the uncovered.
    leftOut_.clear();
    state(lane).failures = 0;
    LinkEvent fenced;
    fenced.kind = LinkEvent::Kind::Fenced;
    fenced.messages = std::move(unknown);
    tell(std::move(fenced), effects);
    return Then{};
}

void ClientCore::handBack(std::vector<Pending> carried, const std::string &why, std::vector<Effect> &effects) {
    // SCE_MESH.md section 22.4: what no answered exchange took is told not
    // sent, each with the attempts it was transmitted with, from which the
    // router counts this failure on under its retry policy (docs/adr/0181,
    // D12), or raises section 16.7 row 2 when it has none.
    for (auto &pending : carried) {
        LinkEvent unsent;
        unsent.kind = LinkEvent::Kind::Unsent;
        unsent.message = std::move(pending.message);
        unsent.attempts = pending.attempts;
        unsent.words = why;
        tell(std::move(unsent), effects);
    }
}

void ClientCore::putBack(std::vector<Pending> carried) {
    outbox_.insert(outbox_.begin(), std::make_move_iterator(carried.begin()), std::make_move_iterator(carried.end()));
}

Https::Wait ClientCore::backOff(Lane lane) {
    std::uint32_t &failures = state(lane).failures;
    const std::chrono::milliseconds delay = settings_.backoff.baseDelay(failures);
    if (failures != std::numeric_limits<std::uint32_t>::max()) {
        failures += 1;
    }
    return Https::Wait{settings_.backoff.jitter ? Https::Wait::Kind::Spread : Https::Wait::Kind::For, delay};
}

ClientCore::Numbering ClientCore::enter(const Mark &sent, const std::string &named) {
    // SCE_MESH.md section 22.3: the client's own numbering; the one its
    // request was sent in, which it has left since because the other lane's
    // answer named a newer one; or a mailbox that numbers anew, in which the
    // acknowledgement starts over at 0.
    if (epoch_ == named) {
        return Numbering::Current;
    }
    if (sent.epoch == named) {
        return Numbering::Left;
    }
    const bool replaced = !epoch_.empty();
    ack_ = 0;
    epoch_ = named;
    return replaced ? Numbering::Replaced : Numbering::Anew;
}

std::optional<std::uint64_t> ClientCore::take(const Mark &sent, Numbering numbering, std::uint64_t first,
                                              std::uint64_t count) {
    // How many of the `count` envelopes numbered from `first` are passed
    // over, since they were handed on before, with the acknowledgement moved
    // past them all; none for numbers a mailbox cannot have.
    if (first == 0 || count == 0 || count - 1 > std::numeric_limits<std::uint64_t>::max() - first) {
        return std::nullopt;
    }
    const std::uint64_t last = first + (count - 1);
    const bool fromLeft = numbering == Numbering::Left;
    const std::uint64_t taken = fromLeft ? sent.ack : ack_;
    const std::uint64_t passed = taken < first ? 0 : taken >= last ? count : taken - first + 1;
    if (!fromLeft && ack_ < last) {
        ack_ = last;
    }
    return passed;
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

void ClientCore::waitFor(Lane lane, Https::Wait until, std::vector<Effect> &effects) {
    state(lane).phase = Phase::Waiting;
    Task task;
    task.kind = Task::Kind::Wake;
    task.wait = until;
    ask(lane, std::move(task), effects);
}

void ClientCore::end(Lane lane, std::vector<Effect> &effects) {
    state(lane).phase = Phase::Stopped;
    Task task;
    task.kind = Task::Kind::Stop;
    ask(lane, std::move(task), effects);
}

void ClientCore::ask(Lane lane, Task task, std::vector<Effect> &effects) {
    Effect effect;
    effect.kind = Effect::Kind::Ask;
    effect.lane = lane;
    effect.task = std::move(task);
    effects.push_back(std::move(effect));
}

void ClientCore::tell(LinkEvent event, std::vector<Effect> &effects) {
    Effect effect;
    effect.kind = Effect::Kind::Tell;
    effect.event = std::move(event);
    effects.push_back(std::move(effect));
}

}  // namespace SCE::Mesh::Https
