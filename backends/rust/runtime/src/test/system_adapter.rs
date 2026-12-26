// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The system adapter: the SUT's side of the mapped ports of a run
//! (docs/SCE_TEST_PROFILE.md §12.2, §12.4; docs/adr/0247, D6), and the
//! [`TestBed`] one is made for.
//!
//! Shaped after TRI (ES 201 873-5): what makes an adapter and
//! [`SystemAdapter::start`] stand where TRI has `triExecuteTestCase` and
//! `triMapParam`, [`SystemAdapter::send`] is `triSend`, the inputs of
//! [`SystemAdapter::take_inputs_due`] are what `triEnqueueMsg` would enqueue, and
//! [`SystemAdapter::close`] is `triEndTestCase`. The run asks for the inputs and
//! is not sent them, and each call answers with a failure of the test system
//! where it could not be carried out, so nothing comes to the run by another
//! way.

use super::clock::Clock;
use super::crossing::Crossing;
use super::failure::TestSystemFailure;
use super::module_parameters::ModuleParameters;
use super::port::Instant;
use super::run::Endpoint;
use super::stop::Stop;
use super::system_port::PortMessage;

/// What an adapter is made for: one run of one test case.
///
/// What makes an adapter opens the links that can be open by then, reaches the
/// upper tester and starts what it needs, and it may wait. Where it cannot, it
/// answers with a failure, and has ended by itself what it had opened and
/// started: there is no adapter to close.
#[derive(Clone, Debug)]
pub struct TestBed {
    /// The name of the test case.
    pub test_case: String,
    /// The system ports the test case maps, in the order its configuration
    /// declares them.
    pub ports: Vec<TestBedPort>,
    /// The stop of the run. An adapter that waits keeps a clone, by which it
    /// leaves its waits, the one of its making among them.
    pub stop: Stop,
}

/// A system port the test case maps, as its adapter reads it.
///
/// An adapter is written for the type of the port: the message types of its two
/// lists, and the parameters it declares, each of which the `<sce:map>` of the
/// configuration gives a value (docs/SCE_TEST_PROFILE.md §11.3, §11.6).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestBedPort {
    /// The id of the system port, by which the adapter is handed what is sent
    /// on it and says what arrives.
    pub system_port: String,
    /// The port of the component that is mapped to it.
    pub component_port: Endpoint,
    /// The message types an input on it may have: the `in` list of its type.
    pub inputs: Vec<PortMessage>,
    /// The message types the test case may send on it: the `out` list.
    pub outputs: Vec<PortMessage>,
    /// What its map hands over with it, by the names the type of the system
    /// port declares (docs/adr/0247, D12): values of module parameters of the
    /// suite and values the document fixes, one as the other. Each is of the
    /// type declared, and is read as a component reads a module parameter: a
    /// text, a number or a truth value by
    /// [`crate::saved_state::SavedValue::from_saved`], and a byte string by
    /// [`crate::saved_state::latin1_bytes`]. No other value of the run is
    /// here, and printed they are their names alone, since one may be a secret.
    pub values: ModuleParameters,
}

/// Makes the system adapter of one test case, or says why it cannot: what the
/// program of a suite is given to run its test cases against a real system
/// ([`super::runner::main_with`]).
pub type AdapterFactory = dyn Fn(&TestBed) -> Result<Box<dyn SystemAdapter>, TestSystemFailure>;

/// The SUT's side of the mapped ports.
///
/// A message of an event schema crosses as its value (ADR 0091 C2); one of a
/// codec type crosses as its octets, which the run decodes and encodes with the
/// codec door of the configuration (docs/adr/0102, section 2.2). The adapter
/// owns the transport.
///
/// # The calls
///
/// The run makes them on one thread, one after another: [`start`] once, directly
/// before the test case starts; the others while it runs; and [`close`] once and
/// last, for every adapter that was made, however its run ended. After any
/// failure `close` is the only call left. A panic is no answer: the adapter it
/// comes from is dropped and not closed.
///
/// An adapter that receives on a thread of its own keeps what arrives in a
/// queue, each with the instant its clock gave at the arrival. What it sent
/// itself, and hears because a multicast group is heard on the machine that
/// sends to it, is no input and is left out. Where one port has several peers,
/// the address of a peer is a part of the message's type, or each peer has a
/// port.
///
/// # A real clock and a virtual one
///
/// An adapter of a real link says [`Clock::Real`] and waits in [`next_input`],
/// the one place where it waits; a [`super::RealClock`] is the clock for it. A
/// trace player says [`Clock::Virtual`] and waits nowhere, so a recorded trace
/// replays to the same run (docs/SCE_TEST_PROFILE.md §3.1).
///
/// # A failure
///
/// What the system under test does to a link is its behaviour and no failure
/// ([`super::AdapterFailure`]): it is the input the suite declares for it, or
/// none. A failure that arises between two calls is the answer to the next one;
/// an adapter that holds inputs and a failure hands over the inputs first.
///
/// # A stop
///
/// Whenever the adapter has answered, but for a `send` and for `close`, the run
/// looks for the stop before it looks at the answer. So an adapter that a stop
/// wakes ([`Stop::on_stop`]) may answer anything, at once.
///
/// `Send` because the run's state, which holds it, is shared with the
/// components' host processors (see [`super::TestCaseRun`]).
///
/// [`start`]: SystemAdapter::start
/// [`next_input`]: SystemAdapter::next_input
/// [`close`]: SystemAdapter::close
pub trait SystemAdapter: Send {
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
    fn start(&mut self) -> Result<Clock, TestSystemFailure>;

    /// A component sent a message on a port mapped to `system_port`, which
    /// crosses as `crossing`. The message is then the adapter's to deliver: it
    /// answers without waiting for the peer, and one that would have to wait,
    /// for a link to open or for a peer to read, has a thread that writes.
    ///
    /// A message to a link the system under test has closed, or refuses, was
    /// taken: that it did not go out is what the system under test did.
    ///
    /// After a failure the message has not crossed, though the test case sent
    /// it and its `message-sent` stands. The run ends at the next boundary of a
    /// round, and hands the adapter none of the messages sent until then.
    fn send(
        &mut self,
        system_port: &str,
        crossing: &Crossing,
        now: Instant,
    ) -> Result<(), TestSystemFailure>;

    /// The instant of the next input not yet taken, asked when no branch can
    /// fire at `NOW`. `until` is the instant of the next timer expiry or of the
    /// guard, whichever is first, and none where neither runs.
    ///
    /// On a real clock this waits until an input arrives, `until` has come or
    /// the stop is raised, and answers the instant the input arrived at, or
    /// none. That instant may be before `NOW`, of an input read late: `NOW` does
    /// not go back, and the input is taken at it.
    ///
    /// On a virtual clock it waits for nothing and answers the instant of the
    /// next input whatever `until` is, or none where no more will come.
    ///
    /// None with `until` none says that nothing will come any more, which ends
    /// the test case with `error`, as one that can never end.
    fn next_input(&mut self, until: Option<Instant>) -> Result<Option<Instant>, TestSystemFailure>;

    /// Every input that arrived at or before `now`, in the order of arrival,
    /// each with the system port it arrives on, asked at the start of each
    /// round. It does not wait: on a real clock `now` has come.
    fn take_inputs_due(
        &mut self,
        now: Instant,
    ) -> Result<Vec<(String, Crossing)>, TestSystemFailure>;

    /// Closes the links, ends the processes the adapter started and waits until
    /// they are gone, and completes its recording. It may wait.
    ///
    /// Its failure outranks a verdict and a stop: a recorder that lost its
    /// recording as it closed has failed, whatever the test case came to. Where
    /// the run had failed already, the first failure stands
    /// ([`super::FailedRun::close_failure`]).
    fn close(self: Box<Self>) -> Result<(), TestSystemFailure>;
}
