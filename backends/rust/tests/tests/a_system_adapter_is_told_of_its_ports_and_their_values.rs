// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// What makes the system adapter of a generated test case is told of the system
// ports the test case maps (docs/SCE_TEST_PROFILE.md §11.3, §11.6, §12.4;
// docs/adr/0247, D6 and D12): the component port behind each, the message types
// of its two lists, and what its map hands over, values of the suite's module
// parameters and values the configuration fixes. Two suites have such maps:
// `link_suite` (`sce-build/tests/fixtures/ttcn3_export/`), whose two ports are of
// one type and get each value from the other place, and `bench_suite`
// (`sce-build/tests/fixtures/test_profile/bench/`), whose values nobody but the
// one who runs it knows. The suites and their configurations are what
// sce-codegen writes into `src/integration/static_datamodel/` (the crate's build
// script, tree `rust-static-datamodel`); only the system adapter, which plays the
// system under test, is written here.

use sce_rust_runtime::saved_state::{latin1_bytes, SavedValue, StateRefusal};
use sce_rust_runtime::test::{
    canonical, run_suite, AdapterFailure, CaseResult, Clock, Crossing, Duration, Endpoint,
    Features, GivenValues, InputReader, Instant, Misfit, PortMessage, SystemAdapter, TestBed,
    TestBedPort, TestSystemFailure, TracePayload, ValueMisfit, Verdict,
};
use sce_rust_scenarios::integration::static_datamodel::{
    answering_configuration, bench_suite, link_configuration, link_suite,
};

/// How long the system under test takes to answer.
const ANSWER_DELAY: Duration = 500;

/// A system under test on one system port: it says `answer` ANSWER_DELAY after
/// the test case starts, and again as long after each message it is sent.
struct Device {
    port: String,
    answer: Box<dyn Fn() -> Crossing + Send>,
    due: Vec<Instant>,
}

impl Device {
    /// The device behind `port`, whose answer is the message of the type
    /// `type_name` that `fields` holds, read by `reader`, the input reader of
    /// the test case's configuration.
    fn behind(
        port: &TestBedPort,
        reader: InputReader,
        type_name: &'static str,
        fields: sce_rust_runtime::json::Value,
    ) -> Self {
        let system_port = port.system_port.clone();
        let payload = TracePayload::Value(fields);
        Device {
            port: port.system_port.clone(),
            answer: Box::new(move || {
                reader(&system_port, type_name, &payload).expect("the port takes the message")
            }),
            due: vec![ANSWER_DELAY],
        }
    }
}

impl SystemAdapter for Device {
    fn start(&mut self) -> Result<Clock, TestSystemFailure> {
        Ok(Clock::Virtual)
    }

    fn send(
        &mut self,
        system_port: &str,
        _crossing: &Crossing,
        now: Instant,
    ) -> Result<(), TestSystemFailure> {
        assert_eq!(system_port, self.port);
        self.due.push(now + ANSWER_DELAY);
        Ok(())
    }

    fn next_input(
        &mut self,
        _until: Option<Instant>,
    ) -> Result<Option<Instant>, TestSystemFailure> {
        Ok(self.due.iter().min().copied())
    }

    fn take_inputs_due(
        &mut self,
        now: Instant,
    ) -> Result<Vec<(String, Crossing)>, TestSystemFailure> {
        let (come, later): (Vec<Instant>, Vec<Instant>) =
            self.due.drain(..).partition(|at| *at <= now);
        self.due = later;
        Ok(come
            .iter()
            .map(|_| (self.port.clone(), (self.answer)()))
            .collect())
    }

    fn close(self: Box<Self>) -> Result<(), TestSystemFailure> {
        Ok(())
    }
}

/// What the adapter of a port of the type `link_port` reads of the values its
/// map hands over, each as the type the port type declares.
#[derive(Debug, PartialEq, Eq)]
struct Link {
    address: String,
    key: Vec<u8>,
    opened_by: String,
    attempts: u8,
}

impl Link {
    fn of(port: &TestBedPort) -> Result<Self, StateRefusal> {
        let values = &port.values;
        Ok(Link {
            address: String::from_saved(values.of("link_address")?, "link_address")?,
            key: latin1_bytes(values.of("link_key")?, "link_key")?,
            opened_by: String::from_saved(values.of("opened_by")?, "opened_by")?,
            attempts: u8::from_saved(values.of("attempts")?, "attempts")?,
        })
    }
}

/// The port `system_port` of `bed`, whose test case maps it.
fn port<'b>(bed: &'b TestBed, system_port: &str) -> &'b TestBedPort {
    bed.ports
        .iter()
        .find(|port| port.system_port == system_port)
        .unwrap_or_else(|| panic!("the test case maps '{system_port}': {bed:?}"))
}

/// The verdict of each test case of `results`, by name, in the suite's order.
fn verdicts(results: &[CaseResult]) -> Vec<(&str, Option<Verdict>)> {
    results
        .iter()
        .map(|case| (case.test_case.as_str(), case.verdict()))
        .collect()
}

/// docs/adr/0247, D12: two system ports of one type are mapped with a value of
/// each parameter the type declares, one from a module parameter where the
/// other has it from the document, and each port has its own. A value of a
/// module parameter is the one given, or its default. The adapter reads them
/// by the names the type declares, and a value of either origin alike.
#[test]
fn each_port_has_the_values_its_own_map_hands_over() {
    let mut given = GivenValues::default();
    given.give("device_address", canonical::text("bench-3"));
    given.give("access_key", canonical::bytes(&[0xde, 0xad, 0x00, 0xff]));
    given.give("second_attempts", canonical::integer(5_u8));
    let mut beds: Vec<TestBed> = Vec::new();
    let results = run_suite(
        &link_suite::suite(),
        &Features::default(),
        |bed: &TestBed| -> Result<Box<dyn SystemAdapter>, TestSystemFailure> {
            beds.push(bed.clone());
            Ok(Box::new(Device::behind(
                port(bed, "second"),
                link_configuration::input,
                "link_report",
                canonical::record([("up", Some(canonical::boolean(true)))]),
            )))
        },
        &given,
    )
    .expect("the suite takes the values");
    assert_eq!(verdicts(&results), [("link_case", Some(Verdict::Pass))]);
    let [bed] = beds.as_slice() else {
        panic!("one test case has one test bed: {beds:?}");
    };
    let mapped: Vec<(&str, &Endpoint)> = bed
        .ports
        .iter()
        .map(|port| (port.system_port.as_str(), &port.component_port))
        .collect();
    assert_eq!(
        mapped,
        [
            ("first", &Endpoint::new("mtc", "sut")),
            ("second", &Endpoint::new("listener", "own")),
        ]
    );
    for port in &bed.ports {
        assert_eq!(port.inputs, [PortMessage::value("link_report")]);
        assert!(port.outputs.is_empty(), "{:?}", port.outputs);
        assert_eq!(port.values.values().len(), 4);
    }
    assert_eq!(
        Link::of(port(bed, "first")),
        Ok(Link {
            address: "bench-3".to_string(),
            key: vec![0xde, 0xad, 0x00, 0xff],
            opened_by: "tester".to_string(),
            attempts: 3,
        })
    );
    assert_eq!(
        Link::of(port(bed, "second")),
        Ok(Link {
            address: "the \"second\" link".to_string(),
            key: vec![0x0a, 0x0b, 0x0c, 0x0d],
            opened_by: "device".to_string(),
            attempts: 5,
        })
    );
}

/// docs/adr/0247, D6: the test cases of a suite are run against the device
/// whoever runs them names: what makes the adapter reads the address from the
/// test bed, and where nothing is there it says so, and the test cases have no
/// verdict. The module parameters the components alone read are not told it.
#[test]
fn a_suite_is_run_against_the_device_its_address_names() {
    let run = |address: &str| {
        let mut given = GivenValues::default();
        given.give("device_address", canonical::text(address));
        given.give("access_key", canonical::bytes(&[7; 16]));
        run_suite(
            &bench_suite::suite(),
            &Features::from(["retry".to_string()]),
            |bed: &TestBed| -> Result<Box<dyn SystemAdapter>, TestSystemFailure> {
                let sut = port(bed, "sut");
                assert_eq!(sut.component_port, Endpoint::new("mtc", "sut"));
                assert_eq!(sut.inputs, [PortMessage::value("mode_report")]);
                assert_eq!(
                    sut.outputs,
                    [
                        PortMessage::value("mode_request"),
                        PortMessage::value("wake_request"),
                    ]
                );
                let names: Vec<&str> = sut.values.values().keys().map(String::as_str).collect();
                assert_eq!(names, ["link_address", "link_key"]);
                let address = sut
                    .values
                    .of("link_address")
                    .and_then(|value| String::from_saved(value, "link_address"))
                    .expect("the map gives the address");
                if address != "bench-3" {
                    return Err(TestSystemFailure::new(
                        AdapterFailure::TestLinkUnavailable,
                        "no device is there",
                    )
                    .on("sut"));
                }
                Ok(Box::new(Device::behind(
                    sut,
                    answering_configuration::input,
                    "mode_report",
                    canonical::record([("reported", Some(canonical::enumerated("idle")))]),
                )))
            },
            &given,
        )
        .expect("the suite takes the values")
    };
    assert_eq!(
        verdicts(&run("bench-3")),
        [
            ("answers_in_time", Some(Verdict::Pass)),
            ("retries_once", Some(Verdict::Pass)),
        ]
    );
    assert_eq!(
        verdicts(&run("bench-4")),
        [("answers_in_time", None), ("retries_once", None)],
        "a link the test bed could not open is no verdict"
    );
}

/// §12.4, docs/adr/0247, D4: a module parameter only a map reads has to have a
/// value before any test case runs, as one a component reads has; the others of
/// the suite have a default.
#[test]
fn a_suite_whose_test_bed_nobody_named_is_not_run() {
    let refusals = run_suite(
        &bench_suite::suite(),
        &Features::default(),
        |bed: &TestBed| -> Result<Box<dyn SystemAdapter>, TestSystemFailure> {
            panic!("no adapter is made: {bed:?}");
        },
        &GivenValues::default(),
    )
    .expect_err("nobody said where the device is");
    let refused: Vec<(&str, Misfit)> = refusals
        .all()
        .iter()
        .map(|refusal| (refusal.name.as_str(), refusal.misfit))
        .collect();
    let missing = Misfit::ModuleParameter(ValueMisfit::Missing);
    assert_eq!(
        refused,
        [("device_address", missing), ("access_key", missing)]
    );
}
