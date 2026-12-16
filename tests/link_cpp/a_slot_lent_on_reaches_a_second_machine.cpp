// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A slot is lent on by a C++ machine (docs/adr/0233, D9 step 2) as by the C11
// one, held to what the C11 lane's test of the same documents holds
// (backends/c/tests/integration/test_a_slot_lent_on_reaches_a_second_machine.c):
// a byte string that holds the slot a pool lent it in is handed to a host's duty
// as the view of the slot (`sce/lent_bytes.h`), not as a copy of its bytes, and
// the host makes an event of a second machine of it, whose schema says
// `sce:lent="true"` of the field that holds it.
//
// `link_events_lender` imports the stream link `link_events_carried`, which is
// pumped over `link_events_rx_pool`, four slots of 4128 bytes over storage this
// program holds. Each row's event is handed on with the index of the slot its
// frame lies in, and the lender's record holds the user data as the view of that
// slot, by a hold of its own (`SCE::LentBytes`). The lender hands the user data
// of each frame for the target it serves to its duty `forward` as that view,
// and the host makes of it the request of `link_events_gate`
// (`raiseGateRequest`), which takes a hold of its own of the slot before it
// queues the request; the gate hands the view on to its own duty `deliver`.
// Each holder lets go where its event ends, so the slot is the pool's again once
// the last of them is done with it. A request that comes while the gate
// delivers is dropped, and its slot is released with the step that dropped it;
// a view kept past every hold is refused, and the pool counts it.
//
// `link_events_wide_lender` is the lender over `link_events_wide_carried`, whose
// pool, `link_events_wide_rx_pool`, holds a frame of the most user data the
// codec reads, 262140 bytes: that body reaches the duty that forwards it at the
// address the slot holds it at (docs/adr/0233, Acceptance 4), and the gate,
// whose request is bounded at 4096 bytes, refuses a request of it by its bound
// and takes no hold.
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
#include <string>

#include "link_events_carried.h"
#include "link_events_gate_sm.h"
#include "link_events_lender_sm.h"
#include "link_events_rx_pool_over.h"
#include "link_events_wide_carried.h"
#include "link_events_wide_lender_sm.h"
#include "link_events_wide_rx_pool_over.h"

namespace {

namespace G = ::SCE::Generated;
using Lender = G::link_events_lender::link_events_lender;
using LenderActions = G::link_events_lender::LinkEventsLenderActions;
using Gate = G::link_events_gate::link_events_gate;
using GateActions = G::link_events_gate::LinkEventsGateActions;
using Carried = G::LinkEventsCarried::LinkEventsCarried;
using Received = G::LinkEventsCarried::Received;
using Refusal = G::LinkEventsCarried::Refusal;
using WideLender = G::link_events_wide_lender::link_events_wide_lender;
using WideLenderActions = G::link_events_wide_lender::LinkEventsWideLenderActions;
using WideCarried = G::LinkEventsWideCarried::LinkEventsWideCarried;
using WideReceived = G::LinkEventsWideCarried::Received;
using WideRefusal = G::LinkEventsWideCarried::Refusal;
using Header = G::LinkEventsCarriedHead::LinkEventsCarriedHead;

int failures = 0;

void check(bool held, const char *what, int line) {
    if (!held) {
        ++failures;
        std::fprintf(stderr, "FAIL %s:%d %s\n", __FILE__, line, what);
    }
}

#define CHECK(cond, what) check((cond), (what), __LINE__)

// A frame of user data of the stream's protocol: the header of eight bytes,
// then the two addresses, then the user data.
constexpr std::size_t HEADER_LEN = 8u;
constexpr std::size_t ADDRESSES_LEN = 4u;

// A frame of user data into `out`: the version and its inverse, the type of user
// data (4), the length of the payload, big-endian, and the payload, the two
// addresses and the `len` bytes of `userData`. Returns its length.
std::size_t userDataFrame(std::uint8_t *out, std::uint16_t source, std::uint16_t target, const std::uint8_t *userData,
                          std::size_t len) {
    const std::size_t payload = ADDRESSES_LEN + len;
    out[0] = 0x5Au;
    out[1] = 0xA5u;
    out[2] = 0x00u;
    out[3] = 0x04u;
    out[4] = static_cast<std::uint8_t>(payload >> 24);
    out[5] = static_cast<std::uint8_t>((payload >> 16) & 0xFFu);
    out[6] = static_cast<std::uint8_t>((payload >> 8) & 0xFFu);
    out[7] = static_cast<std::uint8_t>(payload & 0xFFu);
    out[8] = static_cast<std::uint8_t>(source >> 8);
    out[9] = static_cast<std::uint8_t>(source & 0xFFu);
    out[10] = static_cast<std::uint8_t>(target >> 8);
    out[11] = static_cast<std::uint8_t>(target & 0xFFu);
    std::memcpy(out + HEADER_LEN + ADDRESSES_LEN, userData, len);
    return HEADER_LEN + payload;
}

// The bytes a peer sends, handed on by the world in pieces of `piece` bytes.
struct Stream {
    const std::uint8_t *bytes;
    std::size_t len;
    std::size_t at;
    std::size_t piece;
};

// It hands out no piece of its own: a link is pumped over its receive pool,
// which asks for the bytes by `streamFill`.
bool streamRx(void *self, sce_forge_link_rx_frame_t *out) {
    (void)self;
    (void)out;
    return false;
}

sce_forge_link_status_t streamTx(void *self, sce_forge_link_tx_frame_t frame) {
    (void)self;
    (void)frame;
    return SCE_FORGE_LINK_OK;
}

void streamPoll(void *self, std::uint32_t deadlineUs) {
    (void)self;
    (void)deadlineUs;
}

const sce_forge_link_ops_t STREAM_OPS = {streamRx, streamTx, streamPoll};

sce_forge_link_t streamOn(Stream &stream) {
    sce_forge_link_t driver;
    driver.ops = &STREAM_OPS;
    driver.self = &stream;
    return driver;
}

// The world writes the next piece of the stream where the link's pump tells it.
bool streamFill(void *self, std::uint8_t *room, std::size_t roomLen, std::size_t *len) {
    Stream *stream = static_cast<Stream *>(self);
    const std::size_t left = stream->len - stream->at;
    if (left == 0u) {
        return false;
    }
    std::size_t taken = left < stream->piece ? left : stream->piece;
    if (taken > roomLen) {
        taken = roomLen;
    }
    std::memcpy(room, stream->bytes + stream->at, taken);
    stream->at += taken;
    *len = taken;
    return true;
}

// The pool the lender's link receives into, four slots of 4128 bytes over
// storage this program holds, and the facts of an instance of the link as its
// host opens it: its slots are the pool's.
constexpr std::size_t SLOTS = 4u;
constexpr std::size_t SLOT_LEN = 4128u;
const sce_link_opened_t STREAM = {static_cast<std::uint32_t>(SLOT_LEN), static_cast<std::uint32_t>(SLOT_LEN), true,
                                  true};

alignas(32) std::uint8_t arena[SLOTS * SLOT_LEN];
link_events_rx_pool_over_t pool;

// The pool the wide lender's link receives into: two slots, each of a frame of
// the most user data its codec reads, on the pool's boundary of 32.
constexpr std::size_t MOST_USER_DATA = 262140u;
constexpr std::size_t WIDE_SLOTS = 2u;
constexpr std::size_t WIDE_SLOT_LEN = 262176u;
static_assert(WIDE_SLOT_LEN >= HEADER_LEN + ADDRESSES_LEN + MOST_USER_DATA, "a slot holds the longest frame");
const sce_link_opened_t WIDE_STREAM = {static_cast<std::uint32_t>(WIDE_SLOT_LEN),
                                       static_cast<std::uint32_t>(WIDE_SLOT_LEN), true, true};

alignas(32) std::uint8_t wideArena[WIDE_SLOTS * WIDE_SLOT_LEN];
link_events_wide_rx_pool_over_t widePool;

// Where `bytes` lie in `storage` of `len` bytes; none outside it.
std::optional<std::size_t> within(const std::uint8_t *storage, std::size_t len, const std::uint8_t *bytes) {
    const auto start = reinterpret_cast<std::uintptr_t>(storage);
    const auto where = reinterpret_cast<std::uintptr_t>(bytes);
    if (bytes == nullptr || where < start || where - start >= len) {
        return std::nullopt;
    }
    return static_cast<std::size_t>(where - start);
}

// The machines: the gate the lenders' hosts forward to, and the lenders.
std::unique_ptr<Gate> gate;
std::unique_ptr<Lender> lender;
std::unique_ptr<WideLender> wideLender;

// What the hosts saw: each view the lender's duty was lent, where its bytes lay
// and whether the gate took a request of it; and what the gate's duty was
// handed, its first bytes, where it lay, and how many slots were free
// meanwhile.
constexpr std::size_t HANDED = 4u;
constexpr std::size_t KEPT = 4u;

struct Delivered {
    std::uint16_t address;
    std::uint8_t bytes[KEPT];
    std::size_t len;
    std::optional<std::size_t> at;
    std::size_t free;
};

struct Hosts {
    sce_lent_bytes_t forwardedViews[HANDED];
    std::optional<std::size_t> forwardedAt[HANDED];
    bool taken[HANDED];
    unsigned forwards;
    Delivered delivered[HANDED];
    unsigned deliveries;
};

Hosts hosts;

// The lender's duty: the view it is lent is made the gate's request, which holds
// the slot by a hold of its own.
struct LenderHost final : LenderActions {
    ::SCE::ActionRealization realization() const override {
        return ::SCE::ActionRealization::Performs;
    }

    void forward(std::uint16_t address, const sce_lent_bytes_t &body) override {
        if (hosts.forwards < HANDED) {
            hosts.forwardedViews[hosts.forwards] = body;
            hosts.forwardedAt[hosts.forwards] = within(arena, sizeof arena, sce_lent_bytes_data(&body));
            hosts.taken[hosts.forwards] = gate->raiseGateRequest(address, body).empty();
        }
        ++hosts.forwards;
    }
};

// The gate's duty, handed the view its request holds.
struct GateHost final : GateActions {
    ::SCE::ActionRealization realization() const override {
        return ::SCE::ActionRealization::Performs;
    }

    void deliver(std::uint16_t address, const sce_lent_bytes_t &body) override {
        if (hosts.deliveries < HANDED) {
            Delivered &delivered = hosts.delivered[hosts.deliveries];
            const std::uint8_t *bytes = sce_lent_bytes_data(&body);
            const std::size_t len = sce_lent_bytes_len(&body);
            delivered.address = address;
            if (bytes != nullptr) {
                std::memcpy(delivered.bytes, bytes, len < KEPT ? len : KEPT);
            }
            delivered.len = len;
            delivered.at = within(arena, sizeof arena, bytes);
            delivered.free = link_events_rx_pool_over_free_count(&pool);
        }
        ++hosts.deliveries;
    }
};

LenderHost lending;
GateHost delivering;

// What the rows of a link were handed to: the instance, how each event was
// taken, posted or processed under the drive, and the start of the frame of
// each in its slot.
constexpr std::size_t FRAMES = 4u;

struct Posting {
    sce_slot_index_t instance;
    bool drive;
    unsigned taken;
    unsigned other;
    unsigned refused;
    const std::uint8_t *framed[FRAMES];
    std::size_t frames;
};

// The stream a peer sends the lender: user data for the target it serves, user
// data for it again, and user data for another target.
const std::uint8_t FIRST[] = {0xDEu, 0xADu, 0xBEu};
const std::uint8_t SECOND[] = {0x10u, 0x20u};
const std::uint8_t OTHER[] = {0x77u};
std::uint8_t lentBytes[3u * (HEADER_LEN + ADDRESSES_LEN) + sizeof FIRST + sizeof SECOND + sizeof OTHER];

std::size_t lentStream() {
    std::size_t len = 0u;
    len += userDataFrame(lentBytes + len, 0x0E80u, 1u, FIRST, sizeof FIRST);
    len += userDataFrame(lentBytes + len, 0x0E81u, 1u, SECOND, sizeof SECOND);
    len += userDataFrame(lentBytes + len, 0x0E82u, 2u, OTHER, sizeof OTHER);
    return len;
}

// Start the gate and the lender over the pool, the lender's host forwarding to
// the gate, and pump the stream into the lender, posted or under the drive.
void lend(Posting &posting, bool drive) {
    hosts = Hosts{};
    posting = Posting{};
    CHECK(link_events_rx_pool_init_over(&pool, arena, sizeof arena, SLOTS, SLOT_LEN), "four slots of 4128 bytes");
    gate = std::make_unique<Gate>(delivering);
    lender = std::make_unique<Lender>(lending);
    CHECK(!gate->initialize().has_value(), "the gate starts");
    CHECK(!lender->initialize().has_value(), "the lender starts");
    lender->registerLinkFramesCarried(pool);
    posting.instance = sce_slot_index_none();
    posting.drive = drive;
    CHECK(lender->openLinkCarried(STREAM, &posting.instance) == SCE_LINK_OPENED, "the table holds a first instance");

    Stream stream{lentBytes, lentStream(), 0u, 512u};
    CHECK(stream.len == sizeof lentBytes, "the stream fills its buffer");
    Carried link(streamOn(stream));
    const std::size_t raised = link.pumpOver(
        pool, streamFill, 0u,
        [&posting](sce_slot_index_t frame, const Received &received, const Header &header) {
            if (posting.frames < FRAMES) {
                posting.framed[posting.frames] = link_events_rx_pool_over_lent(&pool, frame).ptr;
            }
            ++posting.frames;
            const bool taken =
                posting.drive ? lender->receiveCarried(posting.instance, frame, received, header)
                              : lender->postCarried(posting.instance, frame, received, header) == SCE_LINK_POST_TAKEN;
            if (taken) {
                ++posting.taken;
            } else {
                ++posting.other;
            }
        },
        [&posting](const Refusal &refusal) {
            (void)refusal;
            ++posting.refused;
        });
    CHECK(stream.at == stream.len && !link.isStarved(), "the pump read the stream to its end");
    link.closeOver(pool);
    CHECK(raised == 3u && posting.taken == 3u && posting.other == 0u && posting.refused == 0u, "each frame is taken");
}

// What the gate makes of the two requests, whichever way the lender took its
// events: the first delivered as the view of the slot the stream wrote it in,
// while its request holds the slot, and the second dropped while the gate
// delivers; every slot the pool's again once both steps are done, each released
// once.
void theGateDeliversTheFirstRequestInItsSlot(const Posting &posting) {
    CHECK(hosts.forwards == 2u && hosts.taken[0] && hosts.taken[1], "the gate took a request of each forwarded view");
    CHECK(posting.frames == 3u && posting.framed[0] != nullptr && posting.framed[1] != nullptr,
          "each frame was handed on with the slot it lies in");
    CHECK(hosts.forwardedAt[0].has_value() &&
              hosts.forwardedAt[0] == within(arena, sizeof arena, posting.framed[0] + HEADER_LEN + ADDRESSES_LEN) &&
              hosts.forwardedAt[1].has_value() &&
              hosts.forwardedAt[1] == within(arena, sizeof arena, posting.framed[1] + HEADER_LEN + ADDRESSES_LEN),
          "each view the lender's duty was lent names the user data where the slot holds it");
    CHECK(lender->forwarded() == 2u && lender->dropped() == 1u,
          "two frames for the target the lender serves, one for another");
    CHECK(link_events_rx_pool_over_free_count(&pool) == SLOTS - 2u,
          "the gate's two queued requests hold their slots, and the dropped frame's is the pool's again");

    gate->tick();
    const Delivered &delivered = hosts.delivered[0];
    CHECK(hosts.deliveries == 1u && delivered.address == 0x0E80u && delivered.len == sizeof FIRST &&
              std::memcmp(delivered.bytes, FIRST, sizeof FIRST) == 0,
          "the first request is delivered with the bytes of its frame");
    CHECK(delivered.at.has_value() && delivered.at == hosts.forwardedAt[0],
          "read where the stream wrote them, no byte copied");
    CHECK(delivered.free == SLOTS - 2u, "while each request still holds its slot");
    CHECK(gate->delivered() == 1u && gate->dropped() == 1u,
          "the second request comes while the gate delivers, and is dropped");
    CHECK(link_events_rx_pool_over_free_count(&pool) == SLOTS &&
              link_events_rx_pool_over_ownership_violations(&pool) == 0u,
          "every slot is back with the pool, each released once");
}

// Posted: the lender's entries hold the slots their frames are in until the
// lender's step is done with each, and the gate's requests hold them on. Red if
// a post copies the user data, or the engine lets go of no hold where an event
// ends.
void aSlotLentOnByAPostReachesASecondMachine() {
    Posting posting{};
    lend(posting, false);
    CHECK(link_events_rx_pool_over_free_count(&pool) == SLOTS - 3u, "each posted event holds its frame's slot");
    CHECK(hosts.forwards == 0u, "nothing is forwarded before the step");
    lender->tick();
    theGateDeliversTheFirstRequestInItsSlot(posting);

    // A view kept past every hold names a slot the pool lent again or holds
    // free: the gate refuses a request of it, and the pool counts the hold.
    CHECK(!gate->raiseGateRequest(0x0E80u, hosts.forwardedViews[0]).empty(),
          "a request of a view whose slot the pool took back is refused");
    CHECK(link_events_rx_pool_over_ownership_violations(&pool) == 1u, "the pool counts the stale hold");
    CHECK(link_events_rx_pool_over_free_count(&pool) == SLOTS, "and holds every slot free");
    gate.reset();
    lender.reset();
}

// Under the drive: the delivery holds the slot for the call that processes the
// event, and the gate's request holds it past the call. Red if the record views
// another place than the slot, or the lender's hold outlives its event.
void aSlotLentOnUnderTheDriveReachesASecondMachine() {
    Posting posting{};
    lend(posting, true);
    theGateDeliversTheFirstRequestInItsSlot(posting);
    gate.reset();
    lender.reset();
}

// A machine destroyed with a request queued releases the slot it holds.
void aGateDestroyedWithARequestQueuedReleasesItsSlot() {
    Posting posting{};
    lend(posting, true);
    CHECK(link_events_rx_pool_over_free_count(&pool) == SLOTS - 2u, "the gate's requests hold their slots");
    gate.reset();
    CHECK(link_events_rx_pool_over_free_count(&pool) == SLOTS &&
              link_events_rx_pool_over_ownership_violations(&pool) == 0u,
          "the gate's destruction releases each slot its queue held, once");
    lender.reset();
}

// The user data of the frame a peer sends the wide lender: the most its codec
// reads, each byte told apart from its neighbours.
std::uint8_t body[MOST_USER_DATA];
std::uint8_t wideBytes[HEADER_LEN + ADDRESSES_LEN + MOST_USER_DATA];

// What the wide lender's duty was lent: the address of its bytes, where they lay
// in the wide pool's storage, whether they are the frame's, how many slots were free
// while it held them, and what the gate answered a request of it.
struct Forwarded {
    unsigned count;
    std::uint16_t address;
    const std::uint8_t *data;
    std::optional<std::size_t> at;
    bool theFramesBytes;
    std::size_t free;
    std::string gateAnswered;
    std::uint32_t violationsAfter;
};

Forwarded wide;

// The wide lender's duty: it reads the view where the slot holds it, and asks
// the gate, whose request is bounded at 4096 bytes, to take it.
struct WideLenderHost final : WideLenderActions {
    ::SCE::ActionRealization realization() const override {
        return ::SCE::ActionRealization::Performs;
    }

    void forward(std::uint16_t address, const sce_lent_bytes_t &lent) override {
        const std::uint8_t *bytes = sce_lent_bytes_data(&lent);
        ++wide.count;
        wide.address = address;
        wide.data = bytes;
        wide.at = within(wideArena, sizeof wideArena, bytes);
        wide.theFramesBytes = bytes != nullptr && sce_lent_bytes_len(&lent) == MOST_USER_DATA &&
                              std::memcmp(bytes, body, sizeof body) == 0;
        wide.free = link_events_wide_rx_pool_over_free_count(&widePool);
        wide.gateAnswered = gate->raiseGateRequest(address, lent);
        wide.violationsAfter = link_events_wide_rx_pool_over_ownership_violations(&widePool);
    }
};

WideLenderHost wideLending;

// Start the gate and the wide lender over the wide pool and pump one frame of
// the most user data into the lender, posted or under the drive.
void lendWide(Posting &posting, bool drive) {
    wide = Forwarded{};
    posting = Posting{};
    for (std::size_t at = 0u; at < sizeof body; ++at) {
        body[at] = static_cast<std::uint8_t>((at * 7u + at / 251u) & 0xFFu);
    }
    CHECK(link_events_wide_rx_pool_init_over(&widePool, wideArena, sizeof wideArena, WIDE_SLOTS, WIDE_SLOT_LEN),
          "two slots, each of the longest frame");
    gate = std::make_unique<Gate>(delivering);
    wideLender = std::make_unique<WideLender>(wideLending);
    CHECK(!gate->initialize().has_value(), "the gate starts");
    CHECK(!wideLender->initialize().has_value(), "the wide lender starts");
    wideLender->registerLinkFramesCarried(widePool);
    posting.instance = sce_slot_index_none();
    posting.drive = drive;
    CHECK(wideLender->openLinkCarried(WIDE_STREAM, &posting.instance) == SCE_LINK_OPENED,
          "the table holds its instance");

    Stream stream{wideBytes, userDataFrame(wideBytes, 0x0E80u, 1u, body, sizeof body), 0u, 4096u};
    CHECK(stream.len == sizeof wideBytes, "one frame of the most user data");
    WideCarried link(streamOn(stream));
    const std::size_t raised = link.pumpOver(
        widePool, streamFill, 0u,
        [&posting](sce_slot_index_t frame, const WideReceived &received, const Header &header) {
            if (posting.frames < FRAMES) {
                posting.framed[posting.frames] = link_events_wide_rx_pool_over_lent(&widePool, frame).ptr;
            }
            ++posting.frames;
            const bool taken = posting.drive ? wideLender->receiveCarried(posting.instance, frame, received, header)
                                             : wideLender->postCarried(posting.instance, frame, received, header) ==
                                                   SCE_LINK_POST_TAKEN;
            if (taken) {
                ++posting.taken;
            } else {
                ++posting.other;
            }
        },
        [&posting](const WideRefusal &refusal) {
            (void)refusal;
            ++posting.refused;
        });
    CHECK(stream.at == stream.len && !link.isStarved(), "the pump read the frame to its end");
    link.closeOver(widePool);
    CHECK(raised == 1u && posting.taken == 1u && posting.other == 0u && posting.refused == 0u, "the frame is taken");
}

// What the wide lender's duty was lent, whichever way the lender took its
// event: the 262140 bytes of user data at the address the slot holds them at,
// behind the frame's header and addresses, while the lender's hold keeps the
// slot; and a request of them the gate refuses by its bound, with no hold taken.
void theBodyReachesTheDutyWhereTheSlotHoldsIt(const Posting &posting) {
    CHECK(wide.count == 1u && wide.address == 0x0E80u && wideLender->forwarded() == 1u, "the frame is forwarded");
    CHECK(posting.frames == 1u && posting.framed[0] != nullptr, "the frame was handed on with the slot it lies in");
    CHECK(wide.data != nullptr && wide.data == posting.framed[0] + HEADER_LEN + ADDRESSES_LEN,
          "the body of 256 KiB reaches the duty at the address the slot holds it at");
    CHECK(wide.at.has_value() && wide.theFramesBytes, "every byte of it, read in the pool's storage");
    CHECK(wide.free < WIDE_SLOTS, "while the lender's hold keeps its slot out of the pool");
    CHECK(wide.gateAnswered == "'body' is 262140 bytes, past the 4096 its type declares",
          "the gate refuses a request of it by its bound");
    CHECK(wide.violationsAfter == 0u, "and takes no hold of its slot");
    CHECK(gate->delivered() == 0u, "so the gate has nothing to deliver");
    CHECK(link_events_wide_rx_pool_over_free_count(&widePool) == WIDE_SLOTS &&
              link_events_wide_rx_pool_over_ownership_violations(&widePool) == 0u,
          "the slot is the pool's again once the lender's step is done, released once");
}

// Posted: the entry holds the slot of the frame until the lender's step is done
// with it. Red if a post copies the body, or the duty is lent another place
// than the slot.
void aBodyOf256KiBReachesTheDutyThatForwardsItPosted() {
    Posting posting{};
    lendWide(posting, false);
    CHECK(link_events_wide_rx_pool_over_free_count(&widePool) == WIDE_SLOTS - 1u,
          "the posted event holds its frame's slot");
    CHECK(wide.count == 0u, "nothing is forwarded before the step");
    wideLender->tick();
    theBodyReachesTheDutyWhereTheSlotHoldsIt(posting);
    gate.reset();
    wideLender.reset();
}

// Under the drive: the event is processed within the pump's call, in the slot
// the frame's delivery holds.
void aBodyOf256KiBReachesTheDutyThatForwardsItUnderTheDrive() {
    Posting posting{};
    lendWide(posting, true);
    theBodyReachesTheDutyWhereTheSlotHoldsIt(posting);
    gate.reset();
    wideLender.reset();
}

}  // namespace

// The seam of sce/contract.h, which the deployment defines (docs/adr/0233, D1):
// a stale hold is the pool's to count, and every report is counted as the C11
// test counts them.
extern "C" void _sce_contract_violation(sce_contract_report_t report, std::size_t index) {
    (void)report;
    (void)index;
}

int main() {
    aSlotLentOnByAPostReachesASecondMachine();
    aSlotLentOnUnderTheDriveReachesASecondMachine();
    aGateDestroyedWithARequestQueuedReleasesItsSlot();
    aBodyOf256KiBReachesTheDutyThatForwardsItPosted();
    aBodyOf256KiBReachesTheDutyThatForwardsItUnderTheDrive();
    if (failures != 0) {
        std::fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    std::printf("a C++ slot lent on reaches a second machine: every check passed\n");
    return 0;
}
