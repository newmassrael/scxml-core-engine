// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The door of a delivery (docs/adr/0086, section 4.2; docs/adr/0124, D2):
//! what a machine makes of the data an external event carries before any
//! guard reads it.
//!
//! Both forms of a machine take a delivery through this door: `Engine` as it
//! binds the event it took off its queue, and a machine printed as its own
//! transition body (docs/adr/0168) as it is told the event
//! (`crate::compiled::door`). So the two answer a delivery whose data does
//! not fit its type by one verdict, and cannot part on it.
//!
//! A `std` build reads the data by the policy's own readers, lifted from the
//! wire or lent by the host, and refuses a delivery it cannot read: the
//! document's `error.execution` is taken in its place, or, in a document that
//! declares none, nothing is. A `no_std` build lifts no wire and has no refusal
//! to answer with: lent data its policy does not admit is taken as a delivery
//! that carries none, as such a build takes any delivery whose typed payload
//! did not ride with it.

use crate::policy::StatePolicy;

/// What the door made of a delivery.
#[cfg(feature = "std")]
pub(crate) enum Admission<E> {
    /// Its data fits its type, or the document reads none of it: it is taken.
    Admitted,
    /// It is refused whole, and `error`, the document's `error.execution`,
    /// carrying `refusal`, is taken in its place.
    Replaced { error: E, refusal: String },
    /// It is refused whole, and the document declares no `error.execution` to
    /// take in its place.
    Refused,
}

/// The door of `event`, a delivery just taken: its data read as its schema
/// from `lent`, the data its host lent with it, or, when none was lent, from
/// `data`, the wire it carries, into `payload`, the typed payload that rode
/// with it.
///
/// A typed `payload` is filled by one producer, the generated inject seam;
/// every other producer fills the wire, so the policy's lift reads the payload
/// out of it when none rode with the event. Data a host lent is held by the
/// policy to the contract the lift holds the wire to, the bounds of its texts
/// and byte strings among them. A delivery that does not fit is refused whole:
/// it is never offered to the configuration. The verdict lives here rather
/// than in each generated policy, so every machine answers a payload it cannot
/// read the same way.
#[cfg(feature = "std")]
pub(crate) fn admit<P: StatePolicy>(
    event: P::Event,
    lent: Option<P::EventData<'_>>,
    data: &str,
    payload: &mut P::Payload,
) -> Admission<P::Event> {
    let read = match lent {
        Some(event_data) => {
            P::admit_event_data(event_data).map_err(crate::event_payload::lent_refusal)
        }
        None => P::lift_event_payload(event, data, payload),
    };
    let Err(refusal) = read else {
        return Admission::Admitted;
    };
    // §scxml-3.12.2 leaves a document that declares no `error.execution`
    // transition nothing to answer with: the delivery is refused all the
    // same, and nothing is taken in its place.
    match P::get_event_from_name("error.execution") {
        Some(error) => Admission::Replaced {
            error,
            refusal: format!("`{}` payload: {refusal}", P::get_event_name(event)),
        },
        None => Admission::Refused,
    }
}

/// The `error.execution` a door takes in the place of a delivery it refused,
/// carrying `refusal` and no typed payload: the engine's own error, raised as
/// the engine raises every failure of its own.
#[cfg(feature = "std")]
pub(crate) fn in_place<P: StatePolicy>(
    error: P::Event,
    refusal: &str,
) -> crate::event::EventWithMetadata<P::Event, P::Payload> {
    crate::event::EventWithMetadata::platform_error(
        error,
        crate::ErrorReason::PayloadRefused,
        refusal,
    )
}

/// The data of `lent` a `no_std` build's door delivers: all of it when the
/// policy admits it, and none when it does not, which takes the delivery as one
/// that carries no data.
#[cfg(not(feature = "std"))]
pub(crate) fn admitted_lent<P: StatePolicy>(
    lent: Option<P::EventData<'_>>,
) -> Option<P::EventData<'_>> {
    lent.filter(|event_data| P::admit_event_data(*event_data).is_ok())
}
