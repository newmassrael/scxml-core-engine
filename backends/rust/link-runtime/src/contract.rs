// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The observer of a host's contract (docs/adr/0111, D3, "A violation is
//! reported through a seam, which costs nothing when it does nothing").
//!
//! A value of SCE's that a host holds, a link instance or a host handle, ends
//! by an explicit input of the host. Its drop without that end still does
//! what the end would, so the machine learns of it and the core stays sound;
//! the drop is then a violation of the host's contract, and it is reported
//! here, to the observer the deployment gives. The runtime's values take the
//! observer as a type parameter: [`Unobserved`] is of size zero and its method
//! is empty, so a deployment that observes nothing pays nothing, and
//! [`Counting`] counts each kind.

use core::cell::Cell;

/// What a host did that its contract does not allow, as reported to a
/// [`ContractObserver`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// `link/dropped`: a link instance dropped without its close.
    LinkDropped,
    /// `handle/dropped`: a host handle dropped without its release.
    HandleDropped,
}

impl Violation {
    /// The code the violation is reported by.
    pub const fn code(self) -> &'static str {
        match self {
            Self::LinkDropped => "link/dropped",
            Self::HandleDropped => "handle/dropped",
        }
    }
}

/// The observer of a host's contract a deployment gives: told of each
/// violation, with the index of the entry it was made on (the instance's or
/// the handle's place in its table).
pub trait ContractObserver {
    /// `violation` was made on the entry at `index`.
    fn violation(&self, violation: Violation, index: usize);
}

/// The observer of a deployment that observes nothing: of size zero, and
/// its method does nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Unobserved;

impl ContractObserver for Unobserved {
    #[inline(always)]
    fn violation(&self, _violation: Violation, _index: usize) {}
}

/// The observer that counts the violations of each kind.
#[derive(Debug, Default)]
pub struct Counting {
    links_dropped: Cell<u32>,
    handles_dropped: Cell<u32>,
}

impl Counting {
    /// How many violations of `violation`'s kind were reported.
    pub fn count(&self, violation: Violation) -> u32 {
        self.counter(violation).get()
    }

    fn counter(&self, violation: Violation) -> &Cell<u32> {
        match violation {
            Violation::LinkDropped => &self.links_dropped,
            Violation::HandleDropped => &self.handles_dropped,
        }
    }
}

impl ContractObserver for Counting {
    fn violation(&self, violation: Violation, _index: usize) {
        let counter = self.counter(violation);
        counter.set(counter.get().saturating_add(1));
    }
}

/// An observer the host lends: what it is told, the observer it borrows is.
impl<O: ContractObserver> ContractObserver for &O {
    fn violation(&self, violation: Violation, index: usize) {
        (**self).violation(violation, index);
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
        counting.violation(Violation::LinkDropped, 0);
        counting.violation(Violation::LinkDropped, 3);
        counting.violation(Violation::HandleDropped, 1);
        assert_eq!(counting.count(Violation::LinkDropped), 2);
        assert_eq!(counting.count(Violation::HandleDropped), 1);
    }

    #[test]
    fn a_borrowed_observer_tells_the_one_it_borrows() {
        let counting = Counting::default();
        let lent = &counting;
        lent.violation(Violation::HandleDropped, 0);
        assert_eq!(counting.count(Violation::HandleDropped), 1);
    }

    #[test]
    fn each_violation_is_reported_by_its_code() {
        assert_eq!(Violation::LinkDropped.code(), "link/dropped");
        assert_eq!(Violation::HandleDropped.code(), "handle/dropped");
    }
}
