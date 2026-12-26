// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A C++ machine that hands its host's duties the fields of the rows of its link
// (docs/adr/0233, D8 and D9 step 3), held to what the C11 lane's test of the
// same document holds
// (backends/c/tests/integration/test_one_event_stays_within_its_stack_bound.c,
// its stream_peer_server case).
//
// stream_peer_server imports the link stream_peer_link as `peer`, a TCP stream
// whose frame is an eight-byte header and the payload whose length the header
// states. A frame of payload type 2 is a short row, an id and a segment of at
// most 64 bytes, which the machine hands its host's duty `segment`; one of
// payload type 3 is a bulk row, two addresses and a body of at most 262140
// bytes, whose body the machine hands its host's duty `request`, with a
// `functional` of false; a keepalive and any other frame raise events no
// transition takes. The host opens an instance, which the machine claims, and
// hands the link the four frames: whole, under the drive and posted, and as one
// stream the link frames by the length each header states. A row of an
// instance the host closed reaches no duty.
//
// Standard headers alone, besides what the generation wrote and the headers it
// includes (docs/adr/0233, D1 and D2): it is compiled by the toolchain gates of
// D3 as it is here.

#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <memory>
#include <vector>

#include "common/SceClock.h"
#include "stream_peer_link.h"
#include "stream_peer_server_sm.h"

namespace {

namespace G = ::SCE::Generated;
using Machine = G::stream_peer_server::stream_peer_server;
using Actions = G::stream_peer_server::StreamPeerServerActions;
using Peer = G::StreamPeerLink::StreamPeerLink;
using Received = G::StreamPeerLink::Received;
using Refusal = G::StreamPeerLink::Refusal;
using Header = G::StreamPeerHeader::StreamPeerHeader;

int failures = 0;

void check(bool held, const char *what, int line) {
    if (!held) {
        ++failures;
        std::fprintf(stderr, "FAIL %s:%d %s\n", __FILE__, line, what);
    }
}

#define CHECK(cond, what) check((cond), (what), __LINE__)

// The bytes of a frame's header, and the most a bulk row's body holds.
constexpr std::size_t HEADER_LEN = 8u;
constexpr std::size_t BODY = 262140u;
// The longest frame: a header, a bulk row's two addresses and the most body.
constexpr std::size_t PEER_FRAME = HEADER_LEN + 4u + BODY;

// The facts of an instance of the stream the host opens, a slot of the longest
// frame, as the C11 lane's test opens it.
const sce_link_opened_t PEER = {PEER_FRAME, PEER_FRAME, true, true};

// A short row: the id 0x0123 and a segment of three bytes.
const std::uint8_t SHORT[] = {0x01u, 0x23u, 0xAAu, 0xBBu, 0xCCu};
// The payload of a frame of a type no row of its own reads.
const std::uint8_t OTHER[] = {0x42u};

// The byte of the body at `at`, a pattern no shorter period repeats.
std::uint8_t bodyByte(std::size_t at) {
    return static_cast<std::uint8_t>((at * 7u + at / 251u) & 0xFFu);
}

// The frame of payload type `type` carrying `len` bytes of `payload`
// into `frame`; its length.
std::size_t frameOf(std::uint8_t *frame, std::uint16_t type, const std::uint8_t *payload, std::size_t len) {
    frame[0] = 0x5Au;
    frame[1] = 0xA5u;
    frame[2] = static_cast<std::uint8_t>(type >> 8);
    frame[3] = static_cast<std::uint8_t>(type & 0xFFu);
    frame[4] = static_cast<std::uint8_t>((len >> 24) & 0xFFu);
    frame[5] = static_cast<std::uint8_t>((len >> 16) & 0xFFu);
    frame[6] = static_cast<std::uint8_t>((len >> 8) & 0xFFu);
    frame[7] = static_cast<std::uint8_t>(len & 0xFFu);
    if (len != 0u) {
        std::memcpy(frame + HEADER_LEN, payload, len);
    }
    return HEADER_LEN + len;
}

// The payload of a bulk row: the source 0x1000, the target 0x0123 and the
// most body.
std::uint8_t bulk[4u + BODY];

std::size_t bulkPayload() {
    bulk[0] = 0x10u;
    bulk[1] = 0x00u;
    bulk[2] = 0x01u;
    bulk[3] = 0x23u;
    for (std::size_t at = 0u; at < BODY; ++at) {
        bulk[4u + at] = bodyByte(at);
    }
    return sizeof bulk;
}

// The four frames, each in a buffer of its own: a keepalive, a short row, a
// bulk row and a frame of another type.
std::uint8_t keepaliveFrame[HEADER_LEN];
std::uint8_t shortFrame[HEADER_LEN + sizeof SHORT];
std::uint8_t bulkFrame[PEER_FRAME];
std::uint8_t otherFrame[HEADER_LEN + sizeof OTHER];

void writeFrames() {
    CHECK(frameOf(keepaliveFrame, 1u, nullptr, 0u) == sizeof keepaliveFrame, "a keepalive is its header");
    CHECK(frameOf(shortFrame, 2u, SHORT, sizeof SHORT) == sizeof shortFrame, "a short row");
    CHECK(frameOf(bulkFrame, 3u, bulk, bulkPayload()) == sizeof bulkFrame, "a bulk row of the longest frame");
    CHECK(frameOf(otherFrame, 9u, OTHER, sizeof OTHER) == sizeof otherFrame, "a frame of another type");
}

// What the host's duties were handed.
struct Handed {
    unsigned segments;
    std::uint16_t id;
    std::vector<std::uint8_t> segment;
    unsigned requests;
    std::size_t bodyLen;
    bool bodyWhole;
    bool functional;
};

// The host of the machine: each duty is lent what the machine holds, and keeps
// a copy of what it needs before it returns.
struct ServerHost final : Actions {
    Handed handed{};

    ::SCE::ActionRealization realization() const override {
        return ::SCE::ActionRealization::Performs;
    }

    void segment(std::uint16_t id, ::SCE::Forge::Span<const std::uint8_t> segment) override {
        ++handed.segments;
        handed.id = id;
        handed.segment.assign(segment.begin(), segment.end());
    }

    void request(::SCE::Forge::Span<const std::uint8_t> body, bool functional) override {
        ++handed.requests;
        handed.bodyLen = body.size();
        bool whole = body.size() == BODY;
        for (std::size_t at = 0u; whole && at < body.size(); ++at) {
            whole = body[at] == bodyByte(at);
        }
        handed.bodyWhole = whole;
        handed.functional = functional;
    }
};

// The machine of `host` on a manual clock, started, with the handle of an
// instance of the link it imports, which its host opened and the machine
// claimed, in `instance`.
std::unique_ptr<Machine> serverWithAnInstance(ServerHost &host, sce_slot_index_t &instance) {
    auto sm = std::make_unique<Machine>(host);
    sm->setClock(std::make_shared<::SCE::ManualClock>(0u));
    CHECK(!sm->initialize().has_value(), "the machine starts");
    sm->tick();
    instance = sce_slot_index_none();
    CHECK(sm->openLinkPeer(PEER, &instance) == SCE_LINK_OPENED, "the table holds a first instance");
    sm->tick();
    CHECK(sm->discardedExternalEvents() == 0u, "the machine claims the instance its host opened");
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
            if (hearing.sm->receivePeer(hearing.instance, received, header)) {
                ++hearing.processed;
            } else {
                ++hearing.unprocessed;
            }
            return;
        }
        if (hearing.sm->postPeer(hearing.instance, received, header) == SCE_LINK_POST_TAKEN) {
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

// Hand the link the frame of `len` bytes at `frame`, each event of it to
// the machine as `how` says; how many events the link raised.
std::size_t hand(const std::uint8_t *frame, std::size_t len, Hearing &hearing, Hand how) {
    return Peer::deliver(frame, len, handing(hearing, how), refusing(hearing));
}

// Hand the link the four frames; how many events it raised.
std::size_t fourFrames(Hearing &hearing, Hand how) {
    std::size_t raised = 0u;
    raised += hand(keepaliveFrame, sizeof keepaliveFrame, hearing, how);
    raised += hand(shortFrame, sizeof shortFrame, hearing, how);
    raised += hand(bulkFrame, sizeof bulkFrame, hearing, how);
    raised += hand(otherFrame, sizeof otherFrame, hearing, how);
    return raised;
}

// What the host's duties were handed of the four frames: the short row's id
// and its segment of three bytes, and the bulk row's body whole, at its bound,
// with the `functional` the document states.
void theDutiesWereHandedEachRowsFields(const Handed &handed) {
    static const std::uint8_t SEGMENT[] = {0xAAu, 0xBBu, 0xCCu};
    CHECK(handed.segments == 1u && handed.id == 0x0123u, "the segment's duty is handed the row's id");
    CHECK(handed.segment.size() == sizeof SEGMENT && std::memcmp(handed.segment.data(), SEGMENT, sizeof SEGMENT) == 0,
          "and the segment behind it, whole");
    CHECK(handed.requests == 1u && handed.bodyLen == BODY, "the request's duty is handed the body at its bound");
    CHECK(handed.bodyWhole, "every byte of it, in order");
    CHECK(!handed.functional, "with the functional the document states");
}

// Under the drive, each event a row raises is processed within the link's
// call, and the transition of a short row and of a bulk row hands its duty the
// fields of the row's record; a keepalive and a frame of another type raise
// events no transition takes. Red if a duty's argument reads another field of
// the record, the body is cut at another bound, or a row's `when` holds for
// another type.
void aMachineUnderTheDriveHandsEachRowsFieldsToItsHost() {
    ServerHost host;
    sce_slot_index_t instance;
    auto sm = serverWithAnInstance(host, instance);
    Hearing hearing = hearingOf(*sm, instance);

    CHECK(fourFrames(hearing, Hand::Receive) == 4u, "one event of each frame");
    CHECK(hearing.processed == 4u && hearing.unprocessed == 0u && hearing.refused == 0u, "the machine processed each");
    theDutiesWereHandedEachRowsFields(host.handed);
    CHECK(sm->discardedExternalEvents() == 2u, "the keepalive and the other frame reach no transition");
}

// Off the drive, each event is posted with its record into the machine's
// inbox, and the frames are written over before the machine takes them: the
// duties are handed what the rows carried, which the records own. Red if a
// post keeps a view of the frame rather than its bytes.
void aMachineOffTheDriveHandsEachPostedRowsFieldsToItsHost() {
    ServerHost host;
    sce_slot_index_t instance;
    auto sm = serverWithAnInstance(host, instance);
    Hearing hearing = hearingOf(*sm, instance);

    CHECK(fourFrames(hearing, Hand::Post) == 4u, "one event of each frame");
    CHECK(hearing.taken == 4u && hearing.other == 0u, "the inbox took each");
    CHECK(host.handed.segments == 0u && host.handed.requests == 0u, "no duty is called before the step");
    std::memset(shortFrame, 0xEE, sizeof shortFrame);
    std::memset(bulkFrame, 0xEE, sizeof bulkFrame);
    sm->tick();
    theDutiesWereHandedEachRowsFields(host.handed);
    CHECK(sm->refusedInboxPosts() == 0u, "the inbox refused none");
    CHECK(sm->discardedExternalEvents() == 2u, "the keepalive and the other frame reach no transition");
    writeFrames();
}

// A driver whose world hands the bytes of one stream on in pieces of `piece` bytes.
struct Pieces {
    const std::uint8_t *bytes;
    std::size_t len;
    std::size_t at;
    std::size_t piece;
};

bool piecesRx(void *self, sce_forge_link_rx_frame_t *out) {
    Pieces *pieces = static_cast<Pieces *>(self);
    if (pieces->at >= pieces->len) {
        return false;
    }
    const std::size_t left = pieces->len - pieces->at;
    out->data = pieces->bytes + pieces->at;
    out->len = left < pieces->piece ? left : pieces->piece;
    pieces->at += out->len;
    return true;
}

sce_forge_link_status_t piecesTx(void *self, sce_forge_link_tx_frame_t frame) {
    (void)self;
    (void)frame;
    return SCE_FORGE_LINK_OK;
}

void piecesPoll(void *self, std::uint32_t deadlineUs) {
    (void)self;
    (void)deadlineUs;
}

const sce_forge_link_ops_t PIECES_OPS = {piecesRx, piecesTx, piecesPoll};

// The four frames one after the other, and the slot the link frames them in.
std::uint8_t streamBytes[sizeof keepaliveFrame + sizeof shortFrame + sizeof bulkFrame + sizeof otherFrame];
std::uint8_t peerSlot[PEER_FRAME];

// The four frames as one stream handed on 4096 bytes at a time: the link
// frames each by the length its header states, across the pieces, into a slot
// of the longest frame, and the duties are handed what they are handed a frame
// at a time. Red if the deframer reads the length from another place of the
// header, or a frame of the slot's length is refused as past it.
void theLinkFramesTheStreamAndTheDutiesAreHandedEachRow() {
    std::size_t len = 0u;
    std::memcpy(&streamBytes[len], keepaliveFrame, sizeof keepaliveFrame);
    len += sizeof keepaliveFrame;
    std::memcpy(&streamBytes[len], shortFrame, sizeof shortFrame);
    len += sizeof shortFrame;
    std::memcpy(&streamBytes[len], bulkFrame, sizeof bulkFrame);
    len += sizeof bulkFrame;
    std::memcpy(&streamBytes[len], otherFrame, sizeof otherFrame);
    len += sizeof otherFrame;

    ServerHost host;
    sce_slot_index_t instance;
    auto sm = serverWithAnInstance(host, instance);
    Hearing hearing = hearingOf(*sm, instance);
    Pieces pieces{streamBytes, len, 0u, 4096u};
    sce_forge_link_t driver;
    driver.ops = &PIECES_OPS;
    driver.self = &pieces;
    Peer link(driver);

    CHECK(link.pump(peerSlot, sizeof peerSlot, 0u, handing(hearing, Hand::Receive), refusing(hearing)) == 4u,
          "the stream raises one event of each frame");
    CHECK(hearing.refused == 0u, "the longest frame fits its slot");
    CHECK(hearing.processed == 4u && hearing.unprocessed == 0u, "the machine processed each");
    theDutiesWereHandedEachRowsFields(host.handed);
    CHECK(sm->discardedExternalEvents() == 2u, "the keepalive and the other frame reach no transition");
}

// A row of an instance the host closed reaches no duty: posted before the
// close or handed on after it, its event is discarded where the machine takes
// it. Red if the engine admits a row's event without asking the table.
void aRowOfAClosedInstanceReachesNoDuty() {
    ServerHost host;
    sce_slot_index_t instance;
    auto sm = serverWithAnInstance(host, instance);
    Hearing hearing = hearingOf(*sm, instance);

    CHECK(hand(shortFrame, sizeof shortFrame, hearing, Hand::Post) == 1u, "a short row, posted");
    CHECK(hearing.taken == 1u, "the inbox took it");
    CHECK(sm->closeLinkPeer(instance, SCE_LINK_HOST_PEER), "the host closes the instance");
    sm->tick();
    CHECK(host.handed.segments == 0u, "the posted row reaches no duty");
    CHECK(sm->discardedExternalEvents() == 1u, "its event is discarded, and counted");

    CHECK(hand(bulkFrame, sizeof bulkFrame, hearing, Hand::Receive) == 1u, "a bulk row, under the drive");
    CHECK(host.handed.requests == 0u, "a row handed on after the close reaches no duty either");
    CHECK(sm->discardedExternalEvents() == 2u, "its event is discarded, and counted");
}

}  // namespace

// The seam of sce/contract.h, which the deployment defines (docs/adr/0233,
// D1): this machine claims every instance its host opens, so a report is a
// failure.
extern "C" void _sce_contract_violation(sce_contract_report_t report, std::size_t index) {
    (void)index;
    std::fprintf(stderr, "FAIL contract report %d\n", static_cast<int>(report));
    ++failures;
}

int main() {
    writeFrames();
    aMachineUnderTheDriveHandsEachRowsFieldsToItsHost();
    aMachineOffTheDriveHandsEachPostedRowsFieldsToItsHost();
    theLinkFramesTheStreamAndTheDutiesAreHandedEachRow();
    aRowOfAClosedInstanceReachesNoDuty();
    if (failures != 0) {
        std::fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    std::printf("a C++ machine hands its host the fields of each row: every check passed\n");
    return 0;
}
