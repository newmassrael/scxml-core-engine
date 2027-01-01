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
#include <array>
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

/// The pieces of `text` between each `separator`, empty ones among them, as
/// Rust's `str::split` gives them.
std::vector<std::string_view> splitOn(std::string_view text, char separator) {
    std::vector<std::string_view> pieces;
    std::size_t start = 0;
    for (;;) {
        const std::size_t at = text.find(separator, start);
        if (at == std::string_view::npos) {
            pieces.push_back(text.substr(start));
            return pieces;
        }
        pieces.push_back(text.substr(start, at - start));
        start = at + 1;
    }
}

/// Seconds since 1970 of an IMF-fixdate (`Sun, 06 Nov 1994 08:49:37 GMT`),
/// read as the Rust host core reads one: six words between single spaces, the
/// last `GMT`, a date of 1970 or later.
std::optional<std::uint64_t> parseImfFixdate(std::string_view text) {
    static constexpr std::array<const char *, 12> kMonths = {"Jan", "Feb", "Mar", "Apr", "May", "Jun",
                                                             "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"};
    const std::vector<std::string_view> words = splitOn(text, ' ');
    if (words.size() != 6 || words[5] != "GMT") {
        return std::nullopt;
    }
    const std::string_view weekday = words[0];
    if (weekday.size() != 4 || weekday.back() != ',' || words[1].size() != 2 || words[3].size() != 4) {
        return std::nullopt;
    }
    unsigned month = 0;
    for (unsigned i = 0; i < kMonths.size(); ++i) {
        if (words[2] == kMonths[i]) {
            month = i + 1;
        }
    }
    const std::vector<std::string_view> clock = splitOn(words[4], ':');
    if (clock.size() != 3) {
        return std::nullopt;
    }
    const auto day = parseUnsigned(words[1]);
    const auto year = parseUnsigned(words[3]);
    const auto hour = parseUnsigned(clock[0]);
    const auto minute = parseUnsigned(clock[1]);
    const auto second = parseUnsigned(clock[2]);
    if (month == 0 || !day || !year || !hour || !minute || !second || *year < 1970 || *day < 1 || *day > 31 ||
        *hour > 23 || *minute > 59 || *second > 60) {
        return std::nullopt;
    }
    const std::int64_t days = daysFromCivil(static_cast<std::int64_t>(*year), month, static_cast<unsigned>(*day));
    return static_cast<std::uint64_t>(days) * 86400 + *hour * 3600 + *minute * 60 + *second;
}

// ── Pacing ──

/// How far the shell spreads a wait of a backoff with jitter when the binding
/// declares no retry policy: up to 20 percent either way, as the Rust core's
/// shell does (`Backoff::spread`).
constexpr std::uint32_t kBackoffJitterPct = 20;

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

std::string exchangeUrl(const std::string &base, const std::string &client,
                        const std::optional<std::string> &instance) {
    // SCE_MESH.md §mesh-22.1: every exchange posts to
    // `<base>/sce-mesh/1/<client>`; the path is the only place the client's
    // machine name travels. An instance of an open machine posts under the
    // pair `<client>/<instance>` (docs/adr/0113, D2).
    std::string url = base;
    while (!url.empty() && url.back() == '/') {
        url.pop_back();
    }
    url += "/sce-mesh/";
    url += kBindingVersion;
    url += '/';
    url += client;
    if (instance) {
        url += '/';
        url += *instance;
    }
    return url;
}

bool isInstanceId(std::string_view id) {
    return !id.empty() && id.size() <= kMaxInstanceIdChars && std::all_of(id.begin(), id.end(), [](char c) {
        return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') || c == '.' || c == '_' ||
               c == '-';
    });
}

std::string_view trimField(std::string_view text) {
    constexpr std::string_view kSpace = " \t\r\n\v\f";
    const std::size_t begin = text.find_first_not_of(kSpace);
    if (begin == std::string_view::npos) {
        return std::string_view();
    }
    return text.substr(begin, text.find_last_not_of(kSpace) - begin + 1);
}

std::string entityTag(std::uint64_t incarnation) {
    return "\"" + std::to_string(incarnation) + "\"";
}

std::optional<std::uint64_t> incarnationOf(std::string_view tag) {
    tag = trimField(tag);
    if (tag.size() < 2 || tag.front() != '"' || tag.back() != '"') {
        return std::nullopt;
    }
    return parseUnsigned(tag.substr(1, tag.size() - 2));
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

std::optional<RetryAfter> readRetryAfter(std::string_view value) {
    // RFC 9110 section 10.2.3: delay-seconds, all digits, or an HTTP-date.
    const std::string_view text = trimField(value);
    if (!text.empty() && std::all_of(text.begin(), text.end(), [](char c) { return c >= '0' && c <= '9'; })) {
        const auto seconds = parseUnsigned(text);
        if (!seconds) {
            return std::nullopt;
        }
        return RetryAfter{RetryAfter::Kind::Delay, *seconds};
    }
    const auto at = parseImfFixdate(text);
    if (!at) {
        return std::nullopt;
    }
    return RetryAfter{RetryAfter::Kind::Date, *at};
}

std::optional<std::chrono::milliseconds> retryAfter(std::string_view value, std::chrono::system_clock::time_point now) {
    const auto asked = readRetryAfter(value);
    if (!asked) {
        return std::nullopt;
    }
    // A wait past a day is held to a day: a server that asks for longer is
    // asking for something no waiting client will keep.
    constexpr std::uint64_t kLongestSeconds = 86400;
    std::uint64_t ahead = asked->seconds;
    if (asked->kind == RetryAfter::Kind::Date) {
        const auto nowSeconds = std::chrono::duration_cast<std::chrono::seconds>(now.time_since_epoch()).count();
        const std::uint64_t from = nowSeconds > 0 ? static_cast<std::uint64_t>(nowSeconds) : 0;
        ahead = asked->seconds > from ? asked->seconds - from : 0;
    }
    return std::chrono::milliseconds(
        static_cast<std::chrono::milliseconds::rep>(std::min(ahead, kLongestSeconds) * 1000));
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

std::optional<std::string> drawInstanceId() {
    std::array<std::uint8_t, 16> bytes{};
    if (!fillFromSystem(bytes.data(), bytes.size())) {
        return std::nullopt;
    }
    return base64url(bytes.data(), bytes.size());
}

bool isEpoch(std::string_view text) {
    return text.size() == 2 * kEpochBytes && std::all_of(text.begin(), text.end(), [](char c) {
               return (c >= '0' && c <= '9') || (c >= 'a' && c <= 'f');
           });
}

// ── The client: the core's shell ──

namespace {

/// A fresh nonce: Signatures::kNonceBytes random bytes in base64url, drawn
/// from the host's cryptography when it gave one and from the operating
/// system's random source when it did not, so an instance joins with no
/// cryptography of the host's (docs/adr/0181, D5). Empty when the source gave
/// nothing.
std::optional<std::string> drawNonce(const ClientHost &host) {
    if (host.crypto != nullptr) {
        auto bytes = host.crypto->random(Signatures::kNonceBytes);
        return bytes ? host.crypto->base64Url(*bytes) : std::nullopt;
    }
    std::array<std::uint8_t, Signatures::kNonceBytes> bytes{};
    if (!fillFromSystem(bytes.data(), bytes.size())) {
        return std::nullopt;
    }
    return base64url(bytes.data(), bytes.size());
}

/// What the shell draws for a request of the core's: the moment, the
/// Authorization of a `bearer` client and, when `nonce` says so, a nonce.
/// Empty when a nonce was asked for and no random source gave one.
std::optional<Drawn> drawFor(const ClientHost &host, const ClientConfig &config, bool nonce) {
    Drawn drawn;
    if (nonce) {
        auto text = drawNonce(host);
        if (!text) {
            return std::nullopt;
        }
        drawn.nonce = std::move(*text);
    }
    drawn.moment =
        std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::system_clock::now().time_since_epoch());
    // SCE_MESH.md §mesh-22.5: a `bearer` client's Authorization, read before
    // each exchange so a token the host renews is used at once; `install`'s
    // is the core's, and `mtls` and `key` send none.
    if (config.authenticator == Authenticator::Bearer && host.credentials != nullptr) {
        if (auto token = host.credentials->bearerToken(CredentialFor{config.peer, host.instance})) {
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
        // An instance id the server would refuse is refused here, before any
        // exchange posts under it (docs/adr/0181, D3).
        if (host_.instance && !isInstanceId(*host_.instance)) {
            return false;
        }
        // The credentials of an instance are its own, under the pair its
        // exchanges post as (docs/adr/0181, D4).
        const CredentialFor named{config_.peer, host_.instance};
        CoreSettings settings;
        settings.url = exchangeUrl(config_.base_url, config_.client, host_.instance);
        settings.target = config_.target;
        settings.hold = config_.hold;
        settings.maxBodyBytes = config_.max_body_bytes;
        settings.instance = host_.instance.has_value();
        settings.crypto = host_.crypto;
        // A lane's waits after a failed exchange: the binding's retry policy's
        // when it declared one, the reconnect defaults when it did not.
        if (config_.backoff) {
            settings.backoff.initial = config_.backoff->initial;
            settings.backoff.max = config_.backoff->max;
            settings.backoff.factor = config_.backoff->multiplier;
            settings.backoff.jitter = config_.backoff->jitter_pct > 0;
        }
        // The C++ client's own (docs/adr/0181, D7), which the generated router
        // relies on.
        settings.tellsRefusedName = true;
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
                seed = host_.credentials->requestKeySeed(named);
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
                kept = host_.credentials->loadInstallSecret(named);
                if (!kept) {
                    InstallSecret drawn{};
                    if (drawInstallSecret(drawn) && host_.credentials->storeInstallSecret(named, drawn)) {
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
    // The core lets go of what the outbox still holds. What it would tell of
    // that is not told: the router is told nothing of a stop it asked for.
    {
        std::lock_guard<std::mutex> turn(turn_mutex_);
        std::lock_guard<std::mutex> core(core_mutex_);
        (void)core_->step(Input::stop());
        ready_.store(core_->ready(), std::memory_order_release);
    }
    std::lock_guard<std::mutex> lock(mutex_);
    pollTasks_.clear();
    sendTasks_.clear();
    running_ = false;
}

Client::Offer Client::offer(const MeshEnvelope &env, RetryAttempts attempts) {
    // SCE_MESH.md §mesh-22.2: what an exchange carries of an envelope is its
    // CBOR bytes, made once, here.
    Message bytes = encodeEnvelope(env);
    const bool unencodable = bytes.empty();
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
        if (!unencodable) {
            effects = core_->step(Input::transmitted(std::move(bytes), attempts));
        }
    }
    if (unencodable) {
        // No exchange can carry an envelope with no wire form: it is row 2
        // now, and what became of it is told.
        auto err = linkError(ReasonCode::SendFailed, config_.target);
        err.transport_error = "the envelope has no wire form";
        err.envelope_id = env.id;
        raise(std::move(err));
        return Offer::Queued;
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
    case LinkEvent::Kind::Ready:
        if (events_.ready) {
            events_.ready();
        }
        break;
    case LinkEvent::Kind::Received: {
        // SCE_MESH.md §mesh-22.3: a mailbox item is handed on once, as an
        // envelope, or raised as section 16.7 row 4 when it is none.
        MeshEnvelope env;
        if (decodeEnvelope(event.message.data(), event.message.size(), env)) {
            if (events_.receive) {
                events_.receive(std::move(env));
            }
        } else {
            auto err = linkError(ReasonCode::EnvelopeCorrupt, config_.target);
            err.codec = "cbor";
            err.detail = "an item of a response body is no envelope";
            raise(std::move(err));
        }
        break;
    }
    case LinkEvent::Kind::Unsent:
    case LinkEvent::Kind::Refused: {
        // An envelope no answered exchange took: the router's to send again
        // under its retry policy, counted on from the attempts it came back
        // with (docs/adr/0181, D12). One its server refused for good: the
        // router's to give up, counted on from them (D13). Either is section
        // 16.7 row 2 when the router takes none.
        MeshEnvelope env;
        const bool decoded = decodeEnvelope(event.message.data(), event.message.size(), env);
        const auto &taken = event.kind == LinkEvent::Kind::Unsent ? events_.unsent : events_.refused;
        if (decoded && taken) {
            taken(std::move(env), event.attempts, std::move(event.words));
            break;
        }
        auto err = linkError(ReasonCode::SendFailed, config_.target);
        err.transport_error = std::move(event.words);
        if (decoded) {
            err.envelope_id = std::move(env.id);
        }
        raise(std::move(err));
        break;
    }
    case LinkEvent::Kind::Expired:
        // The router armed the request's deadline as it sent it, and answers
        // it at that moment, whether or not the link still held it: a second
        // word of it would be one too many.
        break;
    case LinkEvent::Kind::Lost:
    case LinkEvent::Kind::Interrupted:
        if (events_.notReady) {
            auto err = linkError(ReasonCode::TransportUnavailable, config_.target);
            err.detail = std::move(event.words);
            events_.notReady(std::move(err));
        }
        break;
    case LinkEvent::Kind::Restarted:
        if (events_.restarted) {
            events_.restarted();
        }
        break;
    case LinkEvent::Kind::Unauthenticated: {
        // SCE_MESH.md §mesh-22.9: an answer that did not verify under
        // `verify:`, raised once per run of them.
        auto err = linkError(ReasonCode::ResponseUnauthenticated, config_.target);
        err.detail = std::move(event.words);
        raise(std::move(err));
        break;
    }
    case LinkEvent::Kind::Fenced:
        if (events_.fenced) {
            std::vector<MeshEnvelope> fenced;
            fenced.reserve(event.messages.size());
            for (const Message &message : event.messages) {
                MeshEnvelope env;
                if (decodeEnvelope(message.data(), message.size(), env)) {
                    fenced.push_back(std::move(env));
                }
            }
            events_.fenced(std::move(fenced));
        }
        break;
    case LinkEvent::Kind::Fault:
        raise(std::move(event.error));
        break;
    }
}

std::vector<Task> &Client::tasksOf(Lane lane) {
    return lane == Lane::Poll ? pollTasks_ : sendTasks_;
}

void Client::runLane(Lane lane) {
    for (;;) {
        Task task;
        {
            std::unique_lock<std::mutex> lock(mutex_);
            std::vector<Task> &tasks = tasksOf(lane);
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
            feed(Input::answered(lane, std::move(answer)));
            break;
        }
        case Task::Kind::Wake: {
            // SCE_MESH.md §mesh-22.4: the wait the core named: spread by the
            // jitter of the binding's retry policy, or by the reconnect default
            // when the binding declared none; or until a moment, one already
            // past no wait at all.
            std::chrono::milliseconds wait = task.wait.duration;
            switch (task.wait.kind) {
            case Wait::Kind::For:
                break;
            case Wait::Kind::Spread:
                wait = withJitter(wait, config_.backoff ? config_.backoff->jitter_pct : kBackoffJitterPct);
                break;
            case Wait::Kind::Until: {
                const auto now = std::chrono::duration_cast<std::chrono::milliseconds>(
                    std::chrono::system_clock::now().time_since_epoch());
                wait = std::max(std::chrono::milliseconds(0), task.wait.duration - now);
                break;
            }
            }
            switch (waitOut(lane, wait)) {
            case WaitEnd::Out:
                feed(Input::woken(lane));
                break;
            case WaitEnd::Asked:
                break;
            case WaitEnd::Stopping:
                return;
            }
            break;
        }
        case Task::Kind::Stop:
            return;
        }
    }
}

Client::WaitEnd Client::waitOut(Lane lane, std::chrono::milliseconds wait) {
    std::unique_lock<std::mutex> lock(mutex_);
    const std::vector<Task> &tasks = tasksOf(lane);
    if (!wake_.wait_for(lock, wait, [&] { return stopping_ || !tasks.empty(); })) {
        return WaitEnd::Out;
    }
    return stopping_ ? WaitEnd::Stopping : WaitEnd::Asked;
}

void Client::raise(CommunicationError err) {
    if (events_.fault) {
        events_.fault(std::move(err));
    }
}

}  // namespace SCE::Mesh::Https
