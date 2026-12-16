// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A C++ machine that receives rows carrying values of their own (docs/adr/0233,
// D5 and D8), held to what the C11 lane's test of the same document holds
// (backends/c/tests/integration/test_a_machine_receives_the_rows_of_its_links.c,
// its link_events_sessions cases).
//
// link_events_sessions imports the link link_events_session as `session`, a
// datagram link behind the three bytes of link_events_frame: a frame of message
// id 0x01 or 0x11 carries a greeting, narrow or wide by its id, whose version is
// present in a wide one alone; one of message id 0x03 a list of items, each of
// which is an event; and every frame raises session.frame with the framer's own
// value. A guard reads a greeting's optional version and an item's header, and
// the content reads the value's fields and the handle. The host opens an
// instance and hands the link whole frames, under the drive and posted; an
// event of an instance the table no longer holds is discarded where the machine
// takes it.
//
// Standard headers alone, besides what the generation wrote and the headers it
// includes (docs/adr/0233, D1 and D2): it is compiled by the toolchain gates of
// D3 as it is here.

#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <memory>

#include "common/SceClock.h"
#include "link_events_session.h"
#include "link_events_sessions_sm.h"

namespace {

namespace G = ::SCE::Generated;
using Machine = G::link_events_sessions::link_events_sessions;
using Session = G::LinkEventsSession::LinkEventsSession;
using Received = G::LinkEventsSession::Received;
using Refusal = G::LinkEventsSession::Refusal;
using Header = G::LinkEventsFrame::LinkEventsFrame;

int failures = 0;

void check(bool held, const char *what, int line) {
    if (!held) {
        ++failures;
        std::fprintf(stderr, "FAIL %s:%d %s\n", __FILE__, line, what);
    }
}

#define CHECK(cond, what) check((cond), (what), __LINE__)

// The facts of an instance of the link as its host opens it: a datagram link.
const sce_link_opened_t DATAGRAM = {64u, 60u, false, false};

// A narrow greeting, a wide one and a list of two items.
const std::uint8_t NARROW[] = {0x01u, 0x01u, 0x00u, 0x2Au};
const std::uint8_t WIDE[] = {0x11u, 0x03u, 0x00u, 0x2Bu, 0x34u, 0x12u};
const std::uint8_t ITEMS[] = {0x03u, 0x05u, 0x00u, 0x02u, 0x01u, 0x00u, 0x02u, 0x00u};

// What the machine keeps of what it heard, as its outputs say it.
struct Kept {
    std::uint32_t greetings;
    std::uint8_t greeter;
    std::uint32_t wide;
    std::uint16_t version;
    std::uint32_t items;
    std::uint16_t lastSeq;
    std::uint32_t frames;
    std::uint8_t lastMsg;
};

bool keeps(const Machine &sm, const Kept &want) {
    return sm.greetings() == want.greetings && sm.greeter() == want.greeter && sm.wide() == want.wide &&
           sm.version() == want.version && sm.items() == want.items && sm.last_seq() == want.lastSeq &&
           sm.frames() == want.frames && sm.last_msg() == want.lastMsg;
}

// A machine that heard nothing.
const Kept NOTHING = {0u, 0u, 0u, 0u, 0u, 0u, 0u, 0u};

// What the machine hears of the three frames: two greetings, the wide one with
// its version, two items each behind a header of message id 3, and every
// frame.
const Kept THREE_FRAMES = {2u, 0x2Bu, 1u, 0x1234u, 2u, 2u, 3u, 0x03u};

// A narrow greeting and its frame.
const Kept ONE_GREETING = {1u, 0x2Au, 0u, 0u, 0u, 0u, 1u, 0x01u};

// The machine on a manual clock, started, with the handle of an instance of
// the link it imports, which its host opened, in `instance`.
std::unique_ptr<Machine> sessionsWithAnInstance(sce_slot_index_t &instance) {
    auto sm = std::make_unique<Machine>();
    sm->setClock(std::make_shared<::SCE::ManualClock>(0u));
    CHECK(!sm->initialize().has_value(), "the machine starts");
    sm->tick();
    instance = sce_slot_index_none();
    CHECK(sm->openLinkSession(DATAGRAM, &instance) == SCE_LINK_OPENED, "the table holds a first instance");
    sm->tick();
    return sm;
}

// What the rows of the link were handed to, and what the machine answered.
struct Hearing {
    Machine *sm;
    sce_slot_index_t instance;
    unsigned processed;
    unsigned unprocessed;
    unsigned taken;
    unsigned other;
    unsigned refused;
    bool firstSeen;
    std::uint32_t greetingsAfterFirst;
};

Hearing hearingOf(Machine &sm, sce_slot_index_t instance) {
    Hearing hearing{};
    hearing.sm = &sm;
    hearing.instance = instance;
    return hearing;
}

// How the link hands a row to the machine: under the drive, processed within
// the call, or off it, posted with its record.
enum class Hand { Receive, Post };

// The function the link hands each row's event to, `how` says.
auto handing(Hearing &hearing, Hand how) {
    return [&hearing, how](const Received &received, const Header &header) {
        if (how == Hand::Receive) {
            if (hearing.sm->receiveSession(hearing.instance, received, header)) {
                ++hearing.processed;
            } else {
                ++hearing.unprocessed;
            }
            if (!hearing.firstSeen) {
                hearing.firstSeen = true;
                hearing.greetingsAfterFirst = hearing.sm->greetings();
            }
            return;
        }
        if (hearing.sm->postSession(hearing.instance, received, header) == SCE_LINK_POST_TAKEN) {
            ++hearing.taken;
        } else {
            ++hearing.other;
        }
    };
}

// The function the link hands each refusal to.
auto refusing(Hearing &hearing) {
    return [&hearing](const Refusal &refusal) {
        (void)refusal;
        ++hearing.refused;
    };
}

// Hand the link `frame`, each event of it to the machine as `how` says; how
// many events the link raised.
template <std::size_t N> std::size_t hand(const std::uint8_t (&frame)[N], Hearing &hearing, Hand how) {
    return Session::deliver(frame, N, handing(hearing, how), refusing(hearing));
}

// Hand the link the three frames; how many events it raised.
std::size_t threeFrames(Hearing &hearing, Hand how) {
    std::size_t raised = 0u;
    raised += hand(NARROW, hearing, how);
    raised += hand(WIDE, hearing, how);
    raised += hand(ITEMS, hearing, how);
    return raised;
}

// Under the drive, each event a row raises is processed within the link's
// call, its record made of the row's value: a guard reads a greeting's
// optional version and an item's header, and the content reads the value's
// fields and the handle. Red if a greeting's version is read where it is
// absent, an item's record carries another header than its frame's, or an
// event is processed after the link hands on the next.
void aMachineUnderTheDriveProcessesEachRowsEventInTheLinksCall() {
    sce_slot_index_t instance;
    auto sm = sessionsWithAnInstance(instance);
    Hearing hearing = hearingOf(*sm, instance);

    CHECK(threeFrames(hearing, Hand::Receive) == 7u, "two greetings, two items, and the frame of each of the three");
    CHECK(hearing.processed == 7u && hearing.unprocessed == 0u, "the machine processed each");
    CHECK(hearing.refused == 0u, "every frame holds a row");
    CHECK(hearing.greetingsAfterFirst == 1u, "the first event was processed before the link handed on the next");
    CHECK(keeps(*sm, THREE_FRAMES), "what the machine keeps of the three frames");
    CHECK(sm->discardedExternalEvents() == 0u, "a transition took each event");
}

// Off the drive, each event is posted with its record into the machine's
// inbox, and the machine takes them at its next step, in the order the link
// raised them. Red if a post keeps a view of the link's value, which is gone
// when the link's call returns, or the inbox takes them in another order.
void aMachineOffTheDriveTakesEachPostedRowsEventAtItsNextStep() {
    sce_slot_index_t instance;
    auto sm = sessionsWithAnInstance(instance);
    Hearing hearing = hearingOf(*sm, instance);

    CHECK(threeFrames(hearing, Hand::Post) == 7u, "the link raised seven events");
    CHECK(hearing.taken == 7u && hearing.other == 0u, "the inbox took each");
    CHECK(keeps(*sm, NOTHING), "nothing is taken before the step");

    sm->tick();
    CHECK(keeps(*sm, THREE_FRAMES), "the step took the seven, in the order they were raised");
    CHECK(sm->refusedInboxPosts() == 0u, "the inbox refused none");
    CHECK(sm->discardedExternalEvents() == 0u, "a transition took each event");
}

// An event of an instance the table no longer holds is discarded where the
// machine takes it, posted before the close or handed on after it, and an
// instance opened again in the freed entry is a new one, whose events are
// taken. Red if the engine admits an event without asking the table, or the
// table hands the freed entry out at the generation it had.
void anEventOfAnInstanceTheTableNoLongerHoldsIsDiscarded() {
    sce_slot_index_t instance;
    sce_slot_index_t again = sce_slot_index_none();
    auto sm = sessionsWithAnInstance(instance);
    Hearing hearing = hearingOf(*sm, instance);

    // A narrow greeting and its frame, posted, then the instance closed.
    CHECK(hand(NARROW, hearing, Hand::Post) == 2u, "a greeting and its frame");
    CHECK(hearing.taken == 2u, "the inbox took both");
    CHECK(sm->closeLinkSession(instance, SCE_LINK_HOST_PEER), "the host closes the instance");
    sm->tick();
    CHECK(keeps(*sm, NOTHING), "the posted greeting and frame are discarded");
    CHECK(sm->discardedExternalEvents() == 2u, "and counted");

    // Under the drive, after the close.
    CHECK(hand(NARROW, hearing, Hand::Receive) == 2u, "a greeting and its frame");
    CHECK(keeps(*sm, NOTHING), "an event handed on after the close is discarded too");
    CHECK(sm->discardedExternalEvents() == 4u, "and counted");

    // The entry opened again names a new instance.
    CHECK(sm->openLinkSession(DATAGRAM, &again) == SCE_LINK_OPENED, "the freed entry holds a new instance");
    CHECK(again.slot == instance.slot && again.generation != instance.generation, "the stale handle names no instance");
    sm->tick();
    hearing = hearingOf(*sm, again);
    CHECK(hand(NARROW, hearing, Hand::Receive) == 2u, "a greeting and its frame");
    CHECK(keeps(*sm, ONE_GREETING), "the events of the new instance are taken");
    CHECK(sm->discardedExternalEvents() == 4u, "and none of them discarded");
}

}  // namespace

// The seam of sce/contract.h, which the deployment defines (docs/adr/0233,
// D1): this machine claims no handle event, so a report is a failure.
extern "C" void _sce_contract_violation(sce_contract_report_t report, std::size_t index) {
    (void)index;
    std::fprintf(stderr, "FAIL contract report %d\n", static_cast<int>(report));
    ++failures;
}

int main() {
    aMachineUnderTheDriveProcessesEachRowsEventInTheLinksCall();
    aMachineOffTheDriveTakesEachPostedRowsEventAtItsNextStep();
    anEventOfAnInstanceTheTableNoLongerHoldsIsDiscarded();
    if (failures != 0) {
        std::fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    std::printf("a C++ machine receives the rows of its links: every check passed\n");
    return 0;
}
