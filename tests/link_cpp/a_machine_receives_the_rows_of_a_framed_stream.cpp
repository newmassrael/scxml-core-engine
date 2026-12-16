// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A C++ machine that receives the rows of a stream its framer's header frames
// (docs/adr/0233, D4 and D5), held to what the C11 lane's test of the same
// document holds (backends/c/tests/integration/test_a_machine_receives_the_rows_of_its_links.c,
// its link_events_reader cases).
//
// link_events_reader imports the link link_events_stream as `stream`, whose frame
// is an eight-byte header and the payload whose length the header states. A
// frame of payload type 1 is a keepalive, which the machine counts; one of
// payload type 2 is a message, an address and a body, of which the machine
// keeps the address and a copy of the body. The host opens an instance and
// hands the link its frames: whole, under the drive and posted, and as a
// stream the link reads in pieces and frames by the length each header states.
// That a body reaches the machine as a view of the frame, copied by no one, is
// the lent slot's, which docs/adr/0233, D9 step 2 holds.
//
// Standard headers alone, besides what the generation wrote and the headers it
// includes (docs/adr/0233, D1 and D2): it is compiled by the toolchain gates of
// D3 as it is here.

#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <memory>

#include "common/SceClock.h"
#include "link_events_reader_sm.h"
#include "link_events_stream.h"

namespace {

namespace G = ::SCE::Generated;
using Machine = G::link_events_reader::link_events_reader;
using Stream = G::LinkEventsStream::LinkEventsStream;
using Received = G::LinkEventsStream::Received;
using Refusal = G::LinkEventsStream::Refusal;
using Header = G::StreamHeaderFrame::StreamHeaderFrame;

int failures = 0;

void check(bool held, const char *what, int line) {
    if (!held) {
        ++failures;
        std::fprintf(stderr, "FAIL %s:%d %s\n", __FILE__, line, what);
    }
}

#define CHECK(cond, what) check((cond), (what), __LINE__)

// The facts of an instance of the stream the host opens.
const sce_link_opened_t STREAM = {64u, 60u, true, true};

// A body with a zero byte in it, which a holder that counted it as a text
// would cut short.
const std::uint8_t BODY[3] = {0xAAu, 0x00u, 0xCCu};

// The frame of a keepalive: a header of payload type 1 and no payload.
const std::uint8_t KEEPALIVE[8] = {0x5Au, 0xA5u, 0x00u, 0x01u, 0x00u, 0x00u, 0x00u, 0x00u};

// A frame of the stream's protocol into `frame` of thirteen bytes: the eight
// bytes of its header, of payload type 2 and a payload of five bytes, then the
// message's address and the three bytes of `BODY`.
void messageFrame(std::uint8_t frame[13], std::uint16_t address) {
    static const std::uint8_t HEADER[8] = {0x5Au, 0xA5u, 0x00u, 0x02u, 0x00u, 0x00u, 0x00u, 0x05u};
    std::memcpy(frame, HEADER, sizeof HEADER);
    frame[8] = static_cast<std::uint8_t>(address >> 8);
    frame[9] = static_cast<std::uint8_t>(address & 0xFFu);
    std::memcpy(&frame[10], BODY, sizeof BODY);
}

// The machine on a manual clock, started, with the handle of an instance of
// the link it imports, which its host opened, in `instance`.
std::unique_ptr<Machine> readerWithAnInstance(sce_slot_index_t &instance) {
    auto sm = std::make_unique<Machine>();
    sm->setClock(std::make_shared<::SCE::ManualClock>(0u));
    CHECK(!sm->initialize().has_value(), "the machine starts");
    sm->tick();
    instance = sce_slot_index_none();
    CHECK(sm->openLinkStream(STREAM, &instance) == SCE_LINK_OPENED, "the table holds a first instance");
    sm->tick();
    return sm;
}

// Whether `body` holds the three bytes of `BODY`, the zero byte and the byte after it.
template <typename Bytes> bool holdsBody(const Bytes &body) {
    if (body.size() != sizeof BODY) {
        return false;
    }
    for (std::size_t at = 0u; at < sizeof BODY; ++at) {
        if (static_cast<std::uint8_t>(body[at]) != BODY[at]) {
            return false;
        }
    }
    return true;
}

// What the machine keeps of the one message: its address, and a copy of its
// body, whole.
void holdsTheMessage(const Machine &sm) {
    CHECK(sm.messages() == 1u && sm.address() == 0x0123u, "the machine took the message and its address");
    CHECK(holdsBody(sm.body()), "and its body, the zero byte and the byte after it");
}

// What the rows of the stream were handed to, and what the machine answered.
struct Reading {
    Machine *sm;
    sce_slot_index_t instance;
    unsigned processed;
    unsigned unprocessed;
    unsigned taken;
    unsigned other;
    unsigned refused;
};

Reading readingOf(Machine &sm, sce_slot_index_t instance) {
    Reading reading{};
    reading.sm = &sm;
    reading.instance = instance;
    return reading;
}

// How the link hands a row to the machine: under the drive, processed within
// the call, or off it, posted with its record.
enum class Hand { Receive, Post };

// The function the link hands each row's event to, `how` says.
auto handing(Reading &reading, Hand how) {
    return [&reading, how](const Received &received, const Header &header) {
        if (how == Hand::Receive) {
            if (reading.sm->receiveStream(reading.instance, received, header)) {
                ++reading.processed;
            } else {
                ++reading.unprocessed;
            }
            return;
        }
        if (reading.sm->postStream(reading.instance, received, header) == SCE_LINK_POST_TAKEN) {
            ++reading.taken;
        } else {
            ++reading.other;
        }
    };
}

// The function the link hands each refusal to.
auto refusing(Reading &reading) {
    return [&reading](const Refusal &refusal) {
        (void)refusal;
        ++reading.refused;
    };
}

// Under the drive, a whole frame of a message reaches the machine within the
// call, which keeps its address and a copy of its body; the frame written over
// after it changes nothing the machine holds. A keepalive, which carries the
// framer's own value, is taken as any other event. Red if the row's `when` holds
// for another type, the decode reads the address or the body at another
// offset, or the machine holds a view of the frame past the call.
void aMachineUnderTheDriveKeepsTheMessageAFrameCarries() {
    std::uint8_t frame[13];
    sce_slot_index_t instance;
    auto sm = readerWithAnInstance(instance);
    Reading reading = readingOf(*sm, instance);
    messageFrame(frame, 0x0123u);

    CHECK(Stream::deliver(frame, sizeof frame, handing(reading, Hand::Receive), refusing(reading)) == 1u,
          "the frame raises its message");
    CHECK(reading.processed == 1u && reading.unprocessed == 0u && reading.refused == 0u, "the machine processed it");
    holdsTheMessage(*sm);
    std::memset(frame, 0xEE, sizeof frame);
    holdsTheMessage(*sm);

    CHECK(Stream::deliver(KEEPALIVE, sizeof KEEPALIVE, handing(reading, Hand::Receive), refusing(reading)) == 1u,
          "a keepalive raises its event");
    CHECK(reading.processed == 2u && sm->keepalives() == 1u, "which the machine counted");
    CHECK(sm->discardedExternalEvents() == 0u, "a transition took each event");
}

// Off the drive, the frame is the link's again before the machine takes the
// event: the post keeps what the row carries, and the body reaches the machine
// whole though the frame was written over before the step. Red if the post
// keeps a view of the frame rather than its bytes.
void aMachineOffTheDriveKeepsAPostedMessageWhole() {
    std::uint8_t frame[13];
    sce_slot_index_t instance;
    auto sm = readerWithAnInstance(instance);
    Reading reading = readingOf(*sm, instance);
    messageFrame(frame, 0x0123u);

    CHECK(Stream::deliver(frame, sizeof frame, handing(reading, Hand::Post), refusing(reading)) == 1u,
          "the frame raises its message");
    CHECK(reading.taken == 1u && reading.other == 0u, "the inbox took it");
    CHECK(sm->messages() == 0u, "nothing is taken before the step");
    std::memset(frame, 0xEE, sizeof frame);
    sm->tick();
    holdsTheMessage(*sm);
    CHECK(sm->discardedExternalEvents() == 0u, "and nothing was discarded");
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

// A stream of a keepalive, a message, a frame whose header states a payload
// past the slot, and a keepalive, handed on three bytes at a time: the link
// frames each by the length its header states, across the pieces, refuses the
// long one as oversize without losing where the next starts, and hands the
// other three to the machine. Red if the deframer reads the length from
// another place of the header, counts the header in it twice, or loses the
// frames after the long one.
void theLinkFramesAStreamInPiecesByTheLengthEachHeaderStates() {
    // A header of payload type 2 whose payload of 61 bytes is past the slot of
    // 64 bytes with the header's eight.
    static const std::uint8_t LONG_HEADER[8] = {0x5Au, 0xA5u, 0x00u, 0x02u, 0x00u, 0x00u, 0x00u, 61u};
    std::uint8_t bytes[sizeof KEEPALIVE * 2u + 13u + sizeof LONG_HEADER + 61u];
    std::size_t len = 0u;
    std::memcpy(&bytes[len], KEEPALIVE, sizeof KEEPALIVE);
    len += sizeof KEEPALIVE;
    messageFrame(&bytes[len], 0x0123u);
    len += 13u;
    std::memcpy(&bytes[len], LONG_HEADER, sizeof LONG_HEADER);
    len += sizeof LONG_HEADER;
    std::memset(&bytes[len], 0x11, 61u);
    len += 61u;
    std::memcpy(&bytes[len], KEEPALIVE, sizeof KEEPALIVE);
    len += sizeof KEEPALIVE;

    sce_slot_index_t instance;
    auto sm = readerWithAnInstance(instance);
    Reading reading = readingOf(*sm, instance);
    Pieces pieces{bytes, len, 0u, 3u};
    sce_forge_link_t driver;
    driver.ops = &PIECES_OPS;
    driver.self = &pieces;
    Stream link(driver);
    std::uint8_t slot[64];

    CHECK(link.pump(slot, sizeof slot, 0u, handing(reading, Hand::Receive), refusing(reading)) == 3u,
          "the stream raises a keepalive, a message and a keepalive");
    CHECK(reading.refused == 1u, "the frame past the slot is refused");
    CHECK(reading.processed == 3u && reading.unprocessed == 0u, "the machine processed the other three");
    holdsTheMessage(*sm);
    CHECK(sm->keepalives() == 2u, "and counted both keepalives");
    CHECK(sm->discardedExternalEvents() == 0u, "a transition took each event");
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
    aMachineUnderTheDriveKeepsTheMessageAFrameCarries();
    aMachineOffTheDriveKeepsAPostedMessageWhole();
    theLinkFramesAStreamInPiecesByTheLengthEachHeaderStates();
    if (failures != 0) {
        std::fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    std::printf("a C++ machine receives the rows of a framed stream: every check passed\n");
    return 0;
}
