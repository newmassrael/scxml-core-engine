// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The projection of a decoded list held in a value of its own into the same
//! value over an owned list, its entries taken out where the list stands: a
//! list held to its bound ([`Bounded`](crate::bounded::Bounded)), held to its
//! law ([`Lawful`](crate::law::Lawful)), refined by the kinds a chain's gates
//! name ([`Chain`](crate::membership::Chain),
//! [`Placed`](crate::membership::Placed)), and such a value where a field
//! may be absent ([`MayHold`]) or paired with another of one count
//! ([`crate::bounded::try_collect_aligned`]).
//!
//! Each value is handed to its projection whole, once, as the argument; the
//! projection then borrows it and drains its list where it lies
//! ([`crate::storage::SceList::drain`]). A value read out of its holder first
//! (`into_inner`, `into_parts`, `into_option`) is one more copy of the whole
//! list in a frame, which in a debug build is a copy for each such read: a list
//! held in the value carries its whole bound.
//!
//! The holder is left with its list emptied, which may be below what it is
//! held to, so the borrowing projection is hidden behind a value only this
//! crate makes (`InPlace`): the public calls take the holder by value
//! and drop it after.

use crate::codec::CodecError;

pub(crate) mod sealed {
    /// The leave to project a holder where it stands: made only inside this
    /// crate, by a projection that owns the holder and drops it after, since the
    /// holder is left with its list emptied.
    pub struct InPlace(pub(crate) ());
}

use sealed::InPlace;

/// A value that holds a decoded list: what the list holds.
pub trait HoldsDecoded {
    /// What the held list holds.
    type Entry;
}

/// A value holding a decoded list that projects into `O`, the same value over
/// an owned list, its entries taken out where the list stands.
pub trait ProjectsInPlace<O>: HoldsDecoded {
    /// What the owned list of `O` holds.
    type Owned;

    /// `O`, each entry projected by `f`, the first refusal ending it; the
    /// value is left with its list emptied. The entries not reached are dropped
    /// with the drain, each once.
    #[doc(hidden)]
    fn try_project_taken<F>(&mut self, in_place: InPlace, f: F) -> Result<O, CodecError>
    where
        F: FnMut(Self::Entry) -> Result<Self::Owned, CodecError>;
}

/// The value `src` projected into `O`, its entries taken out where its list
/// stands: what a generated `try_into_owned_in` projects a chain and a chain
/// with a named entry by.
pub fn try_collect_held<H, O, F>(mut src: H, f: F) -> Result<O, CodecError>
where
    H: ProjectsInPlace<O>,
    F: FnMut(H::Entry) -> Result<H::Owned, CodecError>,
{
    src.try_project_taken(InPlace(()), f)
}

/// A place that may hold a value, read and written where it stands: a field a
/// gate decides (`Maybe`, whose layout a table states) and an element of a
/// group (`Option`).
pub trait MayHold {
    /// What the place holds where it holds a value.
    type Held;
    /// The same place, holding `O` instead.
    type Holding<O>;

    /// The value held, lent where it stands.
    fn held_mut(&mut self) -> Option<&mut Self::Held>;

    /// The place holding `value`, or none.
    fn holding<O>(value: Option<O>) -> Self::Holding<O>;
}

impl<T> MayHold for Option<T> {
    type Held = T;
    type Holding<O> = Option<O>;

    fn held_mut(&mut self) -> Option<&mut T> {
        self.as_mut()
    }

    fn holding<O>(value: Option<O>) -> Option<O> {
        value
    }
}

impl<T> MayHold for crate::table::Maybe<T> {
    type Held = T;
    type Holding<O> = crate::table::Maybe<O>;

    fn held_mut(&mut self) -> Option<&mut T> {
        self.as_option_mut()
    }

    fn holding<O>(value: Option<O>) -> crate::table::Maybe<O> {
        match value {
            Some(value) => crate::table::Maybe::some(value),
            None => crate::table::Maybe::none(),
        }
    }
}

/// The value `src` may hold projected into `O`, held as `src` held it, its
/// entries taken out where its list stands: what a generated
/// `try_into_owned_in` projects a list a gate decides by, where reading the
/// value out of its place first (`into_option`) would copy the whole list.
pub fn try_collect_optional<M, O, F>(mut src: M, f: F) -> Result<M::Holding<O>, CodecError>
where
    M: MayHold,
    M::Held: ProjectsInPlace<O>,
    F: FnMut(
        <M::Held as HoldsDecoded>::Entry,
    ) -> Result<<M::Held as ProjectsInPlace<O>>::Owned, CodecError>,
{
    match src.held_mut() {
        Some(held) => held
            .try_project_taken(InPlace(()), f)
            .map(|projected| M::holding(Some(projected))),
        None => Ok(M::holding(None)),
    }
}
