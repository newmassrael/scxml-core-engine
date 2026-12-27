// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Runs the statechart `documents/kiosk.scxml` over the body of the seam it calls, each
//! a crate the Bazel build of this package made (docs/adr/0238, order step 5), and ends
//! with a failure where a run does not end as the document says.
//!
//! The machine is held to more than this by its Cargo build
//! (`tests/seam_consumer/tests/the_kiosk_serves_through_its_dispenser.rs`). What stands
//! here is what the crates' edges could break: the machine reads what the body answered,
//! the action reaches the body, the caller times the call, and the text of the seam holds
//! what the build's limit gave it.

use std::process::ExitCode;

use cups::cup_dispenser::CupDispenser;
use dispenser::dispenser::{
    DispenserCaller, DispenserCalls, DispenserTextLabelMax, DispenserWorld,
};
use kiosk::kiosk_sm::{KioskActions, KioskPolicy, KioskSeams, KioskState};

/// The clock a caller times its calls by, in microseconds.
type Clock = Box<dyn FnMut() -> u64>;

/// The number the BUILD file gives the seam's named bound, where the document writes 8.
const LABEL_MAX: usize = 16;

/// The world below the seam: a hopper of `cups`, and a display that keeps what it showed.
#[derive(Debug, Clone)]
struct Hopper {
    cups: u16,
    shown: Vec<String>,
}

impl DispenserWorld for Hopper {
    fn release(&mut self, wanted: u16) -> u16 {
        let given = wanted.min(self.cups);
        self.cups -= given;
        given
    }

    fn show(&mut self, text: &DispenserTextLabelMax) {
        self.shown.push(text.as_str().to_string());
    }
}

/// The machine's host: the checked caller of the body.
struct Host {
    dispenser: DispenserCaller<CupDispenser, Hopper, Clock>,
}

impl KioskSeams for Host {
    fn dispenser(&mut self) -> &mut dyn DispenserCalls {
        &mut self.dispenser
    }
}

impl KioskActions for Host {}

/// Runs the machine over a hopper of `cups`, each call taking `step` microseconds, and
/// answers the state it ended in and the world as it left it.
fn run(cups: u16, step: u64) -> Result<(Option<KioskState>, Hopper), String> {
    let mut now: u64 = 0;
    let clock: Clock = Box::new(move || {
        now += step;
        now
    });
    let world = Hopper {
        cups,
        shown: Vec::new(),
    };
    let host = Host {
        dispenser: DispenserCaller::new(CupDispenser, world, clock),
    };
    let mut engine = sce_rust_runtime::Engine::new(KioskPolicy::new(host));
    engine
        .initialize()
        .map_err(|error| format!("the machine does not start: {error:?}"))?;
    // The call the machine makes as it starts answers on the external queue; what
    // follows it is one macrostep.
    for _ in 0..4 {
        if engine.is_in_final_state() {
            break;
        }
        engine.step();
    }
    let world = engine.policy().actions().dispenser.world().clone();
    Ok((engine.terminal_state(), world))
}

/// Refuses a run of `cups` and `step` that does not end in `state` with `left` cups and
/// `shown` on the display.
fn ends(cups: u16, step: u64, state: KioskState, left: u16, shown: &[&str]) -> Result<(), String> {
    let (ended, world) = run(cups, step)?;
    if ended != Some(state) || world.cups != left || world.shown != shown {
        return Err(format!(
            "{cups} cups at {step} us a call ended in {ended:?} with {world:?}, \
             and {state:?} with {left} cups and {shown:?} shown were due"
        ));
    }
    Ok(())
}

fn serve() -> Result<(), String> {
    if DispenserTextLabelMax::CAPACITY != LABEL_MAX {
        return Err(format!(
            "the seam's text holds {}, and the build gave label_max {LABEL_MAX}",
            DispenserTextLabelMax::CAPACITY
        ));
    }
    ends(5, 0, KioskState::Served, 3, &["cocoa"])?;
    ends(1, 0, KioskState::Short, 0, &[])?;
    ends(5, 1_000, KioskState::Late, 3, &["cocoa"])
}

fn main() -> ExitCode {
    match serve() {
        Ok(()) => {
            println!("the kiosk served, ran short and was late, as its document says");
            ExitCode::SUCCESS
        }
        Err(what) => {
            eprintln!("{what}");
            ExitCode::FAILURE
        }
    }
}
