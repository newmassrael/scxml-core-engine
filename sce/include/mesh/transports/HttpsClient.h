// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The client of the Mesh binding over HTTP request and response
// (docs/adr/0107, D2): the binding's semantics on the C++ side, over any
// adapter of the port in HttpsTransport.h. One client per bound peer; the
// generated TransportRouter builds it from the adapter and the credentials
// its host hands it, and every generated router shares this one
// implementation (sce/src/mesh/HttpsClient.cpp).
//
// The wire, which the Rust host core's server and client speak too:
//   * The client POSTs to `<base>/sce-mesh/1/<client>`, `<client>` its
//     machine name, or `<client>/<instance>` for an instance of an open
//     machine (docs/adr/0113, D2; docs/adr/0181, D1). Content-Type
//     `application/cbor-seq`; the body is zero or more envelopes (their CBOR
//     bytes, MeshEnvelopeCodec.h) one after another (RFC 8742), at most the
//     binding's `max_body_bytes` of them unless one alone is more.
//   * Request headers: `Sce-Mesh-Ack` the highest mailbox number received
//     (0 for none), `Sce-Mesh-Epoch` the mailbox incarnation that number
//     counts in (absent before the first `200`), `Sce-Mesh-Hold-Ms` how long
//     the server may hold an exchange that has nothing to answer yet, and the
//     authenticator's: `Authorization: Bearer <token>`, `Authorization:
//     SCE-Install <base64url of a 32-byte secret>`, or none with a TLS client
//     certificate.
//   * Response `200`, `application/cbor-seq`, `Sce-Mesh-Epoch` the mailbox's
//     incarnation (32 lowercase hexadecimal digits) and `Sce-Mesh-First` the
//     number of the first envelope in the body (absent when the body is
//     empty); the next request acknowledges the highest number received, and
//     the server drops what was acknowledged in its own incarnation. What a
//     lost response carried is carried again, and the client delivers each
//     number once. A server that starts again with its mailbox empty numbers
//     it from 1 in a new incarnation, and the client's acknowledgement starts
//     over at 0 in it.
//   * `404` an unknown version or name, `401` an authenticator refused, `413`
//     a body too big, `429` or `503` with `Retry-After` (the client waits at
//     least that long, or until the date it names).
//   * An instance joins before it carries anything, takes the incarnation its
//     server offers (`ETag`), makes every other exchange under it
//     (`If-Match`) with its low-water mark (`Sce-Mesh-Mark`), and is fenced
//     by a `412` of that incarnation (docs/adr/0113, D4 and D5).
//
// Two exchanges at most are open at once: the poll, which carries no
// envelope and asks to be held so a server's send reaches the client while it
// has nothing to say, and the send, which carries what the machine sent and
// asks for no hold. Either one's response may carry mailbox envelopes.
//
// What reaches the router (each through ClientEvents, on a client thread):
//   * `receive`: each mailbox envelope, once, in mailbox order;
//   * `ready`: the first exchange answered `200` after the client was not
//     ready (SCE_MESH.md section 10.10);
//   * `notReady`: an exchange that failed at the transport while the client
//     was ready: section 16.7 row 1, once per edge, its detail the failure's
//     words. The failure loses nothing: the server keeps the mailbox, a reply
//     to a request the router waits on among it, so the router keeps every
//     request waiting (SCE_MESH.md section 22.4). A status the server
//     answered, a refusal among them, is no failure at the transport and
//     leaves the client as ready as it was, since the server is there;
//   * `restarted`: a response of a new incarnation that replaces the one the
//     client knew, before that response's envelopes: the mailbox the client
//     knew, and any reply it held, is gone, so the router sends each request
//     still waiting on the peer again (section 22.4, WaitingRequests below).
//     Not the first incarnation the client learns, and not a late response
//     in the incarnation its own request was sent in;
//   * `unsent`: an envelope no exchange the server answered took, with the
//     attempts it was offered with (docs/adr/0181, D12), for a router that
//     sends it again under the binding's `retry:` and counts the failure on
//     from them toward section 16.7 row 3;
//   * `refused`: an envelope its server refused for good, a status that
//     asking again does not change (docs/adr/0181, D13), with the attempts
//     it was offered with, for a router that gives it up as row 3;
//   * `fault`: section 16.7 row 2 for an envelope no exchange the server
//     answered took, or one it refused, when the router takes no `unsent`
//     or `refused`, row 4 for a mailbox envelope that does not decode, row 9
//     for an envelope the outbox has no room for, row 10 for a name the
//     server's authenticator refused (once per run of refusals), and row 19
//     for an answer that did not verify under `verify:` (once per run of
//     them);
//   * `fenced`: what an instance's server had not acknowledged when it
//     fenced the instance, each of an outcome that cannot be known and none
//     sent again (docs/adr/0181, D9), before any later answer is taken in.
//
// Message signatures (SCE_MESH.md section 22.9, docs/adr/0109 D9;
// mesh/transports/HttpsSignature.h): under `verify:` a `200` is taken only
// when a key of the host's trust set signed it for the request it answers;
// one that does not verify is taken nothing of, acknowledges nothing, hands
// what its request carried back as not sent, and leaves readiness as it was.
// Under the `key` authenticator every request is signed by the key the host
// generated once, and no Authorization is sent. Both draw a nonce for each
// exchange, and both take their primitives from the host's crypto
// (ClientHost::crypto).
//
// What the client decides is its core's (mesh/transports/HttpsClientCore.h;
// docs/adr/0181, D7), a state machine with no thread, lock or clock, in the
// Rust host core's vocabulary; Client is its shell, which draws, signs,
// carries and waits as the core asks, on one thread for each lane.

#ifndef SCE_CPP_MESH_TRANSPORTS_HTTPS_CLIENT_H
#define SCE_CPP_MESH_TRANSPORTS_HTTPS_CLIENT_H

#include "host/CoseCrypto.h"
#include "host/Metrics.h"
#include "mesh/CommunicationError.h"
#include "mesh/MeshEnvelope.h"
#include "mesh/RetryAttempts.h"
#include "mesh/transports/HttpsSignature.h"
#include "mesh/transports/HttpsTransport.h"

#include <algorithm>
#include <array>
#include <atomic>
#include <chrono>
#include <condition_variable>
#include <cstddef>
#include <cstdint>
#include <deque>
#include <functional>
#include <memory>
#include <mutex>
#include <optional>
#include <string>
#include <string_view>
#include <thread>
#include <utility>
#include <vector>

namespace SCE::Mesh::Https {

/// The binding's version, the path segment after `sce-mesh`.
inline constexpr const char *kBindingVersion = "1";
/// The media type of a request and a response body (RFC 8742).
inline constexpr const char *kContentType = "application/cbor-seq";
/// The highest mailbox number the client received.
inline constexpr const char *kAckHeader = "Sce-Mesh-Ack";
/// How long the server may hold an exchange with nothing to answer yet.
inline constexpr const char *kHoldHeader = "Sce-Mesh-Hold-Ms";
/// The mailbox number of the first envelope of a response body.
inline constexpr const char *kFirstHeader = "Sce-Mesh-First";
/// The mailbox incarnation a response's numbers, or a request's
/// acknowledgement, count in.
inline constexpr const char *kEpochHeader = "Sce-Mesh-Epoch";
/// How many random bytes name an incarnation; it is written as twice as many
/// lowercase hexadecimal digits.
inline constexpr std::size_t kEpochBytes = 16;
/// The header that carries a value of the freshness step (docs/adr/0117, D4):
/// on an answer, the present value the server gives; on a request, the value
/// the client signs.
inline constexpr const char *kFreshHeader = "Sce-Mesh-Fresh";
/// The request header naming the incarnation of an instance's membership an
/// exchange is made under (docs/adr/0113, D4), as a strong entity tag. A join
/// carries none.
inline constexpr const char *kIfMatchHeader = "If-Match";
/// The response header naming the incarnation a join was offered
/// (docs/adr/0113, D4), as a strong entity tag.
inline constexpr const char *kETagHeader = "ETag";
/// The request header naming an instance's low-water mark (docs/adr/0113, D5).
inline constexpr const char *kMarkHeader = "Sce-Mesh-Mark";
/// The request header of a join that says a proof of a person follows it
/// (docs/adr/0116, D2).
inline constexpr const char *kJoiningHeader = "Sce-Mesh-Joining";
/// The request header by which an exchange that carries envelopes says it may
/// be taken in part (docs/adr/0248, D5), and its one value.
inline constexpr const char *kPartialHeader = "Sce-Mesh-Partial";
inline constexpr const char *kPartial = "1";
/// The header of a `200` to such an exchange that names what was not taken in
/// (docs/adr/0248, D5): the places of the envelopes in the request's body, the
/// first of them 0, as ranges in ascending order joined by commas, and after
/// `;after=` the milliseconds to wait before they are carried again
/// (`0-2,5;after=1000`).
inline constexpr const char *kUntakenHeader = "Sce-Mesh-Untaken";
/// The most envelopes an exchange that may be taken in part carries; the most
/// a client keeps waiting to be carried again; and how far past the oldest of
/// those it numbers what it carries.
inline constexpr std::size_t kPartialMost = 1024;
/// The transport's name in a CommunicationError.
inline constexpr const char *kTransportName = "https";

/// How long an exchange may take beyond the hold it asked for before the
/// client counts it a transport failure: the server answers at the end of the
/// hold at the latest, so what is left is the network's.
inline constexpr std::chrono::milliseconds kExchangeGrace{10000};
/// How many envelopes the client keeps for a send before it refuses one
/// (section 16.7 row 9). A machine that declares `outbound_buffer:` holds its
/// envelopes there while the client is not ready; this bounds what the client
/// holds once they were released to it.
inline constexpr std::size_t kOutboxCapacity = 4096;
/// The most bytes of envelopes one send carries when the binding sets none:
/// deploy.yaml's `max_body_bytes` on the accepting side by default. An
/// envelope larger than the bound is carried alone.
inline constexpr std::size_t kDefaultMaxBodyBytes = 1048576;
/// The most characters of an instance id (docs/adr/0113, D1).
inline constexpr std::size_t kMaxInstanceIdChars = 64;
/// The first wait before a poll after a failed one, and before an exchange
/// again after the server shed one without naming a wait, when the binding
/// declares no retry policy; it doubles up to kMaxReconnectBackoff (250 ms
/// doubling to 30 s, SCE_MESH.md section 22.4).
inline constexpr std::chrono::milliseconds kInitialReconnectBackoff{250};
/// The longest wait between polls after failed ones.
inline constexpr std::chrono::milliseconds kMaxReconnectBackoff{30000};

/// Who may claim a name (deploy.yaml `authenticator:`).
enum class Authenticator {
    /// `Authorization: Bearer <token>`, the token from the host.
    Bearer,
    /// `Authorization: SCE-Install <secret>`, a secret the client draws once.
    Install,
    /// A TLS client certificate the host configured on its adapter.
    Mtls,
    /// Every request signed by an Ed25519 key the host generated once
    /// (Credentials::requestKeySeed); no Authorization is sent.
    Key,
};

/// An installation secret: 256 bits from the operating system's random
/// source.
using InstallSecret = std::array<std::uint8_t, 32>;

/// The name a credential proves, and the server it is presented to
/// (docs/adr/0181, D4): `peer`, the server's machine name, and `instance`,
/// the instance id of a machine that is an instance of an open machine, none
/// for one that is not. A host keys what it keeps by both, so that two
/// instances it runs never share a credential.
struct CredentialFor {
    std::string peer;
    std::optional<std::string> instance;

    bool operator==(const CredentialFor &other) const {
        return peer == other.peer && instance == other.instance;
    }
};

/// What the host gives the client besides the network. The host owns where a
/// token comes from and where a secret is kept, each by the name it proves
/// (CredentialFor).
class Credentials {
public:
    virtual ~Credentials() = default;
    /// The token a bearer client presents for `name`, read before each
    /// exchange so a token the host renews is used at once. Empty when the
    /// host has none; the exchange then goes without one and the server
    /// refuses it.
    virtual std::optional<std::string> bearerToken(const CredentialFor &name) = 0;
    /// The installation secret kept for `name`, if one was kept.
    virtual std::optional<InstallSecret> loadInstallSecret(const CredentialFor &name) = 0;
    /// Keep a secret the client drew for `name`. The client uses it only when
    /// it was kept, since a secret lost at a restart would lock the name out
    /// of the server that pinned it.
    virtual bool storeInstallSecret(const CredentialFor &name, const InstallSecret &secret) = 0;

    /// The 32-byte seed of the Ed25519 key the host generated once, and keeps,
    /// for proving `name` under the `key` authenticator (docs/adr/0109, D7
    /// and D9). The server pins the name to its public key at the first
    /// exchange it answers, so a key the host loses locks the name out as a
    /// lost installation secret does. None when the host keeps no key.
    virtual std::optional<Signatures::Bytes> requestKeySeed(const CredentialFor &name) {
        (void)name;
        return std::nullopt;
    }

    /// The keys of the trust set named `name` (deploy.yaml `verify:`), each
    /// by its id, that a response from the server is verified under (docs/adr/0109,
    /// D9). None when the host holds no such set.
    virtual std::optional<std::vector<Signatures::TrustedKey>> trustSet(const std::string &name) {
        (void)name;
        return std::nullopt;
    }
};

/// The waits of each lane after a failed exchange, as the binding's `retry:`
/// shapes them: its initial backoff, grown by its multiplier up to its
/// ceiling, each spread by its jitter. What of a send goes again is the
/// router's, under the same policy (RetryingDispatcher::handedBack), from what
/// the client hands back (ClientEvents::unsent).
struct LaneBackoff {
    std::chrono::milliseconds initial{100};
    double multiplier = 2.0;
    std::chrono::milliseconds max{5000};
    /// How far a wait is spread either way, in percent; 0 spreads none.
    std::uint32_t jitter_pct = 10;
};

/// One client's configuration, from the binding.
struct ClientConfig {
    /// The binding's `url`: `https://<host>[:<port>][<base>]`.
    std::string base_url;
    /// This machine's name: the last segment of the exchange path.
    std::string client;
    /// The peer's machine name, as the host keys its credentials.
    std::string peer;
    /// The binding's target (`#peer`), as a CommunicationError names it.
    std::string target;
    Authenticator authenticator = Authenticator::Bearer;
    /// The binding's `hold_ms`.
    std::chrono::milliseconds hold{25000};
    /// The waits of each lane after a failed exchange, when the binding
    /// declared `retry:`; the reconnect defaults (kInitialReconnectBackoff
    /// doubling to kMaxReconnectBackoff) when it did not.
    std::optional<LaneBackoff> backoff;
    /// The most bytes of envelopes one send carries.
    std::size_t max_body_bytes = kDefaultMaxBodyBytes;
    /// The binding's `verify:`: the name of the trust set of the host's that
    /// every `200` is verified under (docs/adr/0109, D9). None takes a `200`
    /// as it comes.
    std::optional<std::string> verify;
};

/// What the client tells the router. Each runs on a client thread; none of
/// them may call back into the client's stop().
struct ClientEvents {
    std::function<void(MeshEnvelope)> receive;
    std::function<void()> ready;
    std::function<void(CommunicationError)> notReady;
    std::function<void(CommunicationError)> fault;
    /// An envelope no exchange the server answered took, with the attempts
    /// made before the send that failed, as offered (Client::offer), and the
    /// words of why (docs/adr/0181, D12). The router sends it again, or gives
    /// it up, as its retry policy says. When unset the client raises it as
    /// section 16.7 row 2 through `fault`.
    std::function<void(MeshEnvelope, RetryAttempts, std::string)> unsent;
    /// An envelope its server refused for good, a status that asking again
    /// does not change (docs/adr/0181, D13), with the attempts made before
    /// the send refused and the words of why. The router gives it up:
    /// section 16.7 row 3, counted on from them. When unset the client raises
    /// it as section 16.7 row 2 through `fault`.
    std::function<void(MeshEnvelope, RetryAttempts, std::string)> refused;
    /// Runs while the client holds the response it is taking in, so the
    /// router's requests are sent again before that response's envelopes
    /// reach it; it may queue envelopes on this client (send, offer).
    std::function<void()> restarted;
    /// An instance's server fenced it (docs/adr/0181, D9): the envelopes it
    /// had not acknowledged, each of an outcome that cannot be known and none
    /// sent again. Runs while the client holds the answer of the fence, before
    /// any later answer is taken in, so the router lets go of each request
    /// among them before a restart could send it again.
    std::function<void(std::vector<MeshEnvelope>)> fenced;
};

/// The requests a router sent over one `https` binding, each as it was handed
/// on to the client (its ids and its sequence stamp as they left), kept so
/// that a server that started again without the reply is asked again
/// (SCE_MESH.md section 22.4, "A new incarnation asks again"). Whether a
/// request still waits is the router's to say, from the table that correlates
/// its reply; one that no longer waits is let go whenever a request is
/// recorded or the waiting ones are read, so the table holds about what
/// waits. Thread-safe; `waits` is called with no lock of this table held.
class WaitingRequests {
public:
    using Waits = std::function<bool(const MeshEnvelope &)>;

    /// Keep `request`, which is leaving now, unless a request of the same
    /// envelope id is kept already (one sent again is that request).
    void record(const MeshEnvelope &request, const Waits &waits) {
        (void)stillWaiting(waits);
        std::lock_guard<std::mutex> lock(mutex_);
        for (const auto &kept : requests_) {
            if (kept->id == request.id) {
                return;
            }
        }
        requests_.push_back(std::make_shared<const MeshEnvelope>(request));
    }

    /// The requests that still wait, in the order they left; the others are
    /// let go.
    std::vector<MeshEnvelope> stillWaiting(const Waits &waits) {
        std::vector<std::shared_ptr<const MeshEnvelope>> snapshot;
        {
            std::lock_guard<std::mutex> lock(mutex_);
            snapshot = requests_;
        }
        std::vector<MeshEnvelope> waiting;
        std::vector<std::shared_ptr<const MeshEnvelope>> answered;
        for (const auto &kept : snapshot) {
            if (waits(*kept)) {
                waiting.push_back(*kept);
            } else {
                answered.push_back(kept);
            }
        }
        if (!answered.empty()) {
            std::lock_guard<std::mutex> lock(mutex_);
            requests_.erase(std::remove_if(requests_.begin(), requests_.end(),
                                           [&answered](const std::shared_ptr<const MeshEnvelope> &kept) {
                                               return std::find(answered.begin(), answered.end(), kept) !=
                                                      answered.end();
                                           }),
                            requests_.end());
        }
        return waiting;
    }

    /// Let go of the request whose envelope id is `id`, whatever its router
    /// says of it: a fence ended it with an outcome that cannot be known
    /// (docs/adr/0181, D9), and it is never sent again. Nothing when no
    /// request of that id is kept.
    void letGo(const std::array<std::uint8_t, 16> &id) {
        std::lock_guard<std::mutex> lock(mutex_);
        requests_.erase(
            std::remove_if(requests_.begin(), requests_.end(),
                           [&id](const std::shared_ptr<const MeshEnvelope> &kept) { return kept->id == id; }),
            requests_.end());
    }

    /// How many requests are kept, waiting or not yet let go.
    std::size_t size() const {
        std::lock_guard<std::mutex> lock(mutex_);
        return requests_.size();
    }

private:
    mutable std::mutex mutex_;
    std::vector<std::shared_ptr<const MeshEnvelope>> requests_;
};

/// The host's part of a router with `https` bindings: the adapter it chose
/// and, for `bearer`, `install`, `key` and a binding that verifies, its
/// credentials; for `key` and a binding that verifies, the cryptography it
/// links (host/SodiumCoseCrypto.h, on libsodium).
struct ClientHost {
    ClientHost() = default;

    /// A host of `transport`, `credentials` and `crypto`, the ones left out
    /// none: a host whose bindings need no credentials or signatures names its
    /// transport alone.
    explicit ClientHost(HttpsTransport *transport_, Credentials *credentials_ = nullptr,
                        StandardHost::CoseCrypto *crypto_ = nullptr)
        : transport(transport_), credentials(credentials_), crypto(crypto_) {}

    HttpsTransport *transport = nullptr;
    Credentials *credentials = nullptr;
    StandardHost::CoseCrypto *crypto = nullptr;
    /// What the client reports each exchange to, by the status its server answered (docs/adr/0109,
    /// D16; host/Metrics.h): none reports nothing. It outlives the client.
    SCE::Metrics::Metrics *metrics = nullptr;
    /// The instance this machine runs as, when it is an instance of an open
    /// machine (docs/adr/0181, D3): the id the host drew once (drawInstanceId)
    /// or has of its own, and keeps with the credentials of the name. Every
    /// exchange then posts under the pair, and the client joins before it
    /// carries anything.
    std::optional<std::string> instance;
};

// ── The wire, as functions the client and the conformance kit share ──

/// `<base>/sce-mesh/1/<client>`, one `/` between the base and the path, and
/// `<base>/sce-mesh/1/<client>/<instance>` for an instance of an open machine.
std::string exchangeUrl(const std::string &base, const std::string &client,
                        const std::optional<std::string> &instance = std::nullopt);

/// Whether `id` is an instance id (docs/adr/0113, D1): 1 to
/// kMaxInstanceIdChars characters, each an ASCII letter or digit, `.`, `_` or
/// `-`, the rule of the Rust runtime's `is_instance_id`.
bool isInstanceId(std::string_view id);

/// A fresh instance id (docs/adr/0181, D3): 16 bytes of the operating
/// system's random source, the one an installation secret is drawn from, in
/// base64url without padding, 22 characters that are always an instance id.
/// For a host's first start: an id that changes is another instance to the
/// server. Empty when the source could not be read.
std::optional<std::string> drawInstanceId();

/// `text` without the space around it, as a field's value is read
/// (RFC 9110 section 5.5).
std::string_view trimField(std::string_view text);

/// An incarnation as a strong entity tag (RFC 9110 section 8.8.3): its
/// decimal digits in double quotes (docs/adr/0113, D4).
std::string entityTag(std::uint64_t incarnation);

/// The incarnation a strong entity tag of entityTag's form names; empty for
/// anything else, a weak tag, a list or `*` among them.
std::optional<std::uint64_t> incarnationOf(std::string_view tag);

/// A request or response body: each envelope's CBOR bytes, one after another.
std::vector<std::uint8_t> encodeBody(const std::vector<MeshEnvelope> &envelopes);

/// Where each item of a CBOR sequence starts and how long it is. False at the
/// first byte that starts no well-formed item, with `position` its offset;
/// the items before it are in `items`.
bool splitCborSequence(const std::uint8_t *data, std::size_t size,
                       std::vector<std::pair<std::size_t, std::size_t>> &items, std::size_t &position);

/// The value of the first header field named `name`, compared without regard
/// to ASCII case.
std::optional<std::string> headerValue(const std::vector<HttpsHeader> &headers, std::string_view name);

/// A number of decimal digits that fits 64 bits, with no sign and no space.
std::optional<std::uint64_t> parseUnsigned(std::string_view text);

/// What a `Retry-After` value asks, read without a clock (RFC 9110 section
/// 10.2.3).
struct RetryAfter {
    enum class Kind {
        /// To wait `seconds`.
        Delay,
        /// To wait for the moment `seconds` after the Unix epoch.
        Date,
    };
    Kind kind = Kind::Delay;
    std::uint64_t seconds = 0;
};

/// The two forms a `Retry-After` value takes: delay-seconds, or an HTTP-date
/// in the IMF-fixdate form (RFC 9110 section 5.6.7), as the Rust host core
/// reads them. Empty for a value of neither form.
std::optional<RetryAfter> readRetryAfter(std::string_view value);

/// How long a `Retry-After` value asks to wait from `now`, at most a day: a
/// date already past asks for no wait. Empty for a value of neither form.
std::optional<std::chrono::milliseconds> retryAfter(std::string_view value, std::chrono::system_clock::time_point now);

/// Base64url without padding (RFC 4648 section 5), the form of an
/// installation secret in the Authorization header.
std::string base64url(const std::uint8_t *data, std::size_t size);

/// Draw an installation secret from the operating system's random source
/// (getrandom on Linux, arc4random_buf on the BSDs and Apple systems,
/// BCryptGenRandom on Windows). False when the source could not be read.
bool drawInstallSecret(InstallSecret &out);

/// A fresh mailbox incarnation, drawn from the same source as an installation
/// secret: kEpochBytes bytes as lowercase hexadecimal digits. Empty when the
/// source could not be read.
std::optional<std::string> drawEpoch();

/// Whether `text` names a mailbox incarnation: exactly 2 * kEpochBytes
/// lowercase hexadecimal digits.
bool isEpoch(std::string_view text);

// The core the client is the shell of (mesh/transports/HttpsClientCore.h).
class ClientCore;
struct Effect;
struct Input;
struct LinkEvent;
struct Task;
enum class Lane;

/// The client of one `https` binding: the shell of a ClientCore, which
/// decides, over the port and on two threads, one for each of its lanes.
class Client {
public:
    Client(ClientConfig config, ClientHost host, ClientEvents events);
    Client(const Client &) = delete;
    Client &operator=(const Client &) = delete;
    ~Client();

    /// Start polling and sending. False when the host gave no adapter, or the
    /// client was started before, or the binding verifies (`verify:`) and the
    /// host gave no crypto or holds no trust set of that name: a deployment
    /// that asks for verification is never run without it. False too when the
    /// host names an instance that is no instance id (isInstanceId).
    bool start();

    /// End every exchange and join the client's threads. What the outbox
    /// still holds is discarded, and the router is told nothing of the stop.
    /// Idempotent.
    void stop();

    /// What became of an envelope offered for a send.
    enum class Offer {
        /// Queued for the next send.
        Queued,
        /// The client is not running.
        Stopped,
        /// The outbox holds kOutboxCapacity envelopes.
        Full,
    };

    /// Queue an envelope for the next send, raising nothing. For a caller
    /// that reports a refusal itself, as the section 10.10 OutboundBuffer's
    /// dispatcher does. An envelope with no wire form (an entry past its
    /// bound, MeshEnvelopeCodec.h) is raised as section 16.7 row 2 here and
    /// carried by no exchange; it answers Queued, as what became of it was
    /// told. `attempts` are the attempts made to send it before this one,
    /// kept with it and handed back with it should no exchange carry it
    /// (ClientEvents::unsent).
    Offer offer(const MeshEnvelope &env, RetryAttempts attempts = {});

    /// Queue an envelope for the next send. False when the client is not
    /// running, or the outbox is full, which raises section 16.7 row 9.
    bool send(const MeshEnvelope &env);

    /// Whether the last exchange was answered `200`.
    bool ready() const noexcept {
        return ready_.load(std::memory_order_acquire);
    }

    /// The highest mailbox number delivered so far, which the next request
    /// acknowledges.
    std::uint64_t acknowledged() const noexcept {
        return acknowledged_.load(std::memory_order_acquire);
    }

    /// The mailbox incarnation the acknowledgement counts in: the last one a
    /// `200` named, empty before the first.
    std::string epoch() const;

private:
    /// Carry out what a lane is asked, one task at a time, until it is asked
    /// to stop or the client stops.
    void runLane(Lane lane);
    /// Step the core with `input` and carry out what it answers, in the turn
    /// every step of a lane takes, so the router is told the effects of one
    /// step before those of the next.
    void feed(Input input);
    /// Carry out `effects`: count, tell the router, or hand a lane its task.
    void perform(std::vector<Effect> effects);
    void tell(LinkEvent event);
    /// How a wait of a lane ended: it was waited out, the core asked something
    /// else of the lane meanwhile, or the client stops.
    enum class WaitEnd { Out, Asked, Stopping };
    WaitEnd waitOut(Lane lane, std::chrono::milliseconds wait);

    /// What `lane` was asked and has not begun. Read under `mutex_`.
    std::vector<Task> &tasksOf(Lane lane) {
        return lane == Lane::Poll ? pollTasks_ : sendTasks_;
    }

    void raise(CommunicationError err);

    ClientConfig config_;
    ClientHost host_;
    ClientEvents events_;
    HttpsCancellation cancellation_;

    /// Held while the flags below and the lanes' tasks are read or moved.
    std::mutex mutex_;
    std::condition_variable wake_;
    bool running_ = false;
    bool stopping_ = false;
    /// What each lane was asked and has not begun, in the order asked.
    std::vector<Task> pollTasks_;
    std::vector<Task> sendTasks_;

    /// Held while the core steps, and while its state is read.
    mutable std::mutex core_mutex_;
    std::unique_ptr<ClientCore> core_;
    /// Held from a lane's step through the effects it gave.
    std::mutex turn_mutex_;
    /// The core's readiness and acknowledgement as its last step left them.
    std::atomic<bool> ready_{false};
    std::atomic<std::uint64_t> acknowledged_{0};
    /// The key every request is signed with under the `key` authenticator.
    std::optional<Signatures::RequestSigner> signer_;

    std::thread poller_;
    std::thread sender_;
};

}  // namespace SCE::Mesh::Https

#endif  // SCE_CPP_MESH_TRANSPORTS_HTTPS_CLIENT_H
