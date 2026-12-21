// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A statechart takes a byte string that may be absent back from an operation
//! of a seam, hands it to another by the name of the variable that holds it,
//! and files it through an action (docs/adr/0212, the order of work, step 6).
//!
//! The machine under `src/integration/seam_call/` is generated from
//! `backends/rust/seam-conformance/documents/gauge.scxml` by the crate's build
//! script (tree `rust-integration`), beside the unit of the seam `meter` that
//! sce-seam-conformance holds. The host answers the machine's `GaugeSeams`
//! with a `MeterCaller` of a body over a cabinet, the world below the seam.
//! The C11 and C++ twins are
//! backends/c/tests/integration/test_a_statechart_calls_a_seam.c and
//! tests/integration/AStatechartCallsASeamTest.cpp, and the runs are theirs.
//!
//! # What is held
//!
//! - Over a body that answers a seal, the seal comes back into the machine
//!   whole, bytes no UTF-8 text holds; `sealed` is lent it and counts its
//!   three bytes; and `stamp` files it: the machine ends in `whole`.
//! - Over a body that answers none, none crosses either way: `sealed` counts
//!   none, the cabinet files none, and the machine ends in `absent`.
//! - A body that answers a present seal of no byte breaks the postcondition
//!   the caller checks after it, and the machine is told
//!   `error.seam.contract` in place of the completion.

use sce_rust_tests::integration::seam_call::{GaugeActions, GaugePolicy, GaugeSeams, GaugeState};
use sce_seam_conformance::generated::meter::{
    Meter, MeterBytes4, MeterCaller, MeterCalls, MeterWorld,
};

/// The clock a caller times its calls by, in microseconds.
type Clock = Box<dyn FnMut() -> u64>;

/// The seal a body answers: a NUL and a byte past ASCII, which no UTF-8 text
/// holds where they stand, so it crosses as bytes alone.
const SEAL: [u8; 3] = [0x00, 0xff, 0x01];

/// The world below the seam: a cabinet of each seal filed, `None` for an
/// absent one.
#[derive(Debug, Default)]
struct Cabinet {
    filed: Vec<Option<Vec<u8>>>,
}

impl MeterWorld for Cabinet {
    fn put(&mut self, seal: &Option<MeterBytes4>) {
        self.filed
            .push(seal.as_ref().map(|seal| seal.as_slice().to_vec()));
    }
}

/// How a body answers `tagged`.
#[derive(Debug, Clone, Copy)]
enum Answers {
    /// [`SEAL`].
    Seal,
    /// No seal.
    Absent,
    /// A present seal of no byte, which breaks the postcondition.
    Empty,
}

/// A body of the seam: it answers `tagged` as [`Answers`] says, counts the
/// bytes of the seal `sealed` is lent, and files the seal `stamp` is lent.
#[derive(Debug)]
struct Body(Answers);

impl<W: MeterWorld> Meter<W> for Body {
    fn tagged(&mut self, _world: &mut W) -> Option<MeterBytes4> {
        match self.0 {
            Answers::Seal => Some(MeterBytes4::from_slice(&SEAL).expect("three bytes fit four")),
            Answers::Absent => None,
            Answers::Empty => Some(MeterBytes4::new()),
        }
    }

    fn sealed(&mut self, _world: &mut W, seal: &Option<MeterBytes4>) -> u8 {
        seal.as_ref().map_or(0, |seal| {
            u8::try_from(seal.as_slice().len()).expect("four bytes at most")
        })
    }

    fn stamp(&mut self, world: &mut W, seal: &Option<MeterBytes4>) {
        world.put(seal);
    }
}

/// The machine's host: the checked caller of the seam it imports as `meter`.
struct Host {
    meter: MeterCaller<Body, Cabinet, Clock>,
}

impl GaugeSeams for Host {
    fn meter(&mut self) -> &mut dyn MeterCalls {
        &mut self.meter
    }
}

impl GaugeActions for Host {}

/// A clock that does not move: every call returns in no time.
fn still() -> Clock {
    Box::new(|| 0_u64)
}

/// The machine over a body that answers as `answers` says, run until it
/// ends: the final state it ended in, and what the cabinet filed.
fn run(answers: Answers) -> (Option<GaugeState>, Vec<Option<Vec<u8>>>) {
    let host = Host {
        meter: MeterCaller::new(Body(answers), Cabinet::default(), still()),
    };
    let mut engine = sce_rust_runtime::Engine::new(GaugePolicy::new(host));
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
    let filed = engine.policy().actions().meter.world().filed.clone();
    (ended, filed)
}

/// The seal `tagged` answers comes back into the machine whole, `sealed` is
/// lent it from the variable that holds it and counts its three bytes, and
/// `stamp` files it as the machine holds it. Red if a byte string that may be
/// absent is cut, converted or taken for absent on its way to the seam or
/// back.
#[test]
fn a_seal_crosses_the_seam_whole_both_ways() {
    let (ended, filed) = run(Answers::Seal);
    assert_eq!(ended, Some(GaugeState::Whole));
    assert_eq!(filed, vec![Some(SEAL.to_vec())]);
}

/// No seal crosses as absent both ways. Red if an absent value is lent or
/// taken back as present.
#[test]
fn no_seal_crosses_the_seam_as_absent() {
    let (ended, filed) = run(Answers::Absent);
    assert_eq!(ended, Some(GaugeState::Absent));
    assert_eq!(filed, vec![None]);
}

/// A present seal of no byte breaks the postcondition of `tagged`, which the
/// caller checks after the body ran, and the machine is told
/// `error.seam.contract` in place of the completion. Red if the caller does
/// not read a byte string that may be absent.
#[test]
fn a_present_seal_of_no_byte_breaks_the_contract() {
    let (ended, filed) = run(Answers::Empty);
    assert_eq!(ended, Some(GaugeState::Broken));
    assert!(filed.is_empty(), "nothing was filed after the breach");
}
