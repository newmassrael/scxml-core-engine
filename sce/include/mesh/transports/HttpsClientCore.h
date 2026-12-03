// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The decisions of the C++ client of the Mesh binding over HTTP (SCE_MESH.md
// section 22; docs/adr/0181, D7), as a state machine that moves nothing: it
// has no thread, lock, clock, random source, credential store or transport.
// A shell gives ClientCore::step what happened, as an Input, and carries out
// what it answers, as Effects; the shell is Client (HttpsClient.h), over the
// port and on its two threads. The vocabulary is the Rust host core's
// (backends/rust/mesh/src/https/client_core.rs): an Input, an Effect, a Task
// a Lane is asked, and a Wait.
//
// A step is a function of the core and its input alone, and both are plain
// data, so the inputs of a run with the effects each gave are the run's trace,
// and the same inputs give the same effects again. The one host object the
// core reads is the cryptography of a binding that verifies or signs
// (CoreSettings::crypto), for a body's digest and a signature's verification,
// both functions of their bytes; it never draws from its random source.
//
// The freshness step (docs/adr/0117, D4): a client that signs signs, with
// each request, the last value of the freshness step its server gave it, and
// takes a value from a `200` it took and from a `401` that refuses a request
// for its freshness, each verified under `verify:` when the binding verifies.
// A refusal took nothing in: what the request carried goes again, at once when
// the client now holds a value other than the one refused, and after the
// lane's backoff when it does not. Which value it holds is FreshStep's rules
// (HttpsFreshStep.h).
//
// What the shell owes the core: it gives one input at a time; it tells its
// host the effects of a step in their order, and those of one step before
// those of the next; it does what a lane is asked one task at a time, in the
// order asked, and gives back the input each task names.

#pragma once

#include "host/CoseCrypto.h"
#include "host/Metrics.h"
#include "mesh/CommunicationError.h"
#include "mesh/MeshEnvelope.h"
#include "mesh/transports/HttpsClient.h"
#include "mesh/transports/HttpsFreshStep.h"
#include "mesh/transports/HttpsSignature.h"
#include "mesh/transports/HttpsTransport.h"

#include <chrono>
#include <cstddef>
#include <cstdint>
#include <deque>
#include <optional>
#include <string>
#include <vector>

namespace SCE::Mesh::Https {

/// The error of a link fault of `reason`, on the binding to `target`: the
/// transport named, the rest for the caller to fill.
CommunicationError linkError(ReasonCode reason, const std::string &target);

/// One of the client's two lines of exchanges, each with at most one in
/// flight.
enum class Lane {
    /// One held exchange after another, carrying nothing.
    Poll,
    /// An exchange that asks for no hold whenever the outbox holds something.
    Send,
};

/// What a lane waits for.
struct Wait {
    enum class Kind {
        /// This long, from now.
        For,
        /// This long, from now, moved either way by the jitter of the
        /// binding's retry policy (RetryPolicy::jitter_pct).
        Spread,
    };
    Kind kind = Kind::For;
    std::chrono::milliseconds duration{0};

    bool operator==(const Wait &other) const {
        return kind == other.kind && duration == other.duration;
    }
};

/// What a request needs that a core without a random source, a clock and the
/// host's credentials cannot make.
struct Drawn {
    /// A fresh nonce, the base64url of Signatures::kNonceBytes random bytes,
    /// when the task asked for one.
    std::string nonce;
    /// The moment, in seconds since the Unix epoch.
    std::int64_t moment = 0;
    /// The Authorization value of a `bearer` client, made of the token its
    /// host gives now; none when the host gives none.
    std::optional<std::string> authorization;
};

/// What happened, as the shell tells the core. One a lane is not waiting for
/// gives no effect.
struct Input {
    enum class Kind {
        /// The shell started: it carries out what it is asked from now on.
        Started,
        /// The router queued an envelope for a send.
        Transmitted,
        /// A Task::Kind::Draw is done.
        Drawn,
        /// A Task::Kind::Sign is done.
        Signed,
        /// A Task::Kind::Carry is done: what the exchange ended as.
        Answered,
        /// A Task::Kind::Wake is done: the moment the lane waited for came.
        Woken,
        /// The client stops.
        Stop,
    };
    Kind kind = Kind::Stop;
    /// The lane of a task's input.
    Lane lane = Lane::Poll;
    /// Transmitted: the envelope.
    MeshEnvelope envelope;
    /// Drawn: what was drawn, or none when the random source gave nothing.
    std::optional<Https::Drawn> drawn;
    /// Signed: the fields that sign the request, or none when they could not
    /// be made.
    std::optional<std::vector<HttpsHeader>> fields;
    /// Answered: what the adapter answered.
    HttpsExchange answer;
    /// Answered: when the answer came, which an HTTP-date in Retry-After is
    /// read against.
    std::chrono::system_clock::time_point at{};

    static Input started();
    static Input transmitted(MeshEnvelope queued);
    static Input drew(Lane of, std::optional<Https::Drawn> what);
    static Input signedWith(Lane of, std::optional<std::vector<HttpsHeader>> made);
    static Input answered(Lane of, HttpsExchange came, std::chrono::system_clock::time_point when);
    static Input woken(Lane of);
    static Input stop();
};

/// What the router is told.
struct LinkEvent {
    enum class Kind {
        /// ClientEvents::receive, with `envelope`.
        Receive,
        /// ClientEvents::ready.
        Ready,
        /// ClientEvents::notReady, with `error`.
        NotReady,
        /// ClientEvents::fault, with `error`.
        Fault,
        /// ClientEvents::restarted.
        Restarted,
    };
    Kind kind = Kind::Ready;
    MeshEnvelope envelope;
    CommunicationError error;
};

/// What a lane needs done, and the Input that says it is.
struct Task {
    enum class Kind {
        /// Read the moment, the bearer token under `bearer`, and, when
        /// `nonce` says so, draw a nonce: Input::Kind::Drawn.
        Draw,
        /// Make the fields that sign the request of `headers` to
        /// `targetUri`, as made at `created` (seconds since the Unix epoch),
        /// with the client's request key: Input::Kind::Signed.
        Sign,
        /// Carry `request` over the port: Input::Kind::Answered.
        Carry,
        /// Wait `wait`: Input::Kind::Woken.
        Wake,
        /// The lane is over: it makes no exchange any more.
        Stop,
    };
    Kind kind = Kind::Stop;
    /// Draw: whether a nonce is drawn.
    bool nonce = false;
    /// Sign: the target URI as a signature covers it.
    std::string targetUri;
    /// Sign: the request's fields so far.
    std::vector<HttpsHeader> headers;
    /// Sign: the moment the signature is made at.
    std::int64_t created = 0;
    /// Carry: the exchange; its cancellation is the shell's to set.
    HttpsRequest request;
    /// Wake: how long.
    Wait wait;
};

/// What the shell does, in the order a step gives it.
struct Effect {
    enum class Kind {
        /// Report an exchange by the status its server answered, or none
        /// (docs/adr/0109, D16).
        Count,
        /// Tell the router `event`.
        Tell,
        /// Ask `lane` to do `task`.
        Ask,
    };
    Kind kind = Kind::Count;
    SCE::Metrics::ExchangeOutcome outcome = SCE::Metrics::ExchangeOutcome::NoResponse;
    LinkEvent event;
    Lane lane = Lane::Poll;
    Task task;
};

/// What a core decides by: one client's binding, as its shell read it from
/// the configuration and the host when it started.
struct CoreSettings {
    /// The URL every exchange posts to (exchangeUrl).
    std::string url;
    /// The same URL as a signature covers it (`@target-uri`).
    std::string targetUri;
    /// The binding's target (`#peer`), as a CommunicationError names it.
    std::string target;
    /// The Authorization value of every request, when the credential is a
    /// fixed one (`install`).
    std::optional<std::string> authorization;
    /// Whether each request's Authorization is read from what the shell drew
    /// for it (`bearer`): a token the host renews is used at once.
    bool bearer = false;
    /// Whether the client signs its requests (`key`), and with each the value
    /// of the freshness step its server gave it last. The key is the shell's.
    bool signs = false;
    /// The keys a `200` is verified under, when the binding verifies.
    std::optional<std::vector<Signatures::TrustedKey>> verify;
    /// The host's cryptography, for a body's digest and a signature's
    /// verification; set whenever `signs` or `verify` is.
    StandardHost::CoseCrypto *crypto = nullptr;
    /// How long a poll asks the server to hold it.
    std::chrono::milliseconds hold{25000};
    /// The binding's retry policy, if it declared one.
    std::optional<RetryPolicy> retry;
};

/// The client's state, and the one function that moves it (step).
class ClientCore {
public:
    explicit ClientCore(CoreSettings settings);

    /// Take `input`, and answer what the shell does now.
    std::vector<Effect> step(Input input);

    /// Whether the client stopped.
    bool stopped() const noexcept {
        return stopped_;
    }

    /// Whether the last exchange the client judged ready it: from the first
    /// `200` until an exchange fails at the transport.
    bool ready() const noexcept {
        return readiness_ == Readiness::Ready;
    }

    /// The highest mailbox number delivered, which the next request
    /// acknowledges.
    std::uint64_t acknowledged() const noexcept {
        return acknowledged_;
    }

    /// The mailbox incarnation the acknowledgement counts in: the last one a
    /// `200` named, empty before the first.
    const std::string &epoch() const noexcept {
        return epoch_;
    }

    /// How many envelopes wait for a send, those of an exchange in flight
    /// not among them.
    std::size_t outboxSize() const noexcept {
        return outbox_.size();
    }

private:
    enum class Readiness { Unknown, Ready, NotReady };

    /// One envelope waiting for a send, with the attempts made for it.
    struct Pending {
        MeshEnvelope env;
        std::uint32_t attempts = 0;
    };

    /// Where a request's acknowledgement stood when it was made, the nonce it
    /// carried (empty when it carried none), which a response's signature
    /// answers, and the generation of the value of the freshness step it
    /// signed (0 for none).
    struct Sent {
        std::uint64_t ack = 0;
        std::string epoch;
        std::string nonce;
        std::uint64_t fresh = 0;
    };

    /// What one exchange's answer means for the client.
    struct Verdict {
        enum class Kind {
            /// `200`: the body is taken in.
            Taken,
            /// `200` that did not verify under `verify:`: nothing of it is
            /// taken (SCE_MESH.md section 22.9).
            Unverified,
            /// `401` that refused the request for its freshness and gave the
            /// present value of the step (docs/adr/0117, D4): nothing of it
            /// was taken in.
            Stale,
            /// `429` or `503`: wait, then make the same exchange again.
            Shed,
            /// `413`: the body was too big.
            TooBig,
            /// A status the client cannot take back (a `4xx` but `408`).
            Refused,
            /// A status worth trying again (`408`, a `5xx` but `503`).
            Transient,
            /// No response.
            Failed,
        };
        Kind kind = Kind::Failed;
        std::chrono::milliseconds wait{0};
        std::string error;
    };

    /// Where a lane is.
    enum class Phase {
        /// It waits for something to carry, or for the shell to start.
        Idle,
        /// It waits for Input::Kind::Woken.
        Waiting,
        /// It waits for Input::Kind::Drawn.
        Drawing,
        /// It waits for Input::Kind::Signed.
        Signing,
        /// It waits for Input::Kind::Answered.
        InFlight,
        /// It makes no exchange any more.
        Stopped,
    };

    struct LaneState {
        Phase phase = Phase::Idle;
        /// The exchanges that ended otherwise since the lane's last `200`,
        /// which its backoff grows by.
        std::uint32_t failures = 0;
        /// The envelopes the exchange carries (the send lane's).
        std::vector<Pending> batch;
        /// What the exchange's request was made with.
        Sent sent;
        /// The request, while it is made.
        HttpsRequest request;
    };

    LaneState &state(Lane lane) {
        return lane == Lane::Poll ? poll_ : send_;
    }

    void begin(Lane lane, std::vector<Effect> &effects);
    void sendNext(std::vector<Effect> &effects);
    void takeDrawn(Lane lane, std::optional<Drawn> drawn, std::vector<Effect> &effects);
    void takeSigned(Lane lane, std::optional<std::vector<HttpsHeader>> fields, std::vector<Effect> &effects);
    void carry(Lane lane, std::vector<Effect> &effects);
    void notMade(Lane lane, std::vector<Effect> &effects);
    void takeAnswer(Lane lane, const HttpsExchange &answer, std::chrono::system_clock::time_point at,
                    std::vector<Effect> &effects);
    void wake(Lane lane, std::vector<Effect> &effects);
    void stop(std::vector<Effect> &effects);

    Verdict judge(const HttpsExchange &answer, const Sent &sent, std::chrono::system_clock::time_point at,
                  std::vector<Effect> &effects);
    /// What of the request made with `sent` an answer's signature covers.
    Signatures::Answered answeredBy(const Sent &sent) const;
    /// Take the value of the freshness step `answer` gives, when it gives one
    /// of the profile: the client signs it from now on unless it holds a later
    /// one (FreshStep::Held::give). Whether the answer gave one.
    bool takeFresh(const HttpsExchange &answer);
    /// The server refused the exchange of `lane` for the value of the
    /// freshness step it signed, or for signing none, and gave the present
    /// value, which is taken: what the exchange carried goes again first, at
    /// once when the client now holds another value, and after the lane's
    /// backoff when it does not (FreshStep::Held::againAtOnce).
    void takeRefusal(Lane lane, const HttpsExchange &answer, std::vector<Effect> &effects);
    void takeIn(const HttpsExchange &answer, const Sent &sent, std::vector<Effect> &effects);
    void becomeReady(std::vector<Effect> &effects);
    void becomeNotReady(const std::string &why, std::vector<Effect> &effects);
    void refusedName(std::uint16_t status, std::vector<Effect> &effects);
    void unauthenticated(const std::string &why, std::vector<Effect> &effects);
    /// Hand `batch`, which no answered exchange took, to the retry policy:
    /// each envelope told not sent, or put back to go again after the
    /// policy's backoff. Then the send lane goes on.
    void failEnvelopes(std::vector<Pending> batch, const std::string &why, bool retryable,
                       std::vector<Effect> &effects);
    void putBack(std::vector<Pending> batch);
    Wait backoffFor(std::uint32_t attempts) const;
    Wait reconnectBackoff(std::uint32_t failures) const;
    void ask(Lane lane, Task task, std::vector<Effect> &effects);
    void waitFor(Lane lane, Wait wait, std::vector<Effect> &effects);
    void tell(LinkEvent event, std::vector<Effect> &effects);
    void fault(CommunicationError err, std::vector<Effect> &effects);

    CoreSettings settings_;
    std::deque<Pending> outbox_;
    std::size_t batchLimit_ = kMaxBatch;
    std::uint64_t acknowledged_ = 0;
    std::string epoch_;
    Readiness readiness_ = Readiness::Unknown;
    /// Whether the last answer refused the name, so a run of them is told once.
    bool refused_ = false;
    /// Whether the last `200` did not verify, so a run of them is told once.
    bool unauthenticated_ = false;
    /// What the client knows of the value of the freshness step it signs, and
    /// the value's text; read only by a client that signs.
    FreshStep::Held fresh_;
    std::optional<std::string> freshValue_;
    bool stopped_ = false;
    LaneState poll_;
    LaneState send_;
};

}  // namespace SCE::Mesh::Https
