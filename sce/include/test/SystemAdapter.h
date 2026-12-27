// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The system adapter: the SUT's side of the mapped ports of a run
// (docs/SCE_TEST_PROFILE.md §12.2, §12.4; docs/adr/0247, D6), and the TestBed
// one is made for.
//
// Shaped after TRI (ES 201 873-5): what makes an adapter and
// SystemAdapter::start() stand where TRI has `triExecuteTestCase` and
// `triMapParam`, SystemAdapter::send() is `triSend`, the inputs of
// SystemAdapter::takeInputsDue() are what `triEnqueueMsg` would enqueue, and
// SystemAdapter::close() is `triEndTestCase`. The run asks for the inputs and is
// not sent them, and each call throws a failure of the test system where it
// could not be carried out, so nothing comes to the run by another way.

#ifndef SCE_CPP_TEST_SYSTEM_ADAPTER_H
#define SCE_CPP_TEST_SYSTEM_ADAPTER_H

#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "test/Clock.h"
#include "test/Configuration.h"
#include "test/Crossing.h"
#include "test/Failure.h"
#include "test/ModuleParameters.h"
#include "test/Port.h"
#include "test/Stop.h"
#include "test/SystemPort.h"

namespace SCE::Test {

/**
 * @brief A system port the test case maps, as its adapter reads it
 *
 * An adapter is written for the type of the port: the message types of its two
 * lists, and the parameters it declares, each of which the `<sce:map>` of the
 * configuration gives a value (docs/SCE_TEST_PROFILE.md §11.3, §11.6).
 */
struct TestBedPort {
    /// The id of the system port, by which the adapter is handed what is sent on
    /// it and says what arrives.
    std::string systemPort;
    /// The port of the component that is mapped to it.
    Endpoint componentPort;
    /// The message types an input on it may have: the `in` list of its type.
    std::vector<PortMessage> inputs;
    /// The message types the test case may send on it: the `out` list.
    std::vector<PortMessage> outputs;
    /// What its map hands over with it, by the names the type of the system port
    /// declares (docs/adr/0247, D12): values of module parameters of the suite
    /// and values the document fixes, one as the other. Each is of the type
    /// declared, and is read as a component reads a module parameter, by the
    /// reader of its type (saved/SavedValues.h: `savedReadUint16`,
    /// `savedReadString`, `savedReadBytes`). No other value of the run is here.
    ModuleParameters values;
};

/**
 * @brief What an adapter is made for: one run of one test case
 *
 * What makes an adapter opens the links that can be open by then, reaches the
 * upper tester and starts what it needs, and it may wait. Where it cannot, it
 * throws a TestSystemFailure, and has ended by itself what it had opened and
 * started: there is no adapter to close.
 */
struct TestBed {
    /// The name of the test case.
    std::string testCase;
    /// The system ports the test case maps, in the order its configuration
    /// declares them.
    std::vector<TestBedPort> ports;
    /// The stop of the run. An adapter that waits keeps a copy, by which it leaves
    /// its waits, the one of its making among them.
    Stop stop;
};

/**
 * @brief The SUT's side of the mapped ports
 *
 * A message of an event schema crosses as its value (ADR 0091 C2); one of a
 * codec type crosses as its octets (docs/adr/0102, section 2.2). The adapter owns
 * the transport.
 *
 * **The calls.** The run makes them on one thread, one after another: start()
 * once, directly before the test case starts; the others while it runs; and
 * close() once and last, for every adapter that was made, however its run ended.
 * After any failure close() is the only call left. A failure is a
 * TestSystemFailure; any other exception is no answer: it leaves the run by its
 * caller, and the adapter it comes from is destroyed and not closed.
 *
 * An adapter that receives on a thread of its own keeps what arrives in a queue,
 * each with the instant its clock gave at the arrival. What it sent itself, and
 * hears because a multicast group is heard on the machine that sends to it, is
 * no input and is left out. Where one port has several peers, the address of a
 * peer is a part of the message's type, or each peer has a port.
 *
 * **A real clock and a virtual one.** An adapter of a real link says Clock::real()
 * and waits in nextInput(), the one place where it waits; a RealClock is the
 * clock for it (sce/include/test/RealClock.h). A trace player says
 * Clock::virtualTime() and waits nowhere, so a recorded trace replays to the same
 * run (docs/SCE_TEST_PROFILE.md §3.1).
 *
 * **A failure.** What the system under test does to a link is its behaviour and no
 * failure (AdapterFailure): it is the input the suite declares for it, or none. A
 * failure that arises between two calls is thrown from the next one; an adapter
 * that holds inputs and a failure hands over the inputs first.
 *
 * **A stop.** Whenever the adapter has answered, but for a send() and for close(),
 * the run looks for the stop before it looks at the answer. So an adapter that a
 * stop wakes (Stop::onStop()) may answer anything, at once, a failure included.
 */
class SystemAdapter {
public:
    virtual ~SystemAdapter() = default;

    /// Starts the clock, whose `NOW` is 0 here, and answers what moves it. Only
    /// then does the adapter let what arrives be read, since each arrival is
    /// stamped by the clock. It may wait before it starts the clock, and not
    /// after.
    ///
    /// What had arrived on a stream before the clock started is an input at 0,
    /// since a stream that loses its beginning can no longer be divided into
    /// messages; a datagram that had is not of this test case and is dropped.
    ///
    /// A failure ends the run before the test case starts.
    virtual Clock start() = 0;

    /// A component sent a message on a port mapped to @p systemPort, which crosses
    /// as @p crossing. The message is then the adapter's to deliver: it returns
    /// without waiting for the peer, and one that would have to wait, for a link
    /// to open or for a peer to read, has a thread that writes.
    ///
    /// A message to a link the system under test has closed, or refuses, was
    /// taken: that it did not go out is what the system under test did.
    ///
    /// After a failure the message has not crossed, though the test case sent it
    /// and its `message-sent` stands. The run ends at the next boundary of a
    /// round, and hands the adapter none of the messages sent until then.
    virtual void send(const std::string &systemPort, const Crossing &crossing, Instant now) = 0;

    /// The instant of the next input not yet taken, asked when no branch can fire
    /// at `NOW`. @p until is the instant of the next timer expiry or of the guard,
    /// whichever is first, and none where neither runs.
    ///
    /// On a real clock this waits until an input arrives, @p until has come or the
    /// stop is raised, and answers the instant the input arrived at, or none. That
    /// instant may be before `NOW`, of an input read late: `NOW` does not go back,
    /// and the input is taken at it.
    ///
    /// On a virtual clock it waits for nothing and answers the instant of the next
    /// input whatever @p until is, or none where no more will come.
    ///
    /// None with @p until none says that nothing will come any more, which ends the
    /// test case with `error`, as one that can never end.
    virtual std::optional<Instant> nextInput(std::optional<Instant> until) = 0;

    /// Every input that arrived at or before @p now, in the order of arrival, each
    /// with the system port it arrives on, asked at the start of each round. It
    /// does not wait: on a real clock @p now has come.
    virtual std::vector<std::pair<std::string, Crossing>> takeInputsDue(Instant now) = 0;

    /// Closes the links, ends the processes the adapter started and waits until
    /// they are gone, and completes its recording. It may wait.
    ///
    /// Its failure outranks a verdict and a stop: a recorder that lost its
    /// recording as it closed has failed, whatever the test case came to. Where
    /// the run had failed already, the first failure stands
    /// (FailedRun::closeFailure).
    virtual void close() = 0;
};

/// Makes the system adapter of one test case, a fresh one for each, so that no
/// case sees another's trace; throws a TestSystemFailure where it cannot
/// (TestBed).
using AdapterFactory = std::function<std::unique_ptr<SystemAdapter>(const TestBed &)>;

}  // namespace SCE::Test

#endif  // SCE_CPP_TEST_SYSTEM_ADAPTER_H
