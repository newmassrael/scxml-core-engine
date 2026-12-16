// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A C++ machine talks to itself over a wire that brings back what it sends
// (docs/adr/0233, D9 step 2), held to what the C11 lane's test of the same
// document holds
// (backends/c/tests/integration/test_a_machine_talks_to_itself_over_a_loopback_link.c).
//
// link_events_talker imports the link link_events_talked as `talked`. It sends
// a turn over the first instance its host opens, and answers each turn a row
// of the link raises with one fewer left, until none is. The host stands the
// instances on wires that carry what one sends to where one reads, and pumps
// each instance it hears on over the link's receive pool, link_events_rx_pool,
// whose two slots of 64 bytes lie in storage this program holds: the world
// writes each datagram where the pump tells it, and each event is handed on
// with the index of the slot its frame is in, which the frame's delivery holds
// for the call. A turn's record is a count, which views nothing of the slot,
// so a post copies it and the slot is the pool's again when the pump returns.
//
//   - off the drive, over one instance whose wire loops back: each pump posts
//     the events of the frame the step before sent, and the machine takes
//     them at its next step;
//   - under the drive, over a pair of instances whose wires cross: the pump of
//     the instance the machine hears on hands each event on to be processed
//     within its call, the answer goes out over the instance the machine
//     speaks over, and the pump reads it before it returns.
//
// The machine is built with its trace port on, and each run is held, byte for
// byte, to the run recorded beside the document,
// `link_events_talker.<run>.cpp.json`; sce-build's
// `a_machine_talks_to_itself_the_same_in_every_lane` holds it to the Rust and
// the C11 lanes' recorded runs of the same conversation. Recording again, after
// a change that moves a run on purpose:
//   UPDATE_EXPECT=1 ctest -R link_cpp_talker
//
// Standard headers alone, besides what the generation wrote and the headers it
// includes (docs/adr/0233, D1 and D2): it is compiled by the toolchain gates of
// D3 as it is here.

// The machine tells its trace port every step it takes (core/TracePort.h).
#define SCE_TRACE_PORT 1

#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <fstream>
#include <memory>
#include <optional>
#include <sstream>
#include <string>

#include "common/SceClock.h"
#include "core/TracePort.h"
#include "link_events_rx_pool_over.h"
#include "link_events_talked.h"
#include "link_events_talker_sm.h"

#ifndef SCE_LINK_EVENTS_DIR
#error "this program is built with SCE_LINK_EVENTS_DIR, the directory of the recorded runs"
#endif

namespace {

namespace G = ::SCE::Generated;
using Machine = G::link_events_talker::link_events_talker;
using Talked = G::LinkEventsTalked::LinkEventsTalked;
using Received = G::LinkEventsTalked::Received;
using Refusal = G::LinkEventsTalked::Refusal;
using Sent = G::LinkEventsTalked::Sent;
using SendResult = G::LinkEventsTalked::SendResult;
using Header = G::LinkEventsFrame::LinkEventsFrame;
using Step = ::SCE::Core::TraceStep;
using StepKind = ::SCE::Core::TraceStepKind;

static_assert(Machine::HAS_TRACE_PORT, "the machine tells its trace port each step");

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

// A wire one way: the frames waiting to be read at its far end, and every
// frame it carried, in order.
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

// What a host holds of an instance of `talked`: the wire it reads from and the
// wire it sends onto, which are one wire where the instance's own wire loops
// back, the link, and whether the host is inside a pump of it.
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
    if (wire->head == wire->tail) {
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
    if (frame.len > WIRE_BYTES || wire->carriedCount >= WIRE_FRAMES) {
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

// The frames of the conversation, in the order they are sent: a turn with
// three left, and each answer with one fewer, each the framer's message id 7
// and length of one byte and, behind them, the count.
constexpr std::size_t TURNS = 4u;
constexpr std::size_t TURN_BYTES = 4u;
const std::uint8_t TURN[TURNS][TURN_BYTES] = {{7u, 1u, 0u, 3u}, {7u, 1u, 0u, 2u}, {7u, 1u, 0u, 1u}, {7u, 1u, 0u, 0u}};

// Whether `wire` carried the first `count` frames of the conversation, and
// nothing else.
bool carriedTheTurns(const Wire &wire, std::size_t count) {
    if (wire.carriedCount != count || count > TURNS) {
        return false;
    }
    for (std::size_t at = 0u; at < count; ++at) {
        if (wire.carried[at].len != TURN_BYTES || std::memcmp(wire.carried[at].bytes, TURN[at], TURN_BYTES) != 0) {
            return false;
        }
    }
    return true;
}

// The two wires, the instances the host holds, each at its slot of the
// machine's table, and the pool the instances receive into, two slots of 64
// bytes over storage this program holds.
constexpr std::size_t SLOTS = 2u;
constexpr std::size_t SLOT_LEN = 64u;

Wire wires[2];
Instance instances[2];
alignas(32) std::uint8_t arena[SLOTS * SLOT_LEN];
link_events_rx_pool_over_t pool;

// The sender of `talked`: the instance a handle names is the one the host
// holds at the handle's slot, and a send over an instance the host is inside a
// pump of is answered as backpressure.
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

// The instance at `slot` reads from `hears` and sends onto `speaks`.
void stand(std::size_t slot, Wire *hears, Wire *speaks) {
    instances[slot].hears = hears;
    instances[slot].speaks = speaks;
    sce_forge_link_t driver;
    driver.ops = &END_OPS;
    driver.self = &instances[slot];
    instances[slot].link.emplace(driver);
}

// Every step the trace port was told, in the order the run took them.
::SCE::Core::RunTrace told;

// The machine `link_events_talker` on a manual clock, its trace begun, started,
// with the sender of `talked` registered, over wires nothing was sent on and no
// instance stood on them, and the receive pool emptied.
std::unique_ptr<Machine> started() {
    for (Wire &wire : wires) {
        wire = Wire{};
    }
    for (Instance &instance : instances) {
        instance.hears = nullptr;
        instance.speaks = nullptr;
        instance.link.reset();
        instance.pumping = false;
    }
    CHECK(link_events_rx_pool_init_over(&pool, arena, sizeof arena, SLOTS, SLOT_LEN), "two slots of 64 bytes");
    told = ::SCE::Core::RunTrace{};
    auto sm = std::make_unique<Machine>();
    sm->setClock(std::make_shared<::SCE::ManualClock>(0u));
    sm->setTracePort([](const Step &step) { told.push(step); });
    CHECK(!sm->initialize().has_value(), "the machine starts");
    sm->registerLinkSenderTalked(sendTalked, instances);
    return sm;
}

// The host opens an instance of `talked`, and the machine takes its event.
sce_slot_index_t openTalked(Machine &sm) {
    sce_slot_index_t handle = sce_slot_index_none();
    CHECK(sm.openLinkTalked(DATAGRAM, &handle) == SCE_LINK_OPENED, "the table of talked holds two instances");
    sm.tick();
    return handle;
}

// What the machine counted: the instances opened, the turns it sent and heard,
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

// What the rows of `talked` were handed to: the machine and the handle of the
// instance, how many events were handed on in a slot the pool holds lent, and
// what the machine had counted as said when each event handed on under the
// drive returned.
constexpr std::size_t EVENTS_KEPT = 8u;

struct Hearing {
    Machine *sm;
    sce_slot_index_t instance;
    unsigned taken;
    unsigned untaken;
    unsigned refused;
    unsigned inTheirSlots;
    std::uint32_t saidInTheCall[EVENTS_KEPT];
    std::size_t seen;
};

// How the link hands a row to the machine: off the drive, posted with its
// record, a copy, since a turn's record views nothing of the slot; or under
// the drive, processed within the call, in the slot the frame's delivery
// holds.
enum class Hand { Post, Receive };

// The function the link hands each row's event to, with the index of the slot
// its frame is in, `how` says.
auto handing(Hearing &hearing, Hand how) {
    return [&hearing, how](sce_slot_index_t frame, const Received &received, const Header &header) {
        if (link_events_rx_pool_over_lent(&pool, frame).ptr != nullptr) {
            ++hearing.inTheirSlots;
        }
        if (how == Hand::Post) {
            if (hearing.sm->postTalked(hearing.instance, received, header) == SCE_LINK_POST_TAKEN) {
                ++hearing.taken;
            } else {
                ++hearing.untaken;
            }
            return;
        }
        if (hearing.sm->receiveTalked(hearing.instance, received, header)) {
            ++hearing.taken;
        } else {
            ++hearing.untaken;
        }
        if (hearing.seen < EVENTS_KEPT) {
            hearing.saidInTheCall[hearing.seen] = hearing.sm->said();
        }
        ++hearing.seen;
    };
}

// The function the link hands each refusal to.
auto refusing(Hearing &hearing) {
    return [&hearing](const Refusal &refusal) {
        (void)refusal;
        ++hearing.refused;
    };
}

// The host pumps the instance of `talked` at `slot` over the receive pool,
// each event of its rows to the machine as `how` says; how many events the
// link raised.
std::size_t pumpTalked(std::size_t slot, Hand how, Hearing &hearing) {
    instances[slot].pumping = true;
    const std::size_t raised =
        instances[slot].link->pumpOver(pool, endFill, 0u, handing(hearing, how), refusing(hearing));
    instances[slot].pumping = false;
    return raised;
}

// Every slot of the receive pool is the pool's, and none was released twice.
bool thePoolIsWhole() {
    return link_events_rx_pool_over_free_count(&pool) == SLOTS &&
           link_events_rx_pool_over_ownership_violations(&pool) == 0u;
}

// The step at `at` is an external one on `event` that took the one transition
// `index` of `source`.
bool took(std::size_t at, const char *event, const char *source, std::uint32_t index) {
    const auto &steps = told.steps();
    if (at >= steps.size()) {
        return false;
    }
    const Step &step = steps[at];
    return step.kind == StepKind::External && step.event.has_value() && *step.event == event &&
           step.fired.size() == 1u && std::strcmp(step.fired[0].source, source) == 0 && step.fired[0].index == index;
}

// The steps of the conversation from `begin`, the step `from`, to the
// machine's end, which are the same however the turns reach the machine: the
// turn sent; three turns each answered, and the frame of each; the turn with
// none left, which quiets the machine, and its frame; the stop; and the exit
// of the interpreter, the last step told.
bool tookTheConversation(std::size_t from) {
    std::size_t at = from;
    bool held = took(at++, "begin", "talking", 0u);
    for (unsigned turn = 0u; turn < 3u; ++turn) {
        held = took(at++, "talked.turn", "talking", 1u) && held;
        held = took(at++, "talked.frame", "joined", 1u) && held;
    }
    held = took(at++, "talked.turn", "talking", 2u) && held;
    held = took(at++, "talked.frame", "joined", 1u) && held;
    held = took(at++, "stop", "joined", 4u) && held;
    const auto &steps = told.steps();
    return held && steps.size() == at + 1u && steps[at].kind == StepKind::Stop && steps[at].fired.empty();
}

// Hold the run the port was told to the run recorded as `run` beside the
// document, byte for byte, or record it again where `UPDATE_EXPECT` is set.
void holdsToTheRecordedRun(const char *run) {
    const std::string path = std::string(SCE_LINK_EVENTS_DIR) + "/link_events_talker." + run + ".cpp.json";
    const std::string ran = told.toJson();
    const char *update = std::getenv("UPDATE_EXPECT");
    if (update != nullptr && update[0] != '\0') {
        std::ofstream out(path, std::ios::binary);
        out << ran;
        CHECK(out.good(), "the run is recorded");
        return;
    }
    std::ifstream in(path, std::ios::binary);
    std::ostringstream recorded;
    recorded << in.rdbuf();
    if (!in.good() || recorded.str() != ran) {
        std::fprintf(stderr, "the run differs from %s, as it ran:\n%s", path.c_str(), ran.c_str());
    }
    CHECK(in.good() && recorded.str() == ran, "the run is the recorded one");
}

// Off the drive, over one instance whose wire loops back, each frame the
// machine sends is read by the next pump, whose events are posted and taken at
// the next step, where the answer is sent. The conversation is four turns and
// ends by itself. Red if a post holds a slot for a record that views nothing
// of it, a pump hands an event on with an index no slot is lent at, or the
// machine takes a row's event through another step than the C11 machine.
void aMachineTalksToItselfOverAWireThatLoopsBackOffTheDrive() {
    const Counted fourTurns = {1u, 4u, 4u, 0u, 4u, 0u};
    auto sm = started();
    stand(0u, &wires[0], &wires[0]);
    Hearing hearing{};
    hearing.sm = sm.get();
    hearing.instance = openTalked(*sm);
    sm->processEvent(Machine::Event::Begin);
    CHECK(carriedTheTurns(wires[0], 1u), "the turn `begin` sends");

    unsigned rounds = 0u;
    for (;;) {
        const std::size_t raised = pumpTalked(0u, Hand::Post, hearing);
        if (raised == 0u) {
            break;
        }
        CHECK(raised == 2u, "a turn and the frame it came in");
        CHECK(thePoolIsWhole(), "a turn's record views nothing of the slot, so its post holds none");
        ++rounds;
        sm->tick();
    }
    CHECK(rounds == 4u, "the machine is quiet after the turn with none left");
    CHECK(hearing.taken == 8u && hearing.untaken == 0u && hearing.refused == 0u, "the inbox took each event");
    CHECK(hearing.inTheirSlots == 8u, "each event was handed on with the slot its frame's delivery holds");
    CHECK(carriedTheTurns(wires[0], TURNS), "the four turns, each one fewer left");
    CHECK(counted(*sm, fourTurns), "four turns said and heard, and the frame of each");
    sm->processEvent(Machine::Event::Stop);

    CHECK(told.steps().size() > 2u && told.steps()[0].kind == StepKind::Start &&
              took(1u, "talked.opened", "waiting", 0u),
          "the run starts and takes the instance opened");
    CHECK(tookTheConversation(2u), "the steps of the conversation, and no other");
    holdsToTheRecordedRun("posted");
}

// Under the drive, over a pair of instances whose wires cross, the pump of the
// instance the machine hears on hands each event on to be processed within its
// call; the answer goes out over the instance the machine speaks over, and the
// pump reads it before it returns. The whole conversation runs within the one
// call, and its steps are those of the conversation off the drive. Red if the
// pump releases a slot before the event of its frame returns, or the machine
// sends an answer after the pump handed on the next event.
void aMachineTalksToItselfOverCrossedWiresUnderTheDrive() {
    const Counted fourTurns = {2u, 4u, 4u, 0u, 4u, 0u};
    const std::uint32_t said[EVENTS_KEPT] = {2u, 2u, 3u, 3u, 4u, 4u, 4u, 4u};
    auto sm = started();
    Wire &out = wires[0];
    Wire &back = wires[1];
    stand(0u, &back, &out);
    stand(1u, &out, &back);
    Hearing hearing{};
    hearing.sm = sm.get();
    const sce_slot_index_t mouth = openTalked(*sm);
    hearing.instance = openTalked(*sm);
    CHECK(mouth.slot == 0u && hearing.instance.slot == 1u, "the instances are at the slots their host stood them at");
    sm->processEvent(Machine::Event::Begin);
    CHECK(carriedTheTurns(out, 1u), "the turn `begin` sends");

    CHECK(pumpTalked(1u, Hand::Receive, hearing) == 8u, "the four turns and the frame of each, within the one call");
    CHECK(hearing.taken == 8u && hearing.untaken == 0u && hearing.refused == 0u, "the machine processed each event");
    CHECK(hearing.inTheirSlots == 8u, "each event was processed in the slot its frame's delivery holds");
    CHECK(thePoolIsWhole(), "every slot is the pool's again when the pump returns, each released once");
    CHECK(hearing.seen == EVENTS_KEPT && std::memcmp(hearing.saidInTheCall, said, sizeof said) == 0,
          "each answer was sent before the pump handed on the next event");
    CHECK(carriedTheTurns(out, TURNS), "the four turns, each one fewer left");
    CHECK(back.carriedCount == 0u, "nothing goes out over the instance the machine hears on");
    CHECK(counted(*sm, fourTurns), "four turns said and heard, and the frame of each");
    sm->processEvent(Machine::Event::Stop);

    CHECK(told.steps().size() > 3u && told.steps()[0].kind == StepKind::Start &&
              took(1u, "talked.opened", "waiting", 0u) && took(2u, "talked.opened", "joined", 0u),
          "the run starts and takes each instance opened");
    CHECK(tookTheConversation(3u), "the steps of the conversation, and no other");
    holdsToTheRecordedRun("driven");
}

}  // namespace

// The seam of sce/contract.h, which the deployment defines (docs/adr/0233,
// D1): every handle this machine is opened is claimed, so a report is a
// failure.
extern "C" void _sce_contract_violation(sce_contract_report_t report, std::size_t index) {
    (void)index;
    std::fprintf(stderr, "FAIL contract report %d\n", static_cast<int>(report));
    ++failures;
}

int main() {
    aMachineTalksToItselfOverAWireThatLoopsBackOffTheDrive();
    aMachineTalksToItselfOverCrossedWiresUnderTheDrive();
    if (failures != 0) {
        std::fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    std::printf("a C++ machine talks to itself over a loopback link: every check passed\n");
    return 0;
}
