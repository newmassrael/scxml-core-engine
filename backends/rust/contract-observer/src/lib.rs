// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The observer of a host's contract (docs/adr/0111, D3, "A violation is
//! reported through a seam, which costs nothing when it does nothing").
//!
//! A value of SCE's that a host holds, a link instance (`sce-link-runtime`) or
//! a host handle (the door of `sce-rust-runtime`), ends by an explicit input of
//! the host. Its drop without that end still does what the end would, so the
//! machine learns of it and the core stays sound; the drop is then a
//! violation of the host's contract, and it is reported here, to the observer
//! the deployment gives, with the other reports the decision names: an output
//! its adapter did not run because the handle's delivery had ended, and a
//! dialled instance no transition took.
//!
//! The runtimes' values take the observer as a type parameter: [`Unobserved`]
//! is of size zero and its methods are empty, so a deployment that observes
//! nothing pays nothing, and [`Counting`] counts each kind; the Rust runtime
//! gives the observer that writes a run's trace (`trace_port::Tracing`).
//!
//! The same observer is told each step of a door's tables of host handles
//! ([`DoorStep`]), the actions `docs/formal/HostHandle.tla` names, so a run's
//! trace can hold the door's steps and be judged a behaviour of that model
//! (docs/adr/0115, D4 and D8). A report is what the host did against its
//! contract; a step is what the door did. An observer that writes no trace
//! leaves the method that is told the steps as it is given, empty.
//!
//! Why a crate of its own: the two runtimes that report are siblings, neither
//! depends on the other, and a deployment gives one observer for both. The
//! observer is the one type they share, so it sits below both and depends on
//! nothing, which keeps either runtime free to be taken without the other.

#![cfg_attr(not(test), no_std)]

use core::cell::Cell;

/// What a host did with a value SCE's runtime handed it, as reported to a
/// [`ContractObserver`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Report {
    /// `link/dropped`: a link instance dropped without its close, a violation.
    LinkDropped,
    /// `handle/dropped`: a host handle dropped without its release, a
    /// violation.
    HandleDropped,
    /// `handle/after-delivery-end`: an output addressed to a handle whose
    /// delivery had ended, which the host's adapter did not run; the race of
    /// two holders, not a violation.
    HandleAfterDeliveryEnd,
    /// `link/unclaimed`: the instance of a dial no transition took, which the
    /// engine closed; no violation of the host's.
    LinkUnclaimed,
}

/// Every report, in the order of their codes.
pub const REPORTS: [Report; 4] = [
    Report::LinkDropped,
    Report::HandleDropped,
    Report::HandleAfterDeliveryEnd,
    Report::LinkUnclaimed,
];

impl Report {
    /// The code the report is made by.
    pub const fn code(self) -> &'static str {
        match self {
            Self::LinkDropped => "link/dropped",
            Self::HandleDropped => "handle/dropped",
            Self::HandleAfterDeliveryEnd => "handle/after-delivery-end",
            Self::LinkUnclaimed => "link/unclaimed",
        }
    }

    /// The host broke its contract: a value of SCE's ended by its drop.
    pub const fn is_violation(self) -> bool {
        matches!(self, Self::LinkDropped | Self::HandleDropped)
    }

    const fn at(self) -> usize {
        match self {
            Self::LinkDropped => 0,
            Self::HandleDropped => 1,
            Self::HandleAfterDeliveryEnd => 2,
            Self::LinkUnclaimed => 3,
        }
    }
}

/// How an end of a handle the machine is told of came about, as a step of
/// the door says it: the kind's `released` or its `delivery-ended`, made by
/// the host's explicit end or by its value's drop, and how many handles ended
/// with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EndTold {
    /// The kind's `released`; its `delivery-ended` where false.
    pub released: bool,
    /// Made by the drop of the host's value without its end.
    pub dropped: bool,
    /// How many handles ended with it, at every depth of its scopes; zero
    /// for a `delivery-ended`.
    pub scoped: u32,
}

/// What a step of one handle of a door's table did: an action of
/// `docs/formal/HostHandle.tla`, or a run of an output the adapter did not
/// start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandleOp {
    /// `Take`: the host took the entry, for a kind with a scope in the
    /// handle named by `scope` (its slot and its generation).
    Take {
        /// The handle the entry was taken in, for a kind with a scope.
        scope: Option<(u32, u64)>,
    },
    /// `Release`: the host released its live value.
    Release,
    /// `LetGo`: the host let go of a value whose end had come another way,
    /// which answered ended and told nothing.
    LetGo,
    /// `EndDelivery`: the host ended the handle's delivery.
    EndDelivery,
    /// `MachineEnd`: the machine ended the handle (`<sce:handle-end>`).
    MachineEnd,
    /// `TakeEnd`: the machine took this end of the handle off its queue.
    TakeEnd(EndTold),
    /// `Flush`: an end the entry held for a full inbox was posted.
    Flush(EndTold),
    /// `StartRun`: the adapter started a run of an output for the handle.
    StartRun,
    /// The adapter started no run, the handle's delivery having ended: no
    /// action of the model, which has no `StartRun` enabled there, and the
    /// step `handle/after-delivery-end` is reported at.
    RunRefused,
    /// `FinishRun`: a run of an output for the handle ended.
    FinishRun,
    /// `HostDropHandle`: the host's value was dropped without its end,
    /// which the runtime made in its place.
    Drop,
}

impl HandleOp {
    /// The step's name in the run trace format.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Take { .. } => "take",
            Self::Release => "release",
            Self::LetGo => "let-go",
            Self::EndDelivery => "end-delivery",
            Self::MachineEnd => "machine-end",
            Self::TakeEnd(_) => "take-end",
            Self::Flush(_) => "flush",
            Self::StartRun => "start-run",
            Self::RunRefused => "run-refused",
            Self::FinishRun => "finish-run",
            Self::Drop => "drop",
        }
    }
}

/// A step of one handle of a door's table: what it did, the kind of the
/// table as the document names it, and the handle's index (its slot and its
/// generation).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandleStep {
    /// What the step did.
    pub op: HandleOp,
    /// The kind of handle, as the document's `<sce:host-handle>` names it.
    pub kind: &'static str,
    /// The handle's slot in its table.
    pub slot: u32,
    /// The handle's generation.
    pub generation: u64,
}

/// A step of a door's tables of host handles (docs/adr/0111, D3), as
/// `docs/formal/HostHandle.tla` names its actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DoorStep {
    /// A step of one handle.
    Handle(HandleStep),
    /// `RunEnd`: the run ended, and with it every handle the machine still
    /// held, posting nothing.
    RunEnd,
}

impl DoorStep {
    /// The step's name in the run trace format.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Handle(step) => step.op.name(),
            Self::RunEnd => "run-end",
        }
    }
}

/// The observer of a host's contract a deployment gives: told of each
/// report, with the index of the entry it was made on (the instance's or the
/// handle's place in its table), and of each step of a door's tables.
pub trait ContractObserver {
    /// `report` was made on the entry at `index`.
    fn report(&self, report: Report, index: usize);

    /// A door's tables took `step`. Told so a run's trace can hold the door's
    /// steps; an observer that writes no trace does nothing with it.
    #[inline(always)]
    fn stepped(&self, _step: DoorStep) {}
}

/// The observer of a deployment that observes nothing: of size zero, and its
/// method does nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Unobserved;

impl ContractObserver for Unobserved {
    #[inline(always)]
    fn report(&self, _report: Report, _index: usize) {}
}

/// The observer that counts the reports of each kind.
#[derive(Debug, Default)]
pub struct Counting {
    counts: [Cell<u32>; 4],
}

impl Counting {
    /// How many reports of `report`'s kind were made.
    pub fn count(&self, report: Report) -> u32 {
        self.counts[report.at()].get()
    }
}

impl ContractObserver for Counting {
    fn report(&self, report: Report, _index: usize) {
        let counter = &self.counts[report.at()];
        counter.set(counter.get().saturating_add(1));
    }
}

/// An observer the host lends: what it is told, the observer it borrows is.
impl<O: ContractObserver> ContractObserver for &O {
    fn report(&self, report: Report, index: usize) {
        (**self).report(report, index);
    }

    fn stepped(&self, step: DoorStep) {
        (**self).stepped(step);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_unobserved_observer_is_of_size_zero() {
        assert_eq!(core::mem::size_of::<Unobserved>(), 0);
    }

    #[test]
    fn counting_counts_each_kind_apart() {
        let counting = Counting::default();
        counting.report(Report::LinkDropped, 0);
        counting.report(Report::LinkDropped, 3);
        counting.report(Report::HandleDropped, 1);
        counting.report(Report::HandleAfterDeliveryEnd, 2);
        assert_eq!(counting.count(Report::LinkDropped), 2);
        assert_eq!(counting.count(Report::HandleDropped), 1);
        assert_eq!(counting.count(Report::HandleAfterDeliveryEnd), 1);
        assert_eq!(counting.count(Report::LinkUnclaimed), 0);
    }

    #[test]
    fn a_borrowed_observer_tells_the_one_it_borrows() {
        let counting = Counting::default();
        let lent = &counting;
        lent.report(Report::HandleDropped, 0);
        assert_eq!(counting.count(Report::HandleDropped), 1);
    }

    /// An observer that keeps the last step it was told.
    #[derive(Default)]
    struct LastStep(Cell<Option<DoorStep>>);

    impl ContractObserver for LastStep {
        fn report(&self, _report: Report, _index: usize) {}

        fn stepped(&self, step: DoorStep) {
            self.0.set(Some(step));
        }
    }

    /// A borrowed observer is told the door's steps the one it borrows is.
    /// Turns red if the borrowed impl leaves `stepped` as given, empty.
    #[test]
    fn a_borrowed_observer_tells_the_one_it_borrows_each_step() {
        let last = LastStep::default();
        let lent = &last;
        let step = DoorStep::Handle(HandleStep {
            op: HandleOp::Take {
                scope: Some((1, 7)),
            },
            kind: "subscriber",
            slot: 0,
            generation: 3,
        });
        lent.stepped(step);
        assert_eq!(last.0.get(), Some(step));
    }

    /// An observer that writes no trace is told a step and does nothing:
    /// counting goes on counting reports alone.
    #[test]
    fn a_step_is_no_report() {
        let counting = Counting::default();
        counting.stepped(DoorStep::RunEnd);
        for report in REPORTS {
            assert_eq!(counting.count(report), 0);
        }
    }

    /// Each step is named as the run trace format names it, one name each.
    #[test]
    fn each_step_is_named_as_the_run_trace_names_it() {
        let told = EndTold {
            released: true,
            dropped: false,
            scoped: 0,
        };
        let ops = [
            HandleOp::Take { scope: None },
            HandleOp::Release,
            HandleOp::LetGo,
            HandleOp::EndDelivery,
            HandleOp::MachineEnd,
            HandleOp::TakeEnd(told),
            HandleOp::Flush(told),
            HandleOp::StartRun,
            HandleOp::RunRefused,
            HandleOp::FinishRun,
            HandleOp::Drop,
        ];
        let names = ops.map(HandleOp::name);
        assert_eq!(
            names,
            [
                "take",
                "release",
                "let-go",
                "end-delivery",
                "machine-end",
                "take-end",
                "flush",
                "start-run",
                "run-refused",
                "finish-run",
                "drop"
            ]
        );
        assert_eq!(DoorStep::RunEnd.name(), "run-end");
        assert_eq!(
            DoorStep::Handle(HandleStep {
                op: HandleOp::Drop,
                kind: "peer",
                slot: 0,
                generation: 0
            })
            .name(),
            "drop"
        );
    }

    #[test]
    fn each_report_is_made_by_its_code_and_only_a_drop_is_a_violation() {
        let codes: [&str; 4] = REPORTS.map(Report::code);
        assert_eq!(
            codes,
            [
                "link/dropped",
                "handle/dropped",
                "handle/after-delivery-end",
                "link/unclaimed"
            ]
        );
        let violations: [bool; 4] = REPORTS.map(Report::is_violation);
        assert_eq!(violations, [true, true, false, false]);
        for (at, report) in REPORTS.iter().enumerate() {
            assert_eq!(report.at(), at, "{report:?} counts in its own place");
        }
    }
}
