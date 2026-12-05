// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A statechart passes a text and a byte string to the operations of a seam
//! and takes each back, through the checked caller of a body, the one that is
//! proved among them (docs/adr/0170, the amendment for a call that carries a
//! byte string and a text).
//!
//! The machine under `src/integration/seam_call/` is generated from
//! `backends/rust/seam-conformance/documents/desk.scxml` by the crate's build
//! script (tree `rust-integration`), beside the unit of the seam `label` that
//! sce-seam-conformance holds: the unit its body `PrintedLabel` implements and
//! docs/formal/seams.json proves it against. The host answers the machine's
//! `DeskSeams` with a `LabelCaller` of a body over an office, the world below
//! the seam.
//!
//! # What is held
//!
//! - Over the proved body the machine passes its name, a text, and its badge,
//!   a byte string, to `title` through its `<invoke type="sce:seam">`, keeps
//!   the title it answers, takes the code `scan` answers, a byte string that
//!   is no UTF-8 text, and files the two through its `<sce:action>`: the
//!   world is handed each value whole, and the machine ends in `filed`.
//! - A body that answers an empty title breaks the postcondition the caller
//!   checks after it, and the machine is told `error.seam.contract` in place
//!   of the completion.
//! - An action whose call returns later than its operation allows raises
//!   `error.seam.timeout`, after the body filed what it was lent.

use sce_rust_tests::integration::seam_call::{DeskActions, DeskPolicy, DeskSeams, DeskState};
use sce_seam_conformance::generated::label::{
    Label, LabelBytes4, LabelCaller, LabelCalls, LabelText16, LabelText8, LabelWorld,
};
use sce_seam_conformance::label_bodies::PrintedLabel;

/// The clock a caller times its calls by, in microseconds.
type Clock = Box<dyn FnMut() -> u64>;

/// What the world was handed: each name and code printed, and each title and
/// code filed, as the texts and bytes it read.
type Handed = Vec<(String, Vec<u8>)>;

/// The code the reader answers for every name: a NUL and a byte past ASCII,
/// which no UTF-8 text holds where it stands, so it crosses as bytes alone.
const CODE: [u8; 3] = [0x01, 0xff, 0x00];

/// The world below the seam: a printer that titles a name with the length of
/// its code, a reader that answers [`CODE`], and a cabinet of what was filed.
#[derive(Debug, Default)]
struct Office {
    printed: Handed,
    filed: Handed,
}

impl LabelWorld for Office {
    fn print(&mut self, name: &LabelText8, code: &LabelBytes4) -> LabelText16 {
        self.printed
            .push((name.as_str().to_string(), code.as_slice().to_vec()));
        LabelText16::from_text(&format!("{}-{}", name.as_str(), code.as_slice().len()))
            .expect("a name of eight bytes and a digit fit sixteen")
    }

    fn read(&mut self, _name: &LabelText8) -> LabelBytes4 {
        LabelBytes4::from_slice(&CODE).expect("three bytes fit four")
    }

    fn put(&mut self, title: &LabelText16, code: &LabelBytes4) {
        self.filed
            .push((title.as_str().to_string(), code.as_slice().to_vec()));
    }
}

/// A body that answers an empty title: one the seam's proof refuses, run here
/// for what the checked caller makes of it.
#[derive(Debug)]
struct Untitled;

impl<W: LabelWorld> Label<W> for Untitled {
    fn title(&mut self, world: &mut W, name: &LabelText8, code: &LabelBytes4) -> LabelText16 {
        let _ = world.print(name, code);
        LabelText16::new()
    }

    fn scan(&mut self, world: &mut W, name: &LabelText8) -> LabelBytes4 {
        world.read(name)
    }

    fn file(&mut self, world: &mut W, title: &LabelText16, code: &LabelBytes4) {
        world.put(title, code);
    }
}

/// The machine's host: the checked caller of the seam it imports as `label`.
struct Host<T: Label<Office>> {
    label: LabelCaller<T, Office, Clock>,
}

impl<T: Label<Office>> DeskSeams for Host<T> {
    fn label(&mut self) -> &mut dyn LabelCalls {
        &mut self.label
    }
}

impl<T: Label<Office> + 'static> DeskActions for Host<T> {}

/// A clock that does not move: every call returns in no time.
fn still() -> Clock {
    Box::new(|| 0_u64)
}

/// A clock that moves `step` microseconds each time it is read, so every
/// call takes `step` microseconds.
fn ticking(step: u64) -> Clock {
    let mut now: u64 = 0;
    Box::new(move || {
        now += step;
        now
    })
}

/// The machine over `body`, each call timed by `clock`, run until it ends:
/// the final state it ended in, and what the office was handed to print and
/// to file.
fn run<T: Label<Office> + 'static>(body: T, clock: Clock) -> (Option<DeskState>, Handed, Handed) {
    let host = Host {
        label: LabelCaller::new(body, Office::default(), clock),
    };
    let mut engine = sce_rust_runtime::Engine::new(DeskPolicy::new(host));
    assert!(engine.initialize().is_ok(), "the machine starts");
    // Each of the two calls answers on the external queue; what follows the
    // second is one macrostep.
    for _ in 0..8 {
        if engine.is_in_final_state() {
            break;
        }
        engine.step();
    }
    let ended = engine.terminal_state();
    let office = engine.policy().actions().label.world();
    (ended, office.printed.clone(), office.filed.clone())
}

/// Over the proved body, the name and the badge reach the printer whole, the
/// title it answered comes back into the machine, and the code the reader
/// answered, bytes no text holds, comes back too: the action files the two as
/// the machine holds them. Red if a text or a byte string is cut or converted
/// on its way to the seam or back, if the start site reads a parameter with
/// the other reader, or if the action lends what it did not prove fits.
#[test]
fn the_proved_body_is_handed_a_text_and_a_byte_string_and_answers_each() {
    let (ended, printed, filed) = run(PrintedLabel, still());
    assert_eq!(ended, Some(DeskState::Filed));
    assert_eq!(printed, vec![("ada".to_string(), b"ab".to_vec())]);
    assert_eq!(filed, vec![("ada-2".to_string(), CODE.to_vec())]);
}

/// A title shorter than the name breaks the postcondition, which the caller
/// checks after the body ran, and the machine is told `error.seam.contract` in
/// place of the completion. Red if the caller does not measure the text it
/// checks, or if the start site delivers a fault as anything but the breach.
#[test]
fn a_body_that_answers_an_empty_title_breaks_the_contract() {
    let (ended, printed, filed) = run(Untitled, still());
    assert_eq!(ended, Some(DeskState::Broken));
    assert_eq!(
        printed.len(),
        1,
        "the body ran, and its answer broke the contract"
    );
    assert!(filed.is_empty(), "nothing was filed after the breach");
}

/// `file` returns within 500 microseconds, and a clock that moves 1000 between
/// the two readings of the call makes it late. The action raises
/// `error.seam.timeout` on the internal queue, after the body filed what the
/// action lent it. Red if the act drops the fault, or if what it lent was not
/// the machine's.
#[test]
fn an_action_whose_call_is_late_raises_a_timeout() {
    let (ended, _, filed) = run(PrintedLabel, ticking(1_000));
    assert_eq!(ended, Some(DeskState::Late));
    assert_eq!(filed, vec![("ada-2".to_string(), CODE.to_vec())]);
}
