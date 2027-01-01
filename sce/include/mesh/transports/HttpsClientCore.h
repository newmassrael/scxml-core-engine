// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The decisions of the C++ client of the Mesh binding over HTTP (SCE_MESH.md
// section 22; docs/adr/0181, D7), as a state machine that moves nothing: it
// has no thread, lock, clock, random source, credential store or transport.
// A shell gives ClientCore::step what happened, as an Input, and carries out
// what it answers, as Effects; the shell is Client (HttpsClient.h), over the
// port and on its two threads.
//
// It restates the Rust host core (backends/rust/mesh/src/https/client_core.rs)
// in its vocabulary: an Input, an Effect, a Task a Lane is asked, a Wait and a
// LinkEvent, each the Rust core's, so that a trace of one is a trace of the
// other. A message is an envelope's CBOR bytes, as the Rust core's is a link
// message: the C++ client's link is of version 1, bare (docs/adr/0181, D1),
// and the shell encodes what the router sends and decodes what the core hands
// on. tests/mesh_corpora/https_client_core_corpus.json holds the runs of the Rust
// core's own tests, which the Rust core writes and HttpsClientCoreCorpusTest
// replays here.
//
// A step is a function of the core and its input alone, and both are plain
// data, so the inputs of a run with the effects each gave are the run's trace,
// and the same inputs give the same effects again. The one host object the
// core reads is the cryptography of a binding that verifies or signs
// (CoreSettings::crypto), for a body's digest, a signature's verification and
// an envelope's number, each a function of its bytes; it never draws from its
// random source.
//
// The freshness step (docs/adr/0117, D4): a client that signs signs, with
// each request, the last value of the freshness step its server gave it, and
// takes a value from a `200` it took and from a `401` that refuses a request
// for its freshness, each verified under `verify:` when the binding verifies.
// A refusal took nothing in: what the request carried goes again, at once when
// the client now holds a value other than the one refused, and after the
// lane's backoff when it does not (FreshStep, HttpsFreshStep.h).
//
// An instance of an open machine (docs/adr/0113, D4 and D5; docs/adr/0181):
// a client whose URL names the pair `<machine>/<instance>` joins before it
// carries anything. The poll lane's exchange is a join, which names no
// incarnation and carries a nonce, the same one while a join is repeated, and
// the send lane waits. It takes the incarnation the join is offered (`ETag`)
// and makes every other exchange under it (`If-Match`) with its low-water
// mark (`Sce-Mesh-Mark`). A fence of that incarnation (`412`) tells the
// router every envelope the server had not acknowledged
// (LinkEvent::Kind::Fenced), carries none of it again, and joins anew.
//
// What the C++ client keeps of its own (docs/adr/0181, D7): row 10 for a name
// its server refused (CoreSettings::tellsRefusedName) and a bearer token drawn
// for each exchange (CoreSettings::bearer). The generated C++ router relies on
// each; neither is the Rust core's, and each is off in every run of the
// corpus. What no exchange took is handed back with the attempts it was
// transmitted with (docs/adr/0181, D12), and the router sends it again under
// its retry policy, as the Rust router does.
//
// A status the server answered (docs/adr/0181, D13) is of one class
// (StatusClass), which says what becomes of what the request carried: taken
// in, sent again after load shed, handed back to go again under the retry
// policy, sent again once after a refusal of the credential, sent again one
// envelope to an exchange after a body too large, or refused for good
// (LinkEvent::Kind::Refused), each envelope with the attempts it was
// transmitted with.
//
// What the shell owes the core: it gives one input at a time; it tells its
// host the effects of a step in their order, and those of one step before
// those of the next; it does what a lane is asked one task at a time, in the
// order asked, and gives back the input each task names. A Task::Kind::Stop
// ends a Task::Kind::Wake still being waited out, and another
// Task::Kind::Wake takes its place; nothing else is asked of a lane that has a
// task unanswered.
//
// What its server did not take in (docs/adr/0248, D5, the amendment of
// 2026-12-28): a `200` may name some of what its request carried as not taken
// in. The client keeps it apart from what waits, carries it again before what
// is new once the wait its server asked is over, and goes on with the rest
// meanwhile. The core has no clock, so the wait counts from the first moment
// the send lane reads after the `200`. How many are kept so, and how far past
// the lowest number among them a new one is carried, is bounded by
// kPartialMost; at the bound what is new waits in the outbox.

#pragma once

#include "host/CoseCrypto.h"
#include "host/Metrics.h"
#include "mesh/CommunicationError.h"
#include "mesh/RetryAttempts.h"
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

/// One message of the client's link: an envelope's CBOR bytes.
using Message = std::vector<std::uint8_t>;

/// What a status the server answered says of the request it answers, and so
/// of what the request carried (SCE_MESH.md section 22.4; docs/adr/0181, D13):
/// the Rust core's `StatusClass`, one table which both cores are held to by
/// tests/mesh/https_status_classes.json.
enum class StatusClass {
    /// `200`: taken in (section 22.3).
    Taken,
    /// `429` and `503`: the server sheds load. What was carried goes again
    /// after the wait it asks, and no attempt is counted (RFC 6585 section 4;
    /// RFC 9110 section 15.6.4).
    Shed,
    /// `408`, `421`, `425`, and every `5xx` but `501`, `503` and `505`:
    /// the server did not take the request, and may when it is asked again.
    /// What was carried is handed back to go again under the retry policy
    /// (RFC 9110 sections 15.5.9, 15.5.20 and 15.6; RFC 8470 section 5.2).
    Retry,
    /// `401`: the credential was refused. What was carried goes again once
    /// under the credential as it stands, that send counted, and a second
    /// refusal is final (RFC 9110 section 15.5.2).
    Credential,
    /// `413`: the body was larger than the server takes. What several
    /// envelopes made goes again one to an exchange, and a `413` of one alone
    /// is final (RFC 9110 section 15.5.14).
    Smaller,
    /// `412`: the fence of an exchange made under an incarnation
    /// (docs/adr/0113, D4); of an exchange that named none, final (RFC 9110
    /// section 15.5.13).
    Fence,
    /// Every other status: the server's final answer to the request, which
    /// asking again does not change. What was carried is given up (RFC 9110
    /// sections 15.5, 15.6.2 and 15.6.6).
    Final,
};

/// The class of the status `status`.
StatusClass classOf(std::uint16_t status);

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
        /// This long, from now, moved either way by the jitter of the lane's
        /// backoff (Backoff::jitter).
        Spread,
        /// The moment `duration` names, since the Unix epoch; one already past
        /// is no wait.
        Until,
    };
    Kind kind = Kind::For;
    std::chrono::milliseconds duration{0};

    bool operator==(const Wait &other) const {
        return kind == other.kind && duration == other.duration;
    }
};

/// The waits of a lane between exchanges after a failed one: `initial`, grown
/// by `factor` with each failure up to `max` (the Rust core's `Backoff`).
struct Backoff {
    std::chrono::milliseconds initial = kInitialReconnectBackoff;
    std::chrono::milliseconds max = kMaxReconnectBackoff;
    /// What each failure multiplies the wait by; below 1 is read as 1.
    double factor = 2.0;
    /// Whether the shell spreads each wait (Wait::Kind::Spread).
    bool jitter = false;

    /// The wait before attempt `attempt` (the first is 0), before any jitter.
    std::chrono::milliseconds baseDelay(std::uint32_t attempt) const;
};

/// What a request needs that a core without a random source, a clock and the
/// host's credentials cannot make.
struct Drawn {
    /// A fresh nonce, the base64url of Signatures::kNonceBytes random bytes,
    /// when the task asked for one.
    std::string nonce;
    /// The moment, since the Unix epoch.
    std::chrono::milliseconds moment{0};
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
        /// The router sent an envelope to the server: `message`, its bytes.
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
    /// Transmitted: the envelope's bytes.
    Message message;
    /// Transmitted: the attempts made to send the envelope before this one,
    /// kept with it and handed back with it (docs/adr/0181, D12).
    RetryAttempts attempts;
    /// Drawn: what was drawn, or none when the random source gave nothing.
    std::optional<Https::Drawn> drawn;
    /// Signed: the fields that sign the request, or none when they could not
    /// be made.
    std::optional<std::vector<HttpsHeader>> fields;
    /// Answered: what the adapter answered.
    HttpsExchange answer;

    static Input started();
    static Input transmitted(Message sent, RetryAttempts made = {});
    static Input drew(Lane of, std::optional<Https::Drawn> what);
    static Input signedWith(Lane of, std::optional<std::vector<HttpsHeader>> made);
    static Input answered(Lane of, HttpsExchange came);
    static Input woken(Lane of);
    static Input stop();
};

/// What the router is told, each of the server (the Rust core's `LinkEvent`,
/// whose peer is the binding's), and one of the C++ client's own.
struct LinkEvent {
    enum class Kind {
        /// The binding is ready.
        Ready,
        /// `message`, a mailbox envelope, in mailbox order and once. Bytes
        /// that are no envelope are handed on as they are, for the shell to
        /// raise (section 16.7 row 4), so that nothing is dropped unseen.
        Received,
        /// `message`, which no exchange the server answered took: not sent,
        /// with `attempts`, those it was transmitted with. `words` say why.
        Unsent,
        /// `message`, which the server refused for good, answering `status`
        /// (docs/adr/0181, D13): with `attempts`, those it was transmitted
        /// with, from which the router counts the refusal and gives it up.
        /// `words` say why.
        Refused,
        /// `message`, a request whose deadline passed before an exchange the
        /// server answered took it in: no exchange carries it any more
        /// (SCE_MESH.md section 22.4). The deadline's own error answers it.
        Expired,
        /// The client stopped, and what the server holds for it cannot reach
        /// it any more; `words` say so.
        Lost,
        /// An exchange of a ready client failed at the transport: it is ready
        /// no more, and the server keeps what it holds for it; `words` say
        /// how.
        Interrupted,
        /// The server's mailbox numbers in a new incarnation that replaces the
        /// one the client knew: what it held is gone.
        Restarted,
        /// An answer did not verify under `verify:` (section 22.9); told once
        /// per run of them, `words` saying why.
        Unauthenticated,
        /// The server fenced the instance (docs/adr/0113, D4): `messages` are
        /// what it had not acknowledged, each of an outcome that cannot be
        /// known, and none is carried again.
        Fenced,
        /// The C++ client's own: `error`, raised as it is (row 10 for a
        /// refused name).
        Fault,
    };
    Kind kind = Kind::Ready;
    Message message;
    std::vector<Message> messages;
    RetryAttempts attempts;
    /// Refused: the status the server answered.
    std::uint16_t status = 0;
    std::string words;
    CommunicationError error;
};

/// What a lane needs done, and the Input that says it is.
struct Task {
    enum class Kind {
        /// Read the moment and, under `bearer`, the token, and draw a nonce
        /// when `nonce` says so, for a request that needs one of them or
        /// before one is made of what waits, where a request with a deadline
        /// does: Input::Kind::Drawn.
        Draw,
        /// Make the fields that sign the request of `headers` to
        /// `targetUri`, as made at `created` (seconds since the Unix epoch),
        /// with the client's request key: Input::Kind::Signed.
        Sign,
        /// Carry `request` over the port: Input::Kind::Answered.
        Carry,
        /// Wait `wait`: Input::Kind::Woken.
        Wake,
        /// The lane is over: it makes no exchange any more, and no input of it
        /// is awaited.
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
    /// Wake: what the lane waits for.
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
    /// Whether the client signs its requests (`key`), and with each the value
    /// of the freshness step its server gave it last. The key is the shell's.
    bool signs = false;
    /// The keys an answer is verified under, when the binding verifies.
    std::optional<std::vector<Signatures::TrustedKey>> verify;
    /// The host's cryptography, for a body's digest and a signature's
    /// verification; set whenever `signs` or `verify` is.
    StandardHost::CoseCrypto *crypto = nullptr;
    /// How long a poll asks the server to hold it.
    std::chrono::milliseconds hold{25000};
    /// How long an exchange may take beyond the hold it asks for.
    std::chrono::milliseconds exchangeTimeout = kExchangeGrace;
    /// The most bytes of envelopes one exchange carries; a larger envelope is
    /// carried alone.
    std::size_t maxBodyBytes = kDefaultMaxBodyBytes;
    /// The waits of a lane after a failed exchange.
    Backoff backoff;
    /// Whether the client is an instance of an open machine, whose URL names
    /// the pair: it joins before it carries anything.
    bool instance = false;

    // The C++ client's own (docs/adr/0181, D7), each off for the Rust core's
    // behaviour.

    /// Whether a `401` that refused the name is told as row 10, once per run
    /// of refusals.
    bool tellsRefusedName = false;
    /// Whether each request's Authorization is read from what the shell drew
    /// for it (`bearer`): a token the host renews is used at once.
    bool bearer = false;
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

    /// Whether the client is ready: from a `200` it took until an exchange
    /// fails at the transport.
    bool ready() const noexcept {
        return ready_;
    }

    /// The highest mailbox number handed on, which the next request
    /// acknowledges.
    std::uint64_t acknowledged() const noexcept {
        return ack_;
    }

    /// The mailbox incarnation the acknowledgement counts in: the last one a
    /// `200` named, empty before the first.
    const std::string &epoch() const noexcept {
        return epoch_;
    }

    /// How many envelopes wait for a send, those its server left out of what
    /// it took in among them and those of an exchange in flight not.
    std::size_t outboxSize() const noexcept {
        return leftOut_.size() + outbox_.size();
    }

private:
    /// A message waiting for a send, with the attempts made to send it before
    /// the router transmitted it, which it is handed back with, the one send
    /// the client makes again of its own after a refusal of the credential
    /// counted among them (docs/adr/0181, D13).
    struct Pending {
        Message message;
        RetryAttempts attempts;
        /// Its server refused the credential of an exchange that carried it,
        /// and it goes again once under the credential as it stands: a second
        /// refusal is final.
        bool credentialRefused = false;
        /// An exchange of several envelopes carried it in a body its server
        /// found too large: it goes again in an exchange of its own, where a
        /// `413` is final.
        bool alone = false;
        /// Its server left it out of what it took in of an exchange that
        /// carried it, and it goes again after the wait its server asked
        /// (docs/adr/0248, D5).
        bool leftOut = false;
        /// The deadline of the request it is, in milliseconds since the Unix
        /// epoch, past which no exchange carries it
        /// (LinkEvent::Kind::Expired); none for an envelope that has none.
        std::optional<std::uint64_t> deadline = std::nullopt;
    };

    /// An envelope its server did not take in.
    struct LeftOut {
        Pending pending;
        /// How long after its server said so it is carried again.
        std::chrono::milliseconds after{0};
        /// The moment it is carried again, since the Unix epoch, once the lane
        /// read one.
        std::optional<std::chrono::milliseconds> due;
    };

    /// Where a request's acknowledgement stood: the highest number handed on
    /// and the incarnation it counts in, empty before the first `200`.
    struct Mark {
        std::uint64_t ack = 0;
        std::string epoch;
    };

    /// What an instance's request asked of its membership (docs/adr/0113, D4).
    enum class Asked {
        /// Nothing: the client is no instance.
        Nothing,
        /// To be offered an incarnation: a join, which names none and carries
        /// nothing.
        Join,
        /// To be taken in under the incarnation `Sent::under`.
        Under,
    };

    /// What a request was sent with that its answer is read against: its
    /// mark, the generation of the value of the freshness step it signed (0
    /// for none), what of it an answer's signature covers when the client
    /// verifies, what it asked of an instance's membership, and how many
    /// envelopes it carried, whose places its answer names what it left out by.
    struct Sent {
        Mark mark;
        std::uint64_t fresh = 0;
        std::optional<Signatures::Answered> answered;
        Asked asked = Asked::Nothing;
        std::uint64_t under = 0;
        std::size_t carried = 0;
    };

    /// An exchange from the moment its lane began it: what its request
    /// carries, and what the request was sent with.
    struct Exchange {
        std::vector<Pending> carried;
        Sent sent;
    };

    /// What an instance holds of its membership of its server (docs/adr/0113,
    /// D4 and D5; docs/formal/OpenInstances.tla, `cinc`, `cjn` and `slot`).
    struct Membership {
        /// The incarnation its server offered it and it took; none while it
        /// joins.
        std::optional<std::uint64_t> incarnation;
        /// The nonce of the join it waits on, carried again by a join repeated.
        std::optional<std::string> nonce;
        /// What exchanges carried under the incarnation that no `200` it took
        /// covered yet, each once, oldest first.
        std::vector<Message> uncovered;
        /// One past the highest number an exchange carried, 1 before any.
        std::uint64_t next = 1;
    };

    /// Which numbering a response counts in: the client's own; the one its
    /// request was sent in, which the client has left since; or one that is
    /// new, replacing one the client knew or none.
    enum class Numbering { Current, Left, Anew, Replaced };

    /// Where a lane is.
    enum class Phase {
        /// It waits for something to carry, or for the shell to start.
        Idle,
        /// It waits for Input::Kind::Woken.
        Waiting,
        /// It waits for Input::Kind::Woken, for what its server left out, and
        /// for something to carry as an idle lane does.
        Resting,
        /// It waits for Input::Kind::Drawn, by whose moment what is past its
        /// deadline is withdrawn before an exchange is made of what waits.
        Reading,
        /// It waits for Input::Kind::Drawn, which its request needs.
        Drawing,
        /// It waits for Input::Kind::Signed, which its request needs.
        Signing,
        /// It waits for Input::Kind::Answered.
        InFlight,
        /// It makes no exchange any more.
        Stopped,
    };

    struct LaneState {
        Phase phase = Phase::Idle;
        /// The exchanges since the lane's last `200` that ended otherwise,
        /// which its backoff grows by.
        std::uint32_t failures = 0;
        /// The exchange begun, while it is made and in flight.
        Exchange exchange;
        /// Its request, while it is made.
        HttpsRequest request;
    };

    /// What an exchange's outcome asks of the lane that made it.
    struct Then {
        enum class Kind {
            /// Go on at once.
            Continue,
            /// Wait `wait` first.
            Wait,
            /// Make no exchange any more: the client stopped.
            Stop,
        };
        Kind kind = Kind::Continue;
        Https::Wait wait;
    };

    LaneState &state(Lane lane) {
        return lane == Lane::Poll ? poll_ : send_;
    }

    void start(std::vector<Effect> &effects);
    void transmit(Message message, RetryAttempts attempts, std::vector<Effect> &effects);
    void wake(Lane lane, std::vector<Effect> &effects);
    void stop(std::vector<Effect> &effects);
    /// Begin the lane's next exchange: at once, or once the moment is read
    /// where a request with a deadline waits, so that what is past its
    /// deadline is carried by none.
    void begin(Lane lane, std::vector<Effect> &effects);
    /// Whether what waits to be carried has to be judged by the moment first.
    bool readsTheMoment() const;
    /// Withdraw what waits and whose deadline is at or before `moment`: a
    /// request nobody waits for any more, which each exchange until its server
    /// took it in would carry again. The router is told each, and the
    /// low-water mark may pass it.
    void withdrawExpired(std::chrono::milliseconds moment, std::vector<Effect> &effects);
    /// Part what an exchange `carried` by `places`, those of what its server
    /// did not take in, which is kept to be carried again after `after`: the
    /// rest.
    std::vector<Pending> leaveOut(std::vector<Pending> carried, const std::vector<std::size_t> &places,
                                  std::chrono::milliseconds after);
    /// The moment is `moment`: what its server left out goes to the front of
    /// the outbox where its wait is over, in its order.
    void bringBack(std::chrono::milliseconds moment);
    /// The lane has nothing to carry: it rests, until what its server left out
    /// is due if there is any.
    void rest(Lane lane, std::vector<Effect> &effects);
    /// Whether the lane has nothing to do, and goes on as soon as it has.
    bool rests(Lane lane);
    /// Whether an exchange may carry something of what waits.
    bool mayCarry() const;
    /// Whether `pending` may go beside the `carried` envelopes an exchange
    /// carries, where `lowest` is lowestLeftOut(). One its server left out
    /// before always may, or it would wait for itself.
    bool withinTheBound(const Pending &pending, std::size_t carried, std::optional<std::uint64_t> lowest) const;
    /// The lowest number of what its server left out and did not take in since.
    std::optional<std::uint64_t> lowestLeftOut() const;
    /// Make the lane's next exchange, if it has one to make, with `read`, what
    /// was drawn as the moment was read; none when it was not read.
    void make(Lane lane, const std::optional<Drawn> *read, std::vector<Effect> &effects);
    std::vector<Pending> takeOutbox();
    void takeDrawn(Lane lane, std::optional<Drawn> drawn, std::vector<Effect> &effects);
    /// Go on with the request the lane made and what was drawn for it.
    void draw(Lane lane, const std::optional<Drawn> &drawn, std::vector<Effect> &effects);
    void takeSigned(Lane lane, std::optional<std::vector<HttpsHeader>> fields, std::vector<Effect> &effects);
    void takeAnswer(Lane lane, const HttpsExchange &answer, std::vector<Effect> &effects);
    /// Take the lane out of its phase, and the exchange it began out of it.
    Exchange leave(Lane lane);
    /// The exchange of `lane`, taken out of it, ended as `answer`: take it,
    /// and go on as it asks.
    void settle(Lane lane, Exchange exchange, const HttpsExchange &answer, std::vector<Effect> &effects);
    Then takeOutcome(Lane lane, Exchange exchange, const HttpsExchange &answer, std::vector<Effect> &effects);
    /// Hand on the envelopes of a `200` to a request sent with `sent`, in
    /// mailbox order and each once, and move the acknowledgement past them.
    void takeMailbox(const Mark &sent, const HttpsExchange &answer, std::vector<Effect> &effects);
    /// Why `answer` is not one the client may take, by the check of its kind
    /// (Signatures::verifyRefusal when `refusal`, verifyResponse otherwise):
    /// none when the binding does not verify or the answer verifies.
    std::optional<std::string> unverified(const Sent &sent, const HttpsExchange &answer, bool refusal) const;
    /// An answer that did not verify proves nothing of the server: nothing of
    /// it is taken, what the request carried is handed back, and the router
    /// is told once per run of them.
    Then distrust(Lane lane, std::vector<Pending> carried, const std::string &why, std::vector<Effect> &effects);
    /// Take the value of the freshness step `answer` gives, when it gives one
    /// of the profile. Whether it gave one.
    bool takeFresh(const HttpsExchange &answer);
    Then takeRefusal(Lane lane, std::vector<Pending> carried, const Sent &sent, const HttpsExchange &answer,
                     std::vector<Effect> &effects);
    /// RFC 9110 section 15.5.2 (docs/adr/0181, D13): the server refused the
    /// credential. What was carried goes again once, first, after the lane's
    /// backoff, under the credential as it stands then, that send counted as
    /// an attempt; what was refused before, or whose count cannot go on, is
    /// refused for good.
    Then refuseCredential(Lane lane, std::vector<Pending> carried, std::uint16_t status, std::vector<Effect> &effects);
    /// The server answered what was carried with `status`, its final answer
    /// (docs/adr/0181, D13): each told refused, oldest first, with the
    /// attempts it was transmitted with.
    void refuse(std::vector<Pending> carried, std::uint16_t status, std::vector<Effect> &effects);
    /// The low-water mark of an exchange under an incarnation that carries
    /// `carried`, each uncovered from now on (docs/adr/0113, D5).
    std::uint64_t carrying(const std::vector<Pending> &carried);
    /// Whether `sent` names an incarnation the instance holds no more.
    bool left(const Sent &sent) const;
    Then takeOffer(Lane lane, const Sent &sent, const HttpsExchange &answer, std::vector<Effect> &effects);
    Then takeFence(Lane lane, std::vector<Pending> carried, const Sent &sent, const HttpsExchange &answer,
                   std::vector<Effect> &effects);
    /// What no answered exchange took, handed back oldest first, `why` it was
    /// not taken: each told not sent, with the attempts it was transmitted
    /// with.
    void handBack(std::vector<Pending> carried, const std::string &why, std::vector<Effect> &effects);
    /// Put `carried` back at the front of the outbox, in its order.
    void putBack(std::vector<Pending> carried);
    /// The wait the lane's exchanges since its last `200` ask for, this one
    /// the last of them.
    Https::Wait backOff(Lane lane);
    Numbering enter(const Mark &sent, const std::string &epoch);
    std::optional<std::uint64_t> take(const Mark &sent, Numbering numbering, std::uint64_t first, std::uint64_t count);
    void carry(Lane lane, std::vector<Effect> &effects);
    void waitFor(Lane lane, Https::Wait until, std::vector<Effect> &effects);
    void end(Lane lane, std::vector<Effect> &effects);
    void ask(Lane lane, Task task, std::vector<Effect> &effects);
    void tell(LinkEvent event, std::vector<Effect> &effects);

    CoreSettings settings_;
    /// What the router sent and no exchange has carried yet, oldest first.
    std::deque<Pending> outbox_;
    /// What the server left out of what it took in, oldest first, until its
    /// wait is over.
    std::deque<LeftOut> leftOut_;
    /// Where the client stands in its server's mailbox (SCE_MESH.md section
    /// 22.3), which every request acknowledges.
    std::uint64_t ack_ = 0;
    std::string epoch_;
    bool ready_ = false;
    bool stopped_ = false;
    /// Whether the last answer did not verify, so that a run of them is told
    /// once.
    bool unauthenticated_ = false;
    /// Whether the last answer refused the name, so that a run of them is
    /// told once (CoreSettings::tellsRefusedName).
    bool refused_ = false;
    /// What the client knows of the value of the freshness step it signs, and
    /// the value's text; read only by a client that signs.
    FreshStep::Held fresh_;
    std::optional<std::string> freshValue_;
    LaneState poll_;
    LaneState send_;
    /// What the client holds of its membership, when it is an instance.
    std::optional<Membership> membership_;
};

}  // namespace SCE::Mesh::Https
