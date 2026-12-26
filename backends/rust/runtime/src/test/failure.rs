// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The failures of the test system (docs/adr/0247, D6; docs/SCE_TEST_PROFILE.md
//! §12.4): what keeps a run from being carried out on this test bed, and says
//! nothing of the test case nor of the system under test. A run that meets one
//! has no verdict.
//!
//! A system adapter answers with a [`TestSystemFailure`], whose class is one an
//! adapter can state ([`AdapterFailure`]). A run that failed says its
//! [`RunFailure`], whose class ([`FailureClass`]) is the adapter's or one the
//! runtime states itself. The classes are closed and a program reads them; what
//! a class cannot say, the `detail` does, in the words of who states it.

use std::fmt;

/// The class of a failure an adapter states.
///
/// What the system under test does to a link is its behaviour and no failure: a
/// close, a reset, a refusal in the middle of a run, or nothing at all. An
/// adapter hands it over as the input the suite declares for it, or as none.
/// What the test bed itself cannot do is a failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdapterFailure {
    /// The upper tester did not answer, so the test case cannot start.
    UpperTesterUnreachable,
    /// The connection to the upper tester broke before the test case ended,
    /// whoever ended it.
    UpperTesterLost,
    /// A link to the system under test cannot be opened, and the test bed is
    /// why: the address is in use, there is no such interface, no route or no
    /// permission; or the connection is refused before the test case has
    /// started.
    TestLinkUnavailable,
    /// The part of the test bed that records the octets failed, while it
    /// recorded or as it closed.
    RecorderFailed,
    /// Some of what the adapter was to observe is lost, a buffer that was full
    /// among the causes, so the absence of a message can no longer be judged.
    ObservationIncomplete,
    /// Any other failure of the adapter, among them a message that asks it for
    /// something it does not know.
    AdapterFailed,
}

impl AdapterFailure {
    /// The name a program reads the class by.
    pub fn name(self) -> &'static str {
        match self {
            AdapterFailure::UpperTesterUnreachable => "upper-tester-unreachable",
            AdapterFailure::UpperTesterLost => "upper-tester-lost",
            AdapterFailure::TestLinkUnavailable => "test-link-unavailable",
            AdapterFailure::RecorderFailed => "recorder-failed",
            AdapterFailure::ObservationIncomplete => "observation-incomplete",
            AdapterFailure::AdapterFailed => "adapter-failed",
        }
    }
}

/// What a system adapter answers a call with that it cannot carry out
/// ([`super::SystemAdapter`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestSystemFailure {
    /// Its class.
    pub class: AdapterFailure,
    /// The system port it is of, where it is of one.
    pub system_port: Option<String>,
    /// Words for a person, never empty.
    pub detail: String,
}

impl TestSystemFailure {
    /// A failure of the class `class` and of no one system port.
    pub fn new(class: AdapterFailure, detail: impl Into<String>) -> Self {
        TestSystemFailure {
            class,
            system_port: None,
            detail: detail.into(),
        }
    }

    /// This failure, as one of the system port `system_port`.
    pub fn on(self, system_port: impl Into<String>) -> Self {
        TestSystemFailure {
            system_port: Some(system_port.into()),
            ..self
        }
    }
}

/// The class of the failure a run ended by.
///
/// Those the runtime states are its own and gain members as it finds more to
/// state, so a reader has an answer for a class it does not know: the run
/// failed, and its `detail` says how.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum FailureClass {
    /// The system adapter stated it, or what made the adapter.
    Adapter(AdapterFailure),
    /// The trace to replay is not one of the test case: there is none, it is
    /// another suite's or another test case's, or an input of it does not fit
    /// the test case's configuration (docs/SCE_TTCN3_LANE.md §10.2).
    TraceUnfit,
    /// The program has no system adapter, and was given no trace to replay in
    /// place of one.
    AdapterMissing,
    /// Whoever is to read what the run says did not take it, and the bound of
    /// what may wait was reached (docs/adr/0247, D9).
    FramesNotTaken,
    /// While the test case ran, the test manager wrote a line that is no stop
    /// (docs/adr/0247, D5).
    RequestBroken,
    /// The program met a fault of its own that its main caught: a panic.
    ProgramFault,
}

impl FailureClass {
    /// The name a program reads the class by.
    pub fn name(self) -> &'static str {
        match self {
            FailureClass::Adapter(class) => class.name(),
            FailureClass::TraceUnfit => "trace-unfit",
            FailureClass::AdapterMissing => "adapter-missing",
            FailureClass::FramesNotTaken => "frames-not-taken",
            FailureClass::RequestBroken => "request-broken",
            FailureClass::ProgramFault => "program-fault",
        }
    }
}

/// Why a run failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunFailure {
    /// Its class.
    pub class: FailureClass,
    /// The system port it is of, where it is of one.
    pub system_port: Option<String>,
    /// Words for a person.
    pub detail: String,
}

impl From<TestSystemFailure> for RunFailure {
    fn from(stated: TestSystemFailure) -> Self {
        RunFailure {
            class: FailureClass::Adapter(stated.class),
            system_port: stated.system_port,
            detail: stated.detail,
        }
    }
}

/// The line of a failure for a person: its class, its system port and its
/// words.
fn line(
    f: &mut fmt::Formatter<'_>,
    class: &str,
    system_port: Option<&str>,
    detail: &str,
) -> fmt::Result {
    match system_port {
        Some(system_port) => write!(f, "{class}: system port '{system_port}': {detail}"),
        None => write!(f, "{class}: {detail}"),
    }
}

impl fmt::Display for TestSystemFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        line(
            f,
            self.class.name(),
            self.system_port.as_deref(),
            &self.detail,
        )
    }
}

impl fmt::Display for RunFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        line(
            f,
            self.class.name(),
            self.system_port.as_deref(),
            &self.detail,
        )
    }
}

impl std::error::Error for TestSystemFailure {}

impl std::error::Error for RunFailure {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::{self, Value};

    const FRAMES: &str = include_str!("../../../../../schemas/sce-test-run-frame.v1.schema.json");

    const STATED_BY_AN_ADAPTER: [AdapterFailure; 6] = [
        AdapterFailure::UpperTesterUnreachable,
        AdapterFailure::UpperTesterLost,
        AdapterFailure::TestLinkUnavailable,
        AdapterFailure::RecorderFailed,
        AdapterFailure::ObservationIncomplete,
        AdapterFailure::AdapterFailed,
    ];

    /// Each class has the name the frames of a run give it
    /// (`schemas/sce-test-run-frame.v1.schema.json`), no two have one, and the
    /// frames name no other.
    #[test]
    fn each_class_has_the_name_the_frames_of_a_run_give_it() {
        let schema = json::parse(FRAMES).expect("the frames' schema is JSON");
        let named = ["definitions", "failed", "properties", "failure"]
            .into_iter()
            .chain(["properties", "class", "enum"])
            .try_fold(&schema, |within, member| within.member(member));
        let Some(Value::Array(named)) = named else {
            panic!("the frames' schema names no class of a failure");
        };
        let classes: Vec<FailureClass> = STATED_BY_AN_ADAPTER
            .into_iter()
            .map(FailureClass::Adapter)
            .chain([
                FailureClass::TraceUnfit,
                FailureClass::AdapterMissing,
                FailureClass::FramesNotTaken,
                FailureClass::RequestBroken,
                FailureClass::ProgramFault,
            ])
            .collect();
        assert_eq!(named.len(), classes.len(), "{named:?}");
        for (place, class) in classes.iter().enumerate() {
            let name = Value::Text(class.name().to_string());
            assert!(named.contains(&name), "{class:?} is {name:?} in no frame");
            assert_eq!(
                classes
                    .iter()
                    .position(|other| other.name() == class.name()),
                Some(place),
                "{class:?} has the name of another class"
            );
        }
    }

    /// A failure is printed as its class, the system port it is of and its
    /// words, whoever states it.
    #[test]
    fn a_failure_is_printed_with_its_class_its_port_and_its_words() {
        let taken = TestSystemFailure::new(
            AdapterFailure::TestLinkUnavailable,
            "the local address is in use",
        )
        .on("sut");
        assert_eq!(
            taken.to_string(),
            "test-link-unavailable: system port 'sut': the local address is in use"
        );
        assert_eq!(
            RunFailure::from(taken.clone()).to_string(),
            taken.to_string()
        );
        let unfit = RunFailure {
            class: FailureClass::TraceUnfit,
            system_port: None,
            detail: "it is another suite's".to_string(),
        };
        assert_eq!(unfit.to_string(), "trace-unfit: it is another suite's");
    }
}
