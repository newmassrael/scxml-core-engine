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
//! is of size zero and its method is empty, so a deployment that observes
//! nothing pays nothing, and [`Counting`] counts each kind; the Rust runtime
//! gives the observer that writes each report to its trace port.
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

/// The observer of a host's contract a deployment gives: told of each
/// report, with the index of the entry it was made on (the instance's or the
/// handle's place in its table).
pub trait ContractObserver {
    /// `report` was made on the entry at `index`.
    fn report(&self, report: Report, index: usize);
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
