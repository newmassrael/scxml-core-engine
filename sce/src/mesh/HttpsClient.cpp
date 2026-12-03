// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// The client of the Mesh binding over HTTP request and response
// (docs/adr/0107, D2). The contract is stated in
// mesh/transports/HttpsClient.h; this file is its one implementation, shared
// by every generated router and by the conformance kit: the wire's functions,
// and Client, the shell over the port and two threads of the client's core
// (mesh/transports/HttpsClientCore.h, docs/adr/0181 D7), which decides.
//
// SCE_MESH.md §mesh-22.8: the C++ core's client of the binding, which the
// router's `https` arm runs over the SCE::Mesh::HttpsTransport the host gives
// the router at construction.

#include "mesh/transports/HttpsClient.h"

#include "mesh/MeshEnvelopeCodec.h"
#include "mesh/transports/HttpsClientCore.h"

#include <algorithm>
#include <cstdio>
#include <iterator>
#include <limits>
#include <random>

#if defined(_WIN32)
// Kept to this file: no public header names a Windows type, so no consumer
// receives the macros windows.h defines.
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>

#include <bcrypt.h>
#elif defined(__linux__)
#include <cerrno>
#include <sys/random.h>
#elif defined(__APPLE__) || defined(__FreeBSD__) || defined(__OpenBSD__) || defined(__NetBSD__)
#include <stdlib.h>
#endif

namespace SCE::Mesh::Https {

namespace {

// ── CBOR sequence (RFC 8742): where each item ends ──

/// The deepest nesting an item may have before the scan refuses it, so a
/// hostile body cannot exhaust the stack.
constexpr int kMaxCborDepth = 64;

/// Read the head of the item at `pos` (RFC 8949 section 3): its major type,
/// its additional information and its argument. False when the bytes end
/// first or the additional information is reserved.
bool readHead(const std::uint8_t *data, std::size_t size, std::size_t &pos, std::uint8_t &major, std::uint8_t &info,
              std::uint64_t &arg) {
    if (pos >= size) {
        return false;
    }
    const std::uint8_t initial = data[pos++];
    major = static_cast<std::uint8_t>(initial >> 5);
    info = static_cast<std::uint8_t>(initial & 0x1f);
    if (info < 24) {
        arg = info;
        return true;
    }
    std::size_t length = 0;
    switch (info) {
    case 24:
        length = 1;
        break;
    case 25:
        length = 2;
        break;
    case 26:
        length = 4;
        break;
    case 27:
        length = 8;
        break;
    case 31:
        arg = 0;
        return true;
    default:
        return false;
    }
    if (size - pos < length) {
        return false;
    }
    arg = 0;
    for (std::size_t i = 0; i < length; ++i) {
        arg = (arg << 8) | data[pos++];
    }
    return true;
}

/// Move `pos` past one well-formed item. False when it is not one.
bool skipItem(const std::uint8_t *data, std::size_t size, std::size_t &pos, int depth) {
    if (depth > kMaxCborDepth) {
        return false;
    }
    std::uint8_t major = 0;
    std::uint8_t info = 0;
    std::uint64_t arg = 0;
    if (!readHead(data, size, pos, major, info, arg)) {
        return false;
    }
    const bool indefinite = info == 31;
    switch (major) {
    case 0:
    case 1:
        return !indefinite;
    case 2:
    case 3:
        if (!indefinite) {
            if (arg > size - pos) {
                return false;
            }
            pos += static_cast<std::size_t>(arg);
            return true;
        }
        // Chunks of the same major type, each definite, until the break.
        for (;;) {
            if (pos >= size) {
                return false;
            }
            if (data[pos] == 0xff) {
                ++pos;
                return true;
            }
            std::uint8_t chunkMajor = 0;
            std::uint8_t chunkInfo = 0;
            std::uint64_t chunkLength = 0;
            if (!readHead(data, size, pos, chunkMajor, chunkInfo, chunkLength) || chunkMajor != major ||
                chunkInfo == 31 || chunkLength > size - pos) {
                return false;
            }
            pos += static_cast<std::size_t>(chunkLength);
        }
    case 4:
    case 5: {
        if (!indefinite) {
            std::uint64_t count = arg;
            if (major == 5) {
                if (count > std::numeric_limits<std::uint64_t>::max() / 2) {
                    return false;
                }
                count *= 2;
            }
            // Every item is at least one byte, so a count past what is left
            // cannot be met.
            if (count > size - pos) {
                return false;
            }
            for (std::uint64_t i = 0; i < count; ++i) {
                if (!skipItem(data, size, pos, depth + 1)) {
                    return false;
                }
            }
            return true;
        }
        for (;;) {
            if (pos >= size) {
                return false;
            }
            if (data[pos] == 0xff) {
                ++pos;
                return true;
            }
            if (!skipItem(data, size, pos, depth + 1)) {
                return false;
            }
            if (major == 5) {
                if (pos < size && data[pos] == 0xff) {
                    return false;
                }
                if (!skipItem(data, size, pos, depth + 1)) {
                    return false;
                }
            }
        }
    }
    case 6:
        return !indefinite && skipItem(data, size, pos, depth + 1);
    case 7:
        // A simple value or a float, whose bytes readHead took; a break is
        // well-formed only inside an indefinite-length item.
        return !indefinite;
    default:
        return false;
    }
}

// ── Text ──

char lowerAscii(char c) {
    return (c >= 'A' && c <= 'Z') ? static_cast<char>(c - 'A' + 'a') : c;
}

bool equalsIgnoringCase(std::string_view a, std::string_view b) {
    if (a.size() != b.size()) {
        return false;
    }
    for (std::size_t i = 0; i < a.size(); ++i) {
        if (lowerAscii(a[i]) != lowerAscii(b[i])) {
            return false;
        }
    }
    return true;
}

/// Days from 1970-01-01 to the civil date given (the proleptic Gregorian
/// calendar), as in Howard Hinnant's `days_from_civil`.
std::int64_t daysFromCivil(std::int64_t year, unsigned month, unsigned day) {
    year -= month <= 2 ? 1 : 0;
    const std::int64_t era = (year >= 0 ? year : year - 399) / 400;
    const auto yoe = static_cast<unsigned>(year - era * 400);
    const unsigned shifted = month > 2 ? month - 3 : month + 9;
    const unsigned doy = (153 * shifted + 2) / 5 + day - 1;
    const unsigned doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    return era * 146097 + static_cast<std::int64_t>(doe) - 719468;
}

/// Seconds since 1970 of an IMF-fixdate (`Sun, 06 Nov 1994 08:49:37 GMT`).
std::optional<std::int64_t> parseImfFixdate(std::string_view text) {
    static constexpr std::array<const char *, 12> kMonths = {"Jan", "Feb", "Mar", "Apr", "May", "Jun",
                                                             "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"};
    if (text.size() != 29 || text[3] != ',' || text[4] != ' ' || text[7] != ' ' || text[11] != ' ' || text[16] != ' ' ||
        text[19] != ':' || text[22] != ':' || text[25] != ' ' || text.substr(26) != "GMT") {
        return std::nullopt;
    }
    const auto number = [&](std::size_t at, std::size_t length) -> std::optional<unsigned> {
        const auto value = parseUnsigned(text.substr(at, length));
        if (!value || *value > 9999) {
            return std::nullopt;
        }
        return static_cast<unsigned>(*value);
    };
    const auto day = number(5, 2);
    const auto year = number(12, 4);
    const auto hour = number(17, 2);
    const auto minute = number(20, 2);
    const auto second = number(23, 2);
    unsigned month = 0;
    for (unsigned i = 0; i < kMonths.size(); ++i) {
        if (text.substr(8, 3) == kMonths[i]) {
            month = i + 1;
        }
    }
    if (!day || !year || !hour || !minute || !second || month == 0 || *day == 0 || *day > 31 || *hour > 23 ||
        *minute > 59 || *second > 60) {
        return std::nullopt;
    }
    return daysFromCivil(*year, month, *day) * 86400 + static_cast<std::int64_t>(*hour) * 3600 +
           static_cast<std::int64_t>(*minute) * 60 + static_cast<std::int64_t>(*second);
}

// ── Pacing ──

/// `base`, moved by up to `pct` percent either way.
std::chrono::milliseconds withJitter(std::chrono::milliseconds base, std::uint32_t pct) {
    if (pct == 0 || base.count() <= 0) {
        return base;
    }
    thread_local std::mt19937 rng{std::random_device{}()};
    const long long b = base.count();
    const long long delta = b * static_cast<long long>(std::min<std::uint32_t>(pct, 100)) / 100;
    std::uniform_int_distribution<long long> spread(-delta, delta);
    return std::chrono::milliseconds(std::max<long long>(1, b + spread(rng)));
}

}  // namespace

// ── The wire ──

std::string exchangeUrl(const std::string &base, const std::string &client) {
    // SCE_MESH.md §mesh-22.1: every exchange posts to
    // `<base>/sce-mesh/1/<client>`; the path is the only place the client's
    // machine name travels.
    std::string url = base;
    while (!url.empty() && url.back() == '/') {
        url.pop_back();
    }
    url += "/sce-mesh/";
    url += kBindingVersion;
    url += '/';
    url += client;
    return url;
}

std::vector<std::uint8_t> encodeBody(const std::vector<MeshEnvelope> &envelopes) {
    // SCE_MESH.md §mesh-22.2: a request body is its envelopes' CBOR bytes one
    // after another, a CBOR sequence.
    std::vector<std::uint8_t> body;
    for (const auto &env : envelopes) {
        const auto bytes = encodeEnvelope(env);
        body.insert(body.end(), bytes.begin(), bytes.end());
    }
    return body;
}

bool splitCborSequence(const std::uint8_t *data, std::size_t size,
                       std::vector<std::pair<std::size_t, std::size_t>> &items, std::size_t &position) {
    // SCE_MESH.md §mesh-22.2: a body is split by reading one CBOR data item
    // after another; where none can be read is handed back as `position`.
    std::size_t pos = 0;
    while (pos < size) {
        const std::size_t start = pos;
        if (!skipItem(data, size, pos, 0)) {
            position = start;
            return false;
        }
        items.emplace_back(start, pos - start);
    }
    position = size;
    return true;
}

std::optional<std::string> headerValue(const std::vector<HttpsHeader> &headers, std::string_view name) {
    for (const auto &header : headers) {
        if (equalsIgnoringCase(header.first, name)) {
            return header.second;
        }
    }
    return std::nullopt;
}

std::optional<std::uint64_t> parseUnsigned(std::string_view text) {
    if (text.empty()) {
        return std::nullopt;
    }
    std::uint64_t value = 0;
    for (const char c : text) {
        if (c < '0' || c > '9') {
            return std::nullopt;
        }
        const auto digit = static_cast<std::uint64_t>(c - '0');
        if (value > (std::numeric_limits<std::uint64_t>::max() - digit) / 10) {
            return std::nullopt;
        }
        value = value * 10 + digit;
    }
    return value;
}

std::optional<std::chrono::milliseconds> retryAfter(std::string_view value, std::chrono::system_clock::time_point now) {
    while (!value.empty() && (value.front() == ' ' || value.front() == '\t')) {
        value.remove_prefix(1);
    }
    while (!value.empty() && (value.back() == ' ' || value.back() == '\t')) {
        value.remove_suffix(1);
    }
    // A delay past a day is held to a day: a server that asks for longer is
    // asking for something no waiting client will keep.
    constexpr std::uint64_t kLongestSeconds = 86400;
    if (const auto seconds = parseUnsigned(value)) {
        return std::chrono::milliseconds(static_cast<long long>(std::min(*seconds, kLongestSeconds) * 1000));
    }
    const auto at = parseImfFixdate(value);
    if (!at) {
        return std::nullopt;
    }
    const auto nowSeconds = std::chrono::duration_cast<std::chrono::seconds>(now.time_since_epoch()).count();
    const long long ahead = *at - static_cast<long long>(nowSeconds);
    const long long clamped =
        std::max<long long>(0, std::min<long long>(ahead, static_cast<long long>(kLongestSeconds)));
    return std::chrono::milliseconds(clamped * 1000);
}

std::string base64url(const std::uint8_t *data, std::size_t size) {
    static constexpr char kAlphabet[] = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    std::string out;
    out.reserve((size * 4 + 2) / 3);
    std::size_t i = 0;
    for (; i + 3 <= size; i += 3) {
        const std::uint32_t triple =
            (static_cast<std::uint32_t>(data[i]) << 16) | (static_cast<std::uint32_t>(data[i + 1]) << 8) | data[i + 2];
        out += kAlphabet[(triple >> 18) & 0x3f];
        out += kAlphabet[(triple >> 12) & 0x3f];
        out += kAlphabet[(triple >> 6) & 0x3f];
        out += kAlphabet[triple & 0x3f];
    }
    const std::size_t rest = size - i;
    if (rest == 1) {
        const std::uint32_t one = static_cast<std::uint32_t>(data[i]) << 16;
        out += kAlphabet[(one >> 18) & 0x3f];
        out += kAlphabet[(one >> 12) & 0x3f];
    } else if (rest == 2) {
        const std::uint32_t two =
            (static_cast<std::uint32_t>(data[i]) << 16) | (static_cast<std::uint32_t>(data[i + 1]) << 8);
        out += kAlphabet[(two >> 18) & 0x3f];
        out += kAlphabet[(two >> 12) & 0x3f];
        out += kAlphabet[(two >> 6) & 0x3f];
    }
    return out;
}

namespace {

/// Fill `size` bytes at `data` from the operating system's random source.
/// False when the source could not be read.
bool fillFromSystem(std::uint8_t *data, std::size_t size) {
#if defined(_WIN32)
    const NTSTATUS status = BCryptGenRandom(nullptr, data, static_cast<ULONG>(size), BCRYPT_USE_SYSTEM_PREFERRED_RNG);
    return BCRYPT_SUCCESS(status);
#elif defined(__linux__)
    std::size_t filled = 0;
    while (filled < size) {
        const ssize_t got = getrandom(data + filled, size - filled, 0);
        if (got < 0) {
            if (errno == EINTR) {
                continue;
            }
            return false;
        }
        filled += static_cast<std::size_t>(got);
    }
    return true;
#elif defined(__APPLE__) || defined(__FreeBSD__) || defined(__OpenBSD__) || defined(__NetBSD__)
    arc4random_buf(data, size);
    return true;
#else
    // Any other POSIX system: the kernel's random device.
    std::FILE *source = std::fopen("/dev/urandom", "rb");
    if (source == nullptr) {
        return false;
    }
    const std::size_t got = std::fread(data, 1, size, source);
    std::fclose(source);
    return got == size;
#endif
}

}  // namespace

bool drawInstallSecret(InstallSecret &out) {
    return fillFromSystem(out.data(), out.size());
}

std::optional<std::string> drawEpoch() {
    static constexpr char kDigits[] = "0123456789abcdef";
    std::array<std::uint8_t, kEpochBytes> bytes{};
    if (!fillFromSystem(bytes.data(), bytes.size())) {
        return std::nullopt;
    }
    std::string epoch;
    epoch.reserve(2 * bytes.size());
    for (const std::uint8_t byte : bytes) {
        epoch += kDigits[byte >> 4];
        epoch += kDigits[byte & 0x0f];
    }
    return epoch;
}

bool isEpoch(std::string_view text) {
    return text.size() == 2 * kEpochBytes && std::all_of(text.begin(), text.end(), [](char c) {
               return (c >= '0' && c <= '9') || (c >= 'a' && c <= 'f');
           });
}

// ── The client: the core's shell ──

namespace {

/// What the shell draws for a request of the core's: the moment, the
/// Authorization of a `bearer` client and, when `nonce` says so, a nonce.
/// Empty when a nonce was asked for and the host's random source gave none.
std::optional<Drawn> drawFor(const ClientHost &host, const ClientConfig &config, bool nonce) {
    Drawn drawn;
    if (nonce) {
        if (host.crypto == nullptr) {
            return std::nullopt;
        }
        auto bytes = host.crypto->random(Signatures::kNonceBytes);
        auto text = bytes ? host.crypto->base64Url(*bytes) : std::nullopt;
        if (!text) {
            return std::nullopt;
        }
        drawn.nonce = std::move(*text);
    }
    drawn.moment = static_cast<std::int64_t>(
        std::chrono::duration_cast<std::chrono::seconds>(std::chrono::system_clock::now().time_since_epoch()).count());
    // SCE_MESH.md §mesh-22.5: a `bearer` client's Authorization, read before
    // each exchange so a token the host renews is used at once; `install`'s
    // is the core's, and `mtls` and `key` send none.
    if (config.authenticator == Authenticator::Bearer && host.credentials != nullptr) {
        if (auto token = host.credentials->bearerToken(config.peer)) {
            drawn.authorization = "Bearer " + *token;
        }
    }
    return drawn;
}

}  // namespace

Client::Client(ClientConfig config, ClientHost host, ClientEvents events)
    : config_(std::move(config)), host_(host), events_(std::move(events)) {}

Client::~Client() {
    stop();
}

bool Client::start() {
    std::vector<CommunicationError> refusals;
    {
        std::lock_guard<std::mutex> lock(mutex_);
        if (running_ || stopping_ || host_.transport == nullptr) {
            return false;
        }
        CoreSettings settings;
        settings.url = exchangeUrl(config_.base_url, config_.client);
        settings.target = config_.target;
        settings.hold = config_.hold;
        settings.retry = config_.retry;
        settings.crypto = host_.crypto;
        settings.bearer = config_.authenticator == Authenticator::Bearer;
        // SCE_MESH.md section 22.9: what a signature covers of the exchange
        // URL, and, for a binding that verifies, the trust set it verifies
        // under. A binding that asks for verification is never run without
        // it, so a host that gave no crypto or holds no such set is refused.
        settings.targetUri = Signatures::normalizeTargetUri(settings.url).value_or("");
        if (config_.verify) {
            if (host_.crypto == nullptr || host_.credentials == nullptr || settings.targetUri.empty()) {
                return false;
            }
            settings.verify = host_.credentials->trustSet(*config_.verify);
            if (!settings.verify) {
                return false;
            }
        }
        if (config_.authenticator == Authenticator::Key) {
            // SCE_MESH.md sections 22.5 and 22.9: every request is signed by
            // the key the host generated once and keeps; a client whose host
            // keeps none sends unsigned requests, which the server refuses,
            // and says so.
            std::optional<Signatures::Bytes> seed;
            if (host_.credentials != nullptr) {
                seed = host_.credentials->requestKeySeed(config_.peer);
            }
            if (seed && host_.crypto != nullptr && !settings.targetUri.empty()) {
                signer_ = Signatures::RequestSigner::make(*host_.crypto, std::move(*seed));
            } else if (seed && host_.crypto != nullptr) {
                host_.crypto->wipe(*seed);
            }
            settings.signs = signer_.has_value();
            if (!signer_) {
                auto err = linkError(ReasonCode::Unauthorized, config_.target);
                err.detail = "no request key: the host keeps none, or gave no crypto to sign with";
                refusals.push_back(std::move(err));
            }
        }
        if (config_.authenticator == Authenticator::Install) {
            // SCE_MESH.md §mesh-22.5: drawn once and kept where the host says; a
            // secret the host could not keep is not used, since the server pins
            // the name to the first secret it sees and a lost one would lock the
            // name out.
            std::optional<InstallSecret> kept;
            if (host_.credentials != nullptr) {
                kept = host_.credentials->loadInstallSecret(config_.peer);
                if (!kept) {
                    InstallSecret drawn{};
                    if (drawInstallSecret(drawn) && host_.credentials->storeInstallSecret(config_.peer, drawn)) {
                        kept = drawn;
                    }
                }
            }
            if (kept) {
                settings.authorization = "SCE-Install " + base64url(kept->data(), kept->size());
            } else {
                auto err = linkError(ReasonCode::Unauthorized, config_.target);
                err.detail = "no installation secret: the host keeps none and could not keep a new one";
                refusals.push_back(std::move(err));
            }
        }
        {
            std::lock_guard<std::mutex> core(core_mutex_);
            core_ = std::make_unique<ClientCore>(std::move(settings));
        }
        running_ = true;
    }
    for (auto &err : refusals) {
        raise(std::move(err));
    }
    poller_ = std::thread(&Client::runLane, this, Lane::Poll);
    sender_ = std::thread(&Client::runLane, this, Lane::Send);
    feed(Input::started());
    return true;
}

void Client::stop() {
    {
        std::lock_guard<std::mutex> lock(mutex_);
        if (!running_ || stopping_) {
            return;
        }
        stopping_ = true;
    }
    cancellation_.request();
    wake_.notify_all();
    if (poller_.joinable()) {
        poller_.join();
    }
    if (sender_.joinable()) {
        sender_.join();
    }
    // The core lets go of what the outbox still holds.
    feed(Input::stop());
    std::lock_guard<std::mutex> lock(mutex_);
    pollTasks_.clear();
    sendTasks_.clear();
    running_ = false;
}

Client::Offer Client::offer(const MeshEnvelope &env) {
    std::vector<Effect> effects;
    {
        std::lock_guard<std::mutex> lock(mutex_);
        if (!running_ || stopping_) {
            return Offer::Stopped;
        }
        std::lock_guard<std::mutex> core(core_mutex_);
        if (core_->outboxSize() >= kOutboxCapacity) {
            return Offer::Full;
        }
        effects = core_->step(Input::transmitted(env));
    }
    // A step of Transmitted asks the send lane at most, and tells the router
    // nothing, so it is carried out here, outside the turn of a step whose
    // effects may be telling the router, the one that called this among them.
    perform(std::move(effects));
    return Offer::Queued;
}

bool Client::send(const MeshEnvelope &env) {
    switch (offer(env)) {
    case Offer::Queued:
        return true;
    case Offer::Stopped:
        return false;
    case Offer::Full:
        break;
    }
    auto err = linkError(ReasonCode::BackpressureDrop, config_.target);
    err.queue_depth = static_cast<std::int64_t>(kOutboxCapacity);
    err.envelope_id = env.id;
    raise(std::move(err));
    return false;
}

std::string Client::epoch() const {
    std::lock_guard<std::mutex> core(core_mutex_);
    return core_ ? core_->epoch() : std::string();
}

void Client::feed(Input input) {
    std::lock_guard<std::mutex> turn(turn_mutex_);
    std::vector<Effect> effects;
    {
        std::lock_guard<std::mutex> core(core_mutex_);
        effects = core_->step(std::move(input));
        // SCE_MESH.md §mesh-22.3: where the client stands in its server's
        // mailbox, for the accessors, before the router is told what the step
        // took in.
        ready_.store(core_->ready(), std::memory_order_release);
        acknowledged_.store(core_->acknowledged(), std::memory_order_release);
    }
    perform(std::move(effects));
}

void Client::perform(std::vector<Effect> effects) {
    for (auto &effect : effects) {
        switch (effect.kind) {
        case Effect::Kind::Count:
            if (host_.metrics != nullptr) {
                host_.metrics->count(SCE::Metrics::Counter::clientExchanges(effect.outcome), 1);
            }
            break;
        case Effect::Kind::Tell:
            tell(std::move(effect.event));
            break;
        case Effect::Kind::Ask: {
            {
                std::lock_guard<std::mutex> lock(mutex_);
                (effect.lane == Lane::Poll ? pollTasks_ : sendTasks_).push_back(std::move(effect.task));
            }
            wake_.notify_all();
            break;
        }
        }
    }
}

void Client::tell(LinkEvent event) {
    switch (event.kind) {
    case LinkEvent::Kind::Receive:
        if (events_.receive) {
            events_.receive(std::move(event.envelope));
        }
        break;
    case LinkEvent::Kind::Ready:
        if (events_.ready) {
            events_.ready();
        }
        break;
    case LinkEvent::Kind::NotReady:
        if (events_.notReady) {
            events_.notReady(std::move(event.error));
        }
        break;
    case LinkEvent::Kind::Fault:
        raise(std::move(event.error));
        break;
    case LinkEvent::Kind::Restarted:
        if (events_.restarted) {
            events_.restarted();
        }
        break;
    }
}

void Client::runLane(Lane lane) {
    for (;;) {
        Task task;
        {
            std::unique_lock<std::mutex> lock(mutex_);
            std::vector<Task> &tasks = lane == Lane::Poll ? pollTasks_ : sendTasks_;
            wake_.wait(lock, [&] { return stopping_ || !tasks.empty(); });
            if (stopping_) {
                return;
            }
            task = std::move(tasks.front());
            tasks.erase(tasks.begin());
        }
        switch (task.kind) {
        case Task::Kind::Draw:
            feed(Input::drew(lane, drawFor(host_, config_, task.nonce)));
            break;
        case Task::Kind::Sign:
            // SCE_MESH.md §mesh-22.9: under the `key` authenticator the
            // request is signed by the key the host generated once.
            feed(Input::signedWith(lane,
                                   signer_ ? signer_->sign(task.targetUri, task.headers, task.created) : std::nullopt));
            break;
        case Task::Kind::Carry: {
            task.request.cancellation = &cancellation_;
            HttpsExchange answer = host_.transport->exchange(task.request);
            if (cancellation_.requested()) {
                return;
            }
            feed(Input::answered(lane, std::move(answer), std::chrono::system_clock::now()));
            break;
        }
        case Task::Kind::Wake: {
            // SCE_MESH.md §mesh-22.4: the wait the core named, spread by the
            // retry policy's jitter when it asks for that.
            std::chrono::milliseconds wait = task.wait.duration;
            if (task.wait.kind == Wait::Kind::Spread && config_.retry) {
                wait = withJitter(wait, config_.retry->jitter_pct);
            }
            if (waitStopping(wait)) {
                return;
            }
            feed(Input::woken(lane));
            break;
        }
        case Task::Kind::Stop:
            return;
        }
    }
}

bool Client::waitStopping(std::chrono::milliseconds wait) {
    std::unique_lock<std::mutex> lock(mutex_);
    return wake_.wait_for(lock, wait, [&] { return stopping_; });
}

void Client::raise(CommunicationError err) {
    if (events_.fault) {
        events_.fault(std::move(err));
    }
}

}  // namespace SCE::Mesh::Https
