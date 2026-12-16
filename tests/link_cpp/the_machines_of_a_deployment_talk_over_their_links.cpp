// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A deployment of two C++ machines joined by `<send>` (docs/adr/0233, D9
// step 4): two nodes of one program, each running link_events_talker, talk to
// each other over the link both import, link_events_talked, as the machine
// that talks to itself does over a wire that brings its own frames back
// (tests/link_cpp/a_machine_talks_to_itself_over_a_loopback_link.cpp).
//
// Each node is a machine of its own, with its own table of instances, its own
// sender and its own receive pool, two slots of 64 bytes over storage the node
// holds. Its host opens two instances: the first, which the machine keeps as
// its mouth and sends every turn over, stands on the wire to the other node;
// the second, which the host pumps, reads the wire from it. So a frame one
// machine sends with `<send type="sce:link">` is a row of the other machine's link,
// and nothing else joins them.
//
// The first node begins with a turn of three left; each machine answers each
// turn it hears with one fewer, until the turn with none left, which quiets
// the first node. The turns alternate between the nodes: the second hears
// three and one and answers two and none, the first hears two and none.
//
//   - off the drive: each pump posts the events of the frames the other node
//     sent, and the node takes them at its next step, where it answers;
//   - under the drive: each pump hands each event on to be processed within
//     its call, and the answer is on the wire to the other node before the
//     pump returns.
//
// Standard headers alone, besides what the generation wrote and the headers it
// includes (docs/adr/0233, D1 and D2): it is compiled by the toolchain gates of
// D3 as it is here.

#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <memory>
#include <optional>

#include "common/SceClock.h"
#include "link_events_rx_pool_over.h"
#include "link_events_talked.h"
#include "link_events_talker_sm.h"

namespace {

namespace G = ::SCE::Generated;
using Machine = G::link_events_talker::link_events_talker;
using Talked = G::LinkEventsTalked::LinkEventsTalked;
using Received = G::LinkEventsTalked::Received;
using Refusal = G::LinkEventsTalked::Refusal;
using Sent = G::LinkEventsTalked::Sent;
using SendResult = G::LinkEventsTalked::SendResult;
using Header = G::LinkEventsFrame::LinkEventsFrame;

int failures = 0;

void check(bool held, const char *what, int line) {
    if (!held) {
        ++failures;
        std::fprintf(stderr, "FAIL %s:%d %s\n", __FILE__, line, what);
    }
}

#define CHECK(cond, what) check((cond), (what), __LINE__)

// The facts of an instance as its host opens it: a datagram link.
const sce_link_opened_t DATAGRAM = {64u, 60u, false, false};

// A wire one way between the nodes: the frames waiting to be read at its far
// end, and every frame it carried, in order.
constexpr std::size_t WIRE_FRAMES = 8u;
constexpr std::size_t WIRE_BYTES = 8u;

struct Frame {
    std::uint8_t bytes[WIRE_BYTES];
    std::size_t len;
};

struct Wire {
    Frame waiting[WIRE_FRAMES];
    std::size_t head;
    std::size_t tail;
    Frame carried[WIRE_FRAMES];
    std::size_t carriedCount;
};

// What a node's host holds of an instance of `talked`: the wire it reads from,
// the wire it sends onto, the link, and whether the host is inside a pump of
// it.
struct Instance {
    Wire *hears;
    Wire *speaks;
    std::optional<Talked> link;
    bool pumping;
};

// It hands out no piece of its own: the link is pumped over its receive pool,
// which asks for each datagram by `endFill`.
bool endRx(void *self, sce_forge_link_rx_frame_t *out) {
    (void)self;
    (void)out;
    return false;
}

// The next datagram waiting on the wire the instance reads from, written whole
// where the pump tells it, and answered by its own length.
bool endFill(void *self, std::uint8_t *room, std::size_t roomLen, std::size_t *len) {
    Wire *wire = static_cast<Instance *>(self)->hears;
    if (wire == nullptr || wire->head == wire->tail) {
        return false;
    }
    const Frame &datagram = wire->waiting[wire->head % WIRE_FRAMES];
    ++wire->head;
    std::memcpy(room, datagram.bytes, datagram.len < roomLen ? datagram.len : roomLen);
    *len = datagram.len;
    return true;
}

// Sends the frame onto the wire the instance speaks on.
sce_forge_link_status_t endTx(void *self, sce_forge_link_tx_frame_t frame) {
    Wire *wire = static_cast<Instance *>(self)->speaks;
    if (wire == nullptr || frame.len > WIRE_BYTES || wire->carriedCount >= WIRE_FRAMES) {
        return SCE_FORGE_LINK_ERR_DRIVER;
    }
    Frame sent{};
    std::memcpy(sent.bytes, frame.data, frame.len);
    sent.len = frame.len;
    wire->carried[wire->carriedCount] = sent;
    ++wire->carriedCount;
    wire->waiting[wire->tail % WIRE_FRAMES] = sent;
    ++wire->tail;
    return SCE_FORGE_LINK_OK;
}

void endPoll(void *self, std::uint32_t deadlineUs) {
    (void)self;
    (void)deadlineUs;
}

const sce_forge_link_ops_t END_OPS = {endRx, endTx, endPoll};

// The turns of the conversation, in the order they are sent: three left, and
// each answer with one fewer, each the framer's message id 7 and length of one
// byte and, behind them, the count.
constexpr std::size_t TURN_BYTES = 4u;
const std::uint8_t TURN[4][TURN_BYTES] = {{7u, 1u, 0u, 3u}, {7u, 1u, 0u, 2u}, {7u, 1u, 0u, 1u}, {7u, 1u, 0u, 0u}};

// Whether `wire` carried the turns `first` and `second` of the conversation,
// and nothing else.
bool carried(const Wire &wire, std::size_t first, std::size_t second) {
    return wire.carriedCount == 2u && wire.carried[0].len == TURN_BYTES &&
           std::memcmp(wire.carried[0].bytes, TURN[first], TURN_BYTES) == 0 && wire.carried[1].len == TURN_BYTES &&
           std::memcmp(wire.carried[1].bytes, TURN[second], TURN_BYTES) == 0;
}

// The two slots of 64 bytes a node's receive pool lends.
constexpr std::size_t SLOTS = 2u;
constexpr std::size_t SLOT_LEN = 64u;
constexpr std::size_t MOUTH = 0u;
constexpr std::size_t EAR = 1u;

// One node of the deployment: its machine, the instances its host stands at
// the slots of the machine's table, the receive pool they receive into, and
// the handle of the instance the host pumps.
struct Node {
    std::unique_ptr<Machine> sm;
    Instance instances[2];
    alignas(32) std::uint8_t arena[SLOTS * SLOT_LEN];
    link_events_rx_pool_over_t pool;
    sce_slot_index_t ear;
};

// The sender of `talked` a node's host registers: the instance a handle names
// is the one the node holds at the handle's slot, and a send over an instance
// the host is inside a pump of is answered as backpressure.
SendResult sendTalked(void *userData, sce_slot_index_t instance, const Sent &sent) {
    Instance *held = static_cast<Instance *>(userData);
    SendResult result{};
    if (instance.slot >= 2u || !held[instance.slot].link.has_value()) {
        result.linkStatus = SCE_FORGE_LINK_ERR_DRIVER;
        return result;
    }
    if (held[instance.slot].pumping) {
        result.linkStatus = SCE_FORGE_LINK_ERR_BACKPRESSURE;
        return result;
    }
    return held[instance.slot].link->send(sent);
}

// The instance at `slot` of `node` reads from `hears` and sends onto `speaks`.
void stand(Node &node, std::size_t slot, Wire *hears, Wire *speaks) {
    Instance &instance = node.instances[slot];
    instance.hears = hears;
    instance.speaks = speaks;
    instance.pumping = false;
    sce_forge_link_t driver;
    driver.ops = &END_OPS;
    driver.self = &instance;
    instance.link.emplace(driver);
}

// The host opens an instance of `talked`, and the machine takes its event.
sce_slot_index_t openTalked(Machine &sm) {
    sce_slot_index_t handle = sce_slot_index_none();
    CHECK(sm.openLinkTalked(DATAGRAM, &handle) == SCE_LINK_OPENED, "the table of talked holds two instances");
    sm.tick();
    return handle;
}

// Start `node`: its machine on a manual clock, its sender registered, its
// mouth on the wire it speaks onto and its ear on the wire it hears, each
// opened at the slot the host stood it at, and its pool emptied.
void start(Node &node, Wire *speaks, Wire *hears) {
    CHECK(link_events_rx_pool_init_over(&node.pool, node.arena, sizeof node.arena, SLOTS, SLOT_LEN),
          "two slots of 64 bytes");
    node.sm = std::make_unique<Machine>();
    node.sm->setClock(std::make_shared<::SCE::ManualClock>(0u));
    CHECK(!node.sm->initialize().has_value(), "the machine starts");
    node.sm->registerLinkSenderTalked(sendTalked, node.instances);
    stand(node, MOUTH, nullptr, speaks);
    stand(node, EAR, hears, nullptr);
    const sce_slot_index_t mouth = openTalked(*node.sm);
    node.ear = openTalked(*node.sm);
    CHECK(mouth.slot == MOUTH && node.ear.slot == EAR, "each instance is at the slot its host stood it at");
}

// How a node's link hands a row to its machine: off the drive, posted with its
// record, or under the drive, processed within the pump's call.
enum class Hand { Post, Receive };

// What the rows a node's pump raised were handed to.
struct Hearing {
    unsigned taken;
    unsigned untaken;
    unsigned refused;
};

// The host of `node` pumps its ear over the node's receive pool, each event
// of its rows to the node's machine as `how` says; how many events the link
// raised.
std::size_t pump(Node &node, Hand how, Hearing &hearing) {
    Instance &ear = node.instances[EAR];
    Machine &sm = *node.sm;
    const sce_slot_index_t instance = node.ear;
    ear.pumping = true;
    const std::size_t raised = ear.link->pumpOver(
        node.pool, endFill, 0u,
        [&sm, &hearing, how, instance](sce_slot_index_t frame, const Received &received, const Header &header) {
            (void)frame;
            const bool taken = how == Hand::Post ? sm.postTalked(instance, received, header) == SCE_LINK_POST_TAKEN
                                                 : sm.receiveTalked(instance, received, header);
            if (taken) {
                ++hearing.taken;
            } else {
                ++hearing.untaken;
            }
        },
        [&hearing](const Refusal &refusal) {
            (void)refusal;
            ++hearing.refused;
        });
    ear.pumping = false;
    return raised;
}

// What a machine counted: the instances opened, the turns it sent and heard,
// the turns left by the last it heard, the frames, and the sends that failed.
struct Counted {
    std::uint8_t ends;
    std::uint32_t said;
    std::uint32_t heard;
    std::uint8_t left;
    std::uint32_t frames;
    std::uint32_t failed;
};

bool counted(const Machine &sm, const Counted &want) {
    return sm.ends() == want.ends && sm.said() == want.said && sm.heard() == want.heard && sm.left() == want.left &&
           sm.frames() == want.frames && sm.failed() == want.failed;
}

// Every slot of a node's receive pool is the pool's, and none was released
// twice.
bool thePoolIsWhole(Node &node) {
    return link_events_rx_pool_over_free_count(&node.pool) == SLOTS &&
           link_events_rx_pool_over_ownership_violations(&node.pool) == 0u;
}

// The two nodes and the two wires between them.
Wire toSecond;
Wire toFirst;
Node first;
Node second;

// Start both nodes over wires nothing was sent on: the first speaks onto the
// wire to the second and hears the wire from it, and the second the other way.
void deploy() {
    toSecond = Wire{};
    toFirst = Wire{};
    start(first, &toSecond, &toFirst);
    start(second, &toFirst, &toSecond);
}

// What each node counted once the conversation ends, each having opened two
// instances: the first said the turn of three and the answer of one, and
// heard two and none, which quieted it; the second heard three and one, the
// last it heard, and answered two and none. Each counted the frame of each
// turn it heard.
const Counted FIRST_COUNTED = {2u, 2u, 2u, 0u, 2u, 0u};
const Counted SECOND_COUNTED = {2u, 2u, 2u, 1u, 2u, 0u};

// The conversation each way, held to the same ends: the turns alternate on
// the wires, each node counted its half, and each pool is whole.
void theConversationEnded(unsigned rounds, const Hearing &firstHeard, const Hearing &secondHeard) {
    CHECK(rounds == 4u, "four pumps raised events, alternating between the nodes");
    CHECK(firstHeard.taken == 4u && firstHeard.untaken == 0u && firstHeard.refused == 0u,
          "the first node's machine took two turns and the frame of each");
    CHECK(secondHeard.taken == 4u && secondHeard.untaken == 0u && secondHeard.refused == 0u,
          "the second node's machine took two turns and the frame of each");
    CHECK(carried(toSecond, 0u, 2u), "the first node sent the turns of three and of one");
    CHECK(carried(toFirst, 1u, 3u), "the second node sent the turns of two and of none");
    CHECK(counted(*first.sm, FIRST_COUNTED), "the first node's half of the conversation, and quiet");
    CHECK(counted(*second.sm, SECOND_COUNTED), "the second node's half of the conversation");
    CHECK(thePoolIsWhole(first) && thePoolIsWhole(second), "every slot is its pool's again");
    CHECK(first.sm->discardedExternalEvents() == 0u && second.sm->discardedExternalEvents() == 0u,
          "a transition took each event");
}

// Off the drive, each pump posts the events of the frames the other node sent,
// and the node takes them at its next step, where its answer goes onto the
// wire to the other node. Red if a send of one machine reaches the other
// through anything but the wire, or a node's sender hands a frame to the other
// node's instance.
void twoMachinesTalkOffTheDrive() {
    deploy();
    Hearing firstHeard{};
    Hearing secondHeard{};
    first.sm->processEvent(Machine::Event::Begin);
    CHECK(toSecond.carriedCount == 1u && toFirst.carriedCount == 0u, "the turn `begin` sends goes to the second");

    unsigned rounds = 0u;
    for (unsigned guard = 0u; guard < 8u; ++guard) {
        Node &hearer = guard % 2u == 0u ? second : first;
        Hearing &heard = guard % 2u == 0u ? secondHeard : firstHeard;
        const std::size_t raised = pump(hearer, Hand::Post, heard);
        if (raised == 0u) {
            break;
        }
        CHECK(raised == 2u, "a turn and the frame it came in");
        ++rounds;
        hearer.sm->tick();
    }
    theConversationEnded(rounds, firstHeard, secondHeard);
    first.sm->processEvent(Machine::Event::Stop);
    second.sm->processEvent(Machine::Event::Stop);
}

// Under the drive, each pump hands each event on to be processed within its
// call: the answer is on the wire to the other node before the pump returns,
// and the next pump, the other node's, reads it. Red if a node's machine sends
// over the instance its host is pumping rather than its mouth, or the answer
// leaves after the pump returned.
void twoMachinesTalkUnderTheDrive() {
    deploy();
    Hearing firstHeard{};
    Hearing secondHeard{};
    first.sm->processEvent(Machine::Event::Begin);

    unsigned rounds = 0u;
    for (unsigned guard = 0u; guard < 8u; ++guard) {
        Node &hearer = guard % 2u == 0u ? second : first;
        Hearing &heard = guard % 2u == 0u ? secondHeard : firstHeard;
        Wire &answered = guard % 2u == 0u ? toFirst : toSecond;
        const std::size_t sentBefore = answered.carriedCount;
        const std::uint32_t saidBefore = hearer.sm->said();
        const std::size_t raised = pump(hearer, Hand::Receive, heard);
        if (raised == 0u) {
            break;
        }
        CHECK(raised == 2u, "a turn and the frame it came in");
        if (rounds < 3u) {
            CHECK(answered.carriedCount == sentBefore + 1u && hearer.sm->said() == saidBefore + 1u,
                  "the answer is on the wire before the pump returns");
        }
        ++rounds;
    }
    theConversationEnded(rounds, firstHeard, secondHeard);
    first.sm->processEvent(Machine::Event::Stop);
    second.sm->processEvent(Machine::Event::Stop);
}

}  // namespace

// The seam of sce/contract.h, which the deployment defines (docs/adr/0233,
// D1): every handle these machines are opened is claimed, so a report is a
// failure.
extern "C" void _sce_contract_violation(sce_contract_report_t report, std::size_t index) {
    (void)index;
    std::fprintf(stderr, "FAIL contract report %d\n", static_cast<int>(report));
    ++failures;
}

int main() {
    twoMachinesTalkOffTheDrive();
    twoMachinesTalkUnderTheDrive();
    if (failures != 0) {
        std::fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    std::printf("the machines of a deployment talk over their links: every check passed\n");
    return 0;
}
