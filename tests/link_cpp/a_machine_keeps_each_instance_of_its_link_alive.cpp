// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A C++ machine that keeps each instance of its link alive (docs/adr/0233, D4
// to D6), held to what the C11 lane's test of the same document holds
// (backends/c/tests/integration/test_a_machine_keeps_each_instance_of_its_link_alive.c),
// check for check.
//
// link_events_keepalive imports the stream link_events_kept as `kept`, whose
// host accepts instances on two listeners, and the schema of its timer,
// `keepalive.due`, whose field `link` holds a handle of that link. The open of
// an instance arms its timer, sent to the machine itself after a minute with
// the instance's handle; a timer that comes due sends the instance a keepalive
// over the link and arms itself again; a send over an instance the host has
// closed fails the table's check, raises `error.communication` and arms
// nothing. Every request an instance receives is counted by the listener it
// came in on, which the record of each event of the link holds after the
// handle: under the drive the machine reads it of its table, and a post reads
// it of the listening word of the instance's entry, so a post of an instance
// whose entry was opened for another since is answered SCE_LINK_POST_STALE and
// posts nothing. A failed send asks the host to close its instance at once,
// and a request of message id 3 asks it to close every instance
// (`<sce:link-close>`): the dialer the host registers is handed
// SCE_LINK_DIALER_ASK, and the host's close completes the ask, its `closed`
// carrying the machine's reason.
//
// The host here accepts the instances, registers a sender of the link that
// records the handle each send names and refuses each send while it is told
// to, and a dialer that records each ask, hands the link one frame at a time
// (`LinkEventsKept::deliver`), and moves the machine's clock.
//
// Standard headers alone, besides what the generation wrote and the headers it
// includes (docs/adr/0233, D1 and D2): it is compiled by the toolchain gates of
// D3 as it is here.

#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <memory>
#include <optional>

#include "common/SceClock.h"
#include "link_events_keepalive_sm.h"
#include "link_events_kept.h"

namespace {

namespace G = ::SCE::Generated;
using Machine = G::link_events_keepalive::link_events_keepalive;
using Listener = G::link_events_keepalive::LinkEventsKeepaliveKeptListenerEnum;
using Kept = G::LinkEventsKept::LinkEventsKept;
using Received = G::LinkEventsKept::Received;
using Refusal = G::LinkEventsKept::Refusal;
using Sent = G::LinkEventsKept::Sent;
using SendResult = G::LinkEventsKept::SendResult;
using Frame = G::LinkEventsFrame::LinkEventsFrame;

int failures = 0;

void check(bool held, const char *what, int line) {
    if (!held) {
        ++failures;
        std::fprintf(stderr, "FAIL %s:%d %s\n", __FILE__, line, what);
    }
}

#define CHECK(cond, what) check((cond), (what), __LINE__)

// The facts of an instance of the stream the host accepts.
const sce_link_opened_t STREAM = {64u, 60u, true, true};

// The minute a timer waits, in milliseconds.
constexpr std::uint64_t MINUTE_MS = 60000u;

// A frame of message id 2 and a length of none, the framer's three bytes: a
// request, as every frame the link receives is.
const std::uint8_t REQUEST[] = {2u, 0u, 0u};

// A frame of message id 3: the request that asks every instance closed.
const std::uint8_t SHUTDOWN[] = {3u, 0u, 0u};

// The reports of the seam of sce/contract.h that a transition took no handle
// of an open.
unsigned unclaimed = 0u;

// The handles each send over the link named, in order.
constexpr unsigned SENT_CAP = 16u;

struct SentRecord {
    sce_slot_index_t handles[SENT_CAP];
    unsigned count;
};

SentRecord sent;

// The sender refuses each send while this says so, as a driver under
// backpressure does.
bool refusing = false;

SendResult sendKept(void *userData, sce_slot_index_t instance, const Sent &value) {
    (void)userData;
    (void)value;
    if (sent.count < SENT_CAP) {
        sent.handles[sent.count] = instance;
    }
    ++sent.count;
    SendResult result{};
    result.codecStatus = std::nullopt;
    result.linkStatus = refusing ? SCE_FORGE_LINK_ERR_BACKPRESSURE : SCE_FORGE_LINK_OK;
    return result;
}

// Each ask the dialer of the link was handed, in order, and every other event
// it was handed, counted.
constexpr unsigned TOLD_CAP = 8u;

struct ToldRecord {
    sce_slot_index_t handles[TOLD_CAP];
    sce_link_close_reason_t reasons[TOLD_CAP];
    unsigned asks;
    unsigned other;
};

ToldRecord told;

void dialKept(void *userData, const sce_link_dialer_event_t *event) {
    (void)userData;
    if (event->kind != SCE_LINK_DIALER_ASK) {
        ++told.other;
        return;
    }
    if (told.asks < TOLD_CAP) {
        told.handles[told.asks] = event->handle;
        told.reasons[told.asks] = event->reason;
    }
    ++told.asks;
}

// Whether the ask at `at` named `handle` for `reason`.
bool asked(unsigned at, sce_slot_index_t handle, sce_link_close_reason_t reason) {
    return at < told.asks && at < TOLD_CAP && sce_slot_index_equal(told.handles[at], handle) &&
           told.reasons[at] == reason;
}

// Whether the sends since the last asking named `first`, then `second` where
// it is not none, and no other; the record is emptied.
bool sentTo(sce_slot_index_t first, sce_slot_index_t second) {
    const bool two = !sce_slot_index_equal(second, sce_slot_index_none());
    const bool named = sent.count == (two ? 2u : 1u) && sce_slot_index_equal(sent.handles[0], first) &&
                       (!two || sce_slot_index_equal(sent.handles[1], second));
    sent.count = 0u;
    return named;
}

// The machine on a manual clock, started, with a sender of its link.
std::unique_ptr<Machine> started() {
    unclaimed = 0u;
    sent = SentRecord{};
    told = ToldRecord{};
    refusing = false;
    auto sm = std::make_unique<Machine>();
    sm->setClock(std::make_shared<::SCE::ManualClock>(0u));
    CHECK(!sm->initialize().has_value(), "the machine starts");
    sm->registerLinkSenderKept(sendKept, nullptr);
    sm->tick();
    return sm;
}

// The machine as `started` makes it, with a dialer of its link that records
// each ask.
std::unique_ptr<Machine> startedWithDialer() {
    auto sm = started();
    sm->registerLinkDialerKept(dialKept, nullptr);
    return sm;
}

// The host accepts an instance on `listener`, and the machine takes its handle.
sce_slot_index_t accept(Machine &sm, Listener listener) {
    sce_slot_index_t handle = sce_slot_index_none();
    CHECK(sm.openLinkKept(STREAM, listener, &handle) == SCE_LINK_OPENED, "the table of four takes the instance");
    sm.tick();
    return handle;
}

// What an instance's rows were handed to: the machine and the handle of the
// instance, and what the machine answered each event.
struct Heard {
    Machine *sm;
    sce_slot_index_t instance;
    unsigned processed;
    unsigned unprocessed;
    unsigned taken;
    unsigned stale;
    unsigned other;
};

Heard hearing(Machine &sm, sce_slot_index_t instance) {
    Heard heard{};
    heard.sm = &sm;
    heard.instance = instance;
    return heard;
}

// How the link hands a request to the machine: under the drive, processed
// within the call, or off it, posted with its record.
enum class Hand { Receive, Post };

// The link hands one frame of `instance` to the machine `how`; what was answered.
Heard oneFrame(Machine &sm, sce_slot_index_t instance, Hand how, const std::uint8_t *frame, std::size_t len) {
    Heard heard = hearing(sm, instance);
    const std::size_t raised = Kept::deliver(
        frame, len,
        [&heard, how](const Received &received, const Frame &header) {
            if (how == Hand::Receive) {
                if (heard.sm->receiveKept(heard.instance, received, header)) {
                    ++heard.processed;
                } else {
                    ++heard.unprocessed;
                }
                return;
            }
            switch (heard.sm->postKept(heard.instance, received, header)) {
            case SCE_LINK_POST_TAKEN:
                ++heard.taken;
                break;
            case SCE_LINK_POST_STALE:
                ++heard.stale;
                break;
            default:
                ++heard.other;
                break;
            }
        },
        [](const Refusal &refusal) {
            (void)refusal;
            CHECK(false, "every frame here holds a request");
        });
    CHECK(raised == 1u, "the frame raises one request");
    return heard;
}

Heard oneRequest(Machine &sm, sce_slot_index_t instance, Hand how) {
    return oneFrame(sm, instance, how, REQUEST, sizeof REQUEST);
}

// The link hands the request that asks every instance closed, of `instance`,
// to the machine under the drive.
void shutDown(Machine &sm, sce_slot_index_t instance) {
    const Heard heard = oneFrame(sm, instance, Hand::Receive, SHUTDOWN, sizeof SHUTDOWN);
    CHECK(heard.processed == 1u, "the request is processed in the call");
}

// The requests the machine counted on each listener.
bool requestsAre(const Machine &sm, std::uint32_t primary, std::uint32_t secondary) {
    return sm.primary_requests() == primary && sm.secondary_requests() == secondary;
}

// The timer an open arms comes due a minute later with the handle of the
// instance it was armed for, and its send over the link names that instance;
// each arms itself again. Red if the timer's data does not carry the handle
// it was sent with, or the send over the link reads another.
void eachTimerSendsItsOwnInstanceAKeepaliveEveryMinute() {
    auto sm = started();
    const sce_slot_index_t primary = accept(*sm, Listener::Primary);
    const sce_slot_index_t secondary = accept(*sm, Listener::Secondary);
    CHECK(!sce_slot_index_equal(primary, secondary), "two instances");
    CHECK(unclaimed == 0u, "a transition took the handle of each open");

    sm->advanceTimeMs(MINUTE_MS - 1u);
    CHECK(sent.count == 0u, "no timer is due before its minute");
    sm->advanceTimeMs(1u);
    CHECK(sentTo(primary, secondary), "each timer named its own instance");
    sm->advanceTimeMs(MINUTE_MS);
    CHECK(sentTo(primary, secondary), "and armed itself again");
    CHECK(sm->pings() == 4u, "four keepalives");
    CHECK(sm->failed() == 0u, "none failed");
}

// A timer of an instance the host has closed carries a handle the table no
// longer holds: its send fails the table's check without reaching the sender,
// raises `error.communication` and ends its block, so the timer is not armed
// again, and the other instance's timer goes on. Red if a send over a stale
// handle reaches the sender or its failure lets the block go on.
void theTimerOfAClosedInstanceFailsItsSendAndIsNotArmedAgain() {
    auto sm = started();
    const sce_slot_index_t primary = accept(*sm, Listener::Primary);
    const sce_slot_index_t secondary = accept(*sm, Listener::Secondary);
    CHECK(sm->closeLinkKept(primary, SCE_LINK_HOST_PEER), "the host closes the first");
    sm->tick();

    sm->advanceTimeMs(MINUTE_MS);
    CHECK(sentTo(secondary, sce_slot_index_none()), "the stale handle reached no sender");
    CHECK(sm->failed() == 1u, "its send failed");
    CHECK(sm->closes() == 1u, "the close was told");
    sm->advanceTimeMs(MINUTE_MS);
    CHECK(sentTo(secondary, sce_slot_index_none()), "the closed instance's timer was not armed again");
    CHECK(sm->pings() == 2u && sm->failed() == 1u, "the other went on alone");
}

// The record of each request holds the listener its instance came in on, under
// the drive and off it, so the machine counts the requests of each listener
// apart. Red if the drive or the post writes the listener of another instance
// or none, or the record drops the listener.
void eachRequestIsCountedByTheListenerItsInstanceCameInOn() {
    auto sm = started();
    const sce_slot_index_t primary = accept(*sm, Listener::Primary);
    const sce_slot_index_t secondary = accept(*sm, Listener::Secondary);

    Heard heard = oneRequest(*sm, secondary, Hand::Receive);
    CHECK(heard.processed == 1u, "the secondary's request is processed in the call");
    CHECK(requestsAre(*sm, 0u, 1u), "on the secondary listener");
    heard = oneRequest(*sm, primary, Hand::Receive);
    CHECK(heard.processed == 1u, "the primary's request is processed in the call");
    CHECK(requestsAre(*sm, 1u, 1u), "on the primary listener");

    heard = oneRequest(*sm, primary, Hand::Post);
    CHECK(heard.taken == 1u, "the inbox takes the primary's post");
    heard = oneRequest(*sm, primary, Hand::Post);
    CHECK(heard.taken == 1u, "and another");
    heard = oneRequest(*sm, secondary, Hand::Post);
    CHECK(heard.taken == 1u, "and the secondary's");
    CHECK(requestsAre(*sm, 1u, 1u), "nothing is taken before the step");
    sm->tick();
    CHECK(requestsAre(*sm, 3u, 2u), "the step took each on the listener its instance came in on");
    CHECK(sm->discardedExternalEvents() == 0u, "a transition took each request");
}

// A post of an instance whose entry was opened for another since names an
// instance the listening word no longer names: it is answered stale and posts
// nothing, and the drive discards it, while the instance opened in the entry
// after it is heard on the listener it came in on. Red if the post reads the
// word of the entry without its generation, or posts the stale instance's
// request with the listener of the instance after it.
void aRequestOfAClosedInstanceIsStaleAndCountedOnNoListener() {
    auto sm = started();
    const sce_slot_index_t first = accept(*sm, Listener::Primary);
    CHECK(sm->closeLinkKept(first, SCE_LINK_HOST_HOST), "the host closes it");
    sm->tick();
    const sce_slot_index_t second = accept(*sm, Listener::Secondary);
    CHECK(second.slot == first.slot && second.generation != first.generation, "the entry is taken again");

    Heard heard = oneRequest(*sm, first, Hand::Post);
    CHECK(heard.stale == 1u && heard.taken == 0u && heard.other == 0u, "the closed instance's post is stale");
    heard = oneRequest(*sm, first, Hand::Receive);
    CHECK(heard.unprocessed == 1u && heard.processed == 0u, "and the drive discards it");
    heard = oneRequest(*sm, second, Hand::Post);
    CHECK(heard.taken == 1u, "the instance after it is posted");
    sm->tick();
    CHECK(requestsAre(*sm, 0u, 1u), "on its own listener alone");
    CHECK(sm->refusedInboxPosts() == 0u, "the stale post is no refusal of the inbox");
}

// A send the link refuses raises `error.communication`, and the machine asks
// its host to close the instance it failed on at once: the dialer is handed
// the ask with the handle and `discarded`, and the host's close completes it,
// its `closed` carrying `discarded` whatever the host's cause. Red if the
// close is not lowered, the dialer is not handed the ask, or the host's close
// carries its own cause.
void aFailedSendAsksItsInstanceClosedAtOnceAndTheHostCompletesIt() {
    auto sm = startedWithDialer();
    const sce_slot_index_t primary = accept(*sm, Listener::Primary);
    CHECK(told.asks == 0u, "an accept asks nothing");
    refusing = true;

    sm->advanceTimeMs(MINUTE_MS);
    CHECK(sentTo(primary, sce_slot_index_none()), "the send reached the sender");
    CHECK(sm->failed() == 1u, "and failed");
    CHECK(told.asks == 1u && asked(0u, primary, SCE_LINK_CLOSE_DISCARDED), "the instance is asked closed at once");

    CHECK(sm->closeLinkKept(primary, SCE_LINK_HOST_HOST), "the host closes it");
    sm->tick();
    CHECK(sm->discarded_closes() == 1u && sm->asked_closes() == 0u, "the close carries discarded");
    CHECK(sm->closes() == 1u, "one close");

    refusing = false;
    sm->advanceTimeMs(MINUTE_MS);
    CHECK(sent.count == 0u, "the failed timer was not armed again");
}

// The request of message id 3 asks every instance the machine holds closed.
// From the ask on, a send over an asked instance fails the table's check
// without reaching the sender, and the close its failure asks finds the
// instance asked already. The host's closes complete the asks with `asked`.
// Red if a close of every instance skips one, a send over an asked instance
// reaches the sender, or an instance is asked twice.
void aRequestAsksEveryInstanceClosedAndASendOverOneIsRefused() {
    auto sm = startedWithDialer();
    const sce_slot_index_t primary = accept(*sm, Listener::Primary);
    const sce_slot_index_t secondary = accept(*sm, Listener::Secondary);

    shutDown(*sm, primary);
    CHECK(sm->shutdowns() == 1u, "the request shuts down");
    CHECK(told.asks == 2u && asked(0u, primary, SCE_LINK_CLOSE_ASKED) && asked(1u, secondary, SCE_LINK_CLOSE_ASKED),
          "each instance is asked closed, in the order of its slot");
    CHECK(requestsAre(*sm, 0u, 0u), "the request that shuts down is counted on no listener");

    sm->advanceTimeMs(MINUTE_MS);
    CHECK(sent.count == 0u, "a send over an asked instance reached no sender");
    CHECK(sm->failed() == 2u, "both sends failed");
    CHECK(told.asks == 2u, "no instance is asked twice");

    CHECK(sm->closeLinkKept(primary, SCE_LINK_HOST_PEER), "the host closes the first");
    CHECK(sm->closeLinkKept(secondary, SCE_LINK_HOST_HOST), "and the second");
    sm->tick();
    CHECK(sm->asked_closes() == 2u && sm->discarded_closes() == 0u, "each close carries asked");
    CHECK(sm->closes() == 2u, "two closes");
}

// A close of a link no host serves a dialer for asks nothing and ends its
// block: the instance stays usable, so its timer's send goes on. Red if the
// table marks an instance asked with no dialer to hand the ask to.
void aCloseNoHostServesADialerForAsksNothing() {
    auto sm = started();
    const sce_slot_index_t primary = accept(*sm, Listener::Primary);

    shutDown(*sm, primary);
    CHECK(sm->shutdowns() == 1u, "the request shuts down");

    sm->advanceTimeMs(MINUTE_MS);
    CHECK(sentTo(primary, sce_slot_index_none()), "the instance was not asked closed");
    CHECK(sm->failed() == 0u, "nothing failed");
}

}  // namespace

// The seam of sce/contract.h, which the deployment defines (docs/adr/0233,
// D1): the reports that no transition took the handle of an open, counted.
extern "C" void _sce_contract_violation(sce_contract_report_t report, std::size_t index) {
    (void)index;
    if (report == SCE_CONTRACT_LINK_UNCLAIMED) {
        ++unclaimed;
    }
}

int main() {
    eachTimerSendsItsOwnInstanceAKeepaliveEveryMinute();
    theTimerOfAClosedInstanceFailsItsSendAndIsNotArmedAgain();
    eachRequestIsCountedByTheListenerItsInstanceCameInOn();
    aRequestOfAClosedInstanceIsStaleAndCountedOnNoListener();
    aFailedSendAsksItsInstanceClosedAtOnceAndTheHostCompletesIt();
    aRequestAsksEveryInstanceClosedAndASendOverOneIsRefused();
    aCloseNoHostServesADialerForAsksNothing();
    if (failures != 0) {
        std::fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    std::printf("a C++ machine keeps each instance of its link alive: every check passed\n");
    return 0;
}
