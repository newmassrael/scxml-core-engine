// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The octets message type generated in Rust (docs/adr/0102, amendment of
// 2026-12-23): the tester of `sce-build/tests/fixtures/test_profile/octets_message/`
// sends a specific template of `bytes[16]` on two ports whose types list the
// octets message type of that bound, each mapped to a system port. The codec
// door of the configuration hands the system adapter the octets as they are
// written, with no encode, and the test log writes each `message-sent` of the
// type `octets_16` with the octets in upper-case hex. The suite and its
// configuration are what sce-codegen writes into
// `src/integration/static_datamodel/` (the crate's build script, tree
// `rust-static-datamodel`); only the system adapter, which plays the system
// under test, is written here.

use std::sync::{Arc, Mutex, PoisonError};

use sce_rust_runtime::portable::{Inline, SceBytes};
use sce_rust_runtime::test::{
    run_suite, CaseResult, Crossing, Features, Instant, Message, ModuleParameters, SystemAdapter,
    Verdict,
};
use sce_rust_tests::integration::static_datamodel::{
    octets_message_configuration, octets_message_suite,
};

/// The name of the octets message type of the two port types.
const OCTETS: &str = "octets_16";

/// The octets of the probe the tester sends, as its template writes them.
const PROBE: [u8; 4] = [0x00, 0xFF, 0x10, 0xA0];

/// What the system under test was sent: each system port and the crossing.
type Sent = Arc<Mutex<Vec<(String, Crossing)>>>;

/// The system under test: it hands the run nothing, and keeps what it is
/// sent.
struct Receiver {
    sent: Sent,
}

impl SystemAdapter for Receiver {
    fn send(&mut self, system_port: &str, crossing: &Crossing, _now: Instant) {
        self.sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((system_port.to_string(), crossing.clone()));
    }

    fn next_input(&self) -> Option<Instant> {
        None
    }

    fn take_inputs_due(&mut self, _now: Instant) -> Vec<(String, Crossing)> {
        Vec::new()
    }
}

/// The suite's run, with what its system under test was sent.
fn run() -> (Vec<CaseResult>, Vec<(String, Crossing)>) {
    let sent = Sent::default();
    let results = run_suite(
        &octets_message_suite::suite(),
        &Features::default(),
        |_: &str| -> Option<Box<dyn SystemAdapter>> {
            Some(Box::new(Receiver { sent: sent.clone() }))
        },
        &ModuleParameters::default(),
    )
    .expect("the suite declares no module parameter");
    let sent = sent.lock().unwrap_or_else(PoisonError::into_inner).clone();
    (results, sent)
}

/// docs/adr/0102, amendment of 2026-12-23: a message of the octets message
/// type crosses the system adapter as the octets its template writes, on each
/// system port, and the case passes.
#[test]
fn an_octets_message_crosses_as_the_octets_it_holds() {
    let (results, sent) = run();
    assert_eq!(results.len(), 1);
    let outcome = &results[0].result;
    assert_eq!(outcome.verdict, Verdict::Pass, "{:?}", outcome.log);
    let crossed: Vec<(&str, &str, &[u8])> = sent
        .iter()
        .map(|(port, crossing)| match crossing {
            Crossing::Octets { type_name, octets } => {
                (port.as_str(), type_name.as_str(), octets.as_slice())
            }
            Crossing::Value(message) => panic!("{port} was sent a value: {message:?}"),
        })
        .collect();
    assert_eq!(
        crossed,
        [("sut", OCTETS, &PROBE[..]), ("aux", OCTETS, &PROBE[..])]
    );
}

/// docs/adr/0102, amendment of 2026-12-23: the test log writes each send of
/// the octets message type under its name, the value its octets in upper-case
/// hex, as every byte string of the log is written.
#[test]
fn the_log_writes_an_octets_message_by_its_type_and_its_octets() {
    let (results, _) = run();
    let suite = octets_message_suite::suite();
    let log = results[0].canonical_log(&suite.name);
    for port in ["sut", "aux"] {
        let sent = format!(
            "\"component\":\"mtc\",\"kind\":\"message-sent\",\"port\":\"{port}\",\"type\":\"{OCTETS}\",\"value\":\"00FF10A0\"}}"
        );
        assert!(log.contains(&sent), "{sent} in {log}");
    }
}

/// docs/adr/0102, amendment of 2026-12-23: the door encodes a message of the
/// octets message type as the octets it holds, of any length up to its bound,
/// the empty one among them.
#[test]
fn the_door_hands_on_the_octets_a_message_holds() {
    for octets in [&[][..], &PROBE[..], &[0x5A; 16][..]] {
        let value: SceBytes<16, Inline> =
            SceBytes::from_slice(octets).expect("the octets fit the bound");
        let message = Message::new(OCTETS, value, OCTETS, |_: &SceBytes<16, Inline>| {
            sce_rust_runtime::json::Value::Null
        });
        let encoded = (octets_message_configuration::CODECS.encode)(&message)
            .expect("the octets message type is carried by the configuration")
            .unwrap_or_else(|refusal| panic!("the octets cross: {refusal}"));
        assert_eq!(encoded, octets);
    }
}
